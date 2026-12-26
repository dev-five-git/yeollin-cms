//! Prebuild command
//!
//! Extracts the app template and links frontend assets from current directory.

use anyhow::{Context, Result};
use async_walkdir::{DirEntry, WalkDir};
use clap::Args;
use futures_util::stream::{FuturesUnordered, StreamExt};
use serde::Serialize;
use serde_json::Value;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use tokio::fs;
use tokio::process::Command;
use tracing::{debug, info};
use yeollin_core::{
    ContentCollectionInfo, ExportEnvelope, MenuItem, PluginInfo, PluginSettingsInfo,
    EXPORT_ENV_VAR, EXPORT_SCHEMA_VERSION, HOME_DIR,
};

use crate::template::AppTemplate;

#[derive(Args)]
pub struct PrebuildArgs {
    /// Output directory for the generated app (default: .yeollin/app)
    #[arg(short, long)]
    pub output_dir: Option<PathBuf>,

    /// Force overwrite existing output
    #[arg(short, long)]
    pub force: bool,

    /// Use proxy mode (re-export from source instead of copying)
    /// This enables instant HMR in dev mode
    #[arg(long)]
    pub proxy: bool,
}

/// App info discovered from current directory
#[derive(Debug, Clone)]
pub struct AppFrontend {
    pub name: String,
    pub app_path: PathBuf, // Frontend assets (./app/)
}

/// Detect app structure in current directory
/// Returns AppFrontend if app/ directory exists
pub fn detect_current_app() -> Option<AppFrontend> {
    let current = std::env::current_dir().ok()?;
    let app_path = current.join("app");

    if app_path.exists() && app_path.is_dir() {
        let name = current
            .file_name()
            .and_then(|n| n.to_str())
            .map(|s| s.to_string())
            .unwrap_or_else(|| "app".to_string());

        Some(AppFrontend { name, app_path })
    } else {
        None
    }
}

/// The frontend of an application without pages of its own, whose plugins bring some.
///
/// Leaving the frontend out would build an admin without screens, and say that it went well.
pub fn frontend_of_plugins(app_dir: &Path, metadata: Option<&ExportEnvelope>) -> Option<AppFrontend> {
    metadata?
        .plugins
        .iter()
        .any(|plugin| plugin.frontend_path.is_some())
        .then(|| AppFrontend {
            name: "app".to_string(),
            app_path: app_dir.join("app"),
        })
}

/// Detect if current directory is a Rust crate
/// Supports both old structure (api/) and new structure (Cargo.toml at root)
pub fn detect_crate_dir() -> Option<PathBuf> {
    let current = std::env::current_dir().ok()?;

    // New structure: Cargo.toml at root with src/
    if current.join("Cargo.toml").exists() && current.join("src").is_dir() {
        return Some(current);
    }

    // Old structure: api/ subdirectory
    let api_dir = current.join("api");
    if api_dir.is_dir() && api_dir.join("Cargo.toml").exists() {
        return Some(api_dir);
    }

    None
}

/// Get binary name from Cargo.toml
pub async fn get_binary_name(crate_dir: &Path) -> Result<String> {
    let cargo_toml = crate_dir.join("Cargo.toml");
    if cargo_toml.exists() {
        let content = fs::read_to_string(&cargo_toml).await?;
        // Look for [[bin]] name first
        if let Some(bin_name) = content
            .lines()
            .skip_while(|l| !l.contains("[[bin]]"))
            .find(|l| l.trim().starts_with("name"))
            .and_then(|l| l.split('"').nth(1))
        {
            return Ok(bin_name.to_string());
        }
        // Fall back to package name
        if let Some(pkg_name) = content
            .lines()
            .find(|l| l.trim().starts_with("name"))
            .and_then(|l| l.split('"').nth(1))
        {
            return Ok(pkg_name.to_string());
        }
    }
    Ok("yeollin-app".to_string())
}

/// Resolve the Cargo target directory for a crate.
///
/// Asks Cargo instead of assuming `<workspace>/target`, so that a
/// `CARGO_TARGET_DIR` env var or a `build.target-dir` override in any
/// `.cargo/config.toml` (user-global or project-local) is honored.
async fn find_target_dir(crate_dir: &Path) -> Result<PathBuf> {
    let output = Command::new("cargo")
        .current_dir(crate_dir)
        .args(["metadata", "--format-version", "1", "--no-deps"])
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .output()
        .await
        .context("Failed to run `cargo metadata`")?;

    if !output.status.success() {
        anyhow::bail!(
            "`cargo metadata` failed in {}: {}",
            crate_dir.display(),
            output.status
        );
    }

    let metadata: serde_json::Value = serde_json::from_slice(&output.stdout)
        .context("Failed to parse `cargo metadata` output")?;

    metadata
        .get("target_directory")
        .and_then(|v| v.as_str())
        .map(PathBuf::from)
        .context("`cargo metadata` did not report a target_directory")
}

/// Find binary path for the crate
pub async fn find_binary_path(crate_dir: &Path) -> Result<PathBuf> {
    let binary_name = get_binary_name(crate_dir).await?;
    let target_dir = find_target_dir(crate_dir).await?;

    let file_name = if cfg!(windows) {
        format!("{binary_name}.exe")
    } else {
        binary_name
    };
    let binary_path = target_dir.join("debug").join(file_name);

    if !binary_path.exists() {
        anyhow::bail!("Binary not found: {}", binary_path.display());
    }

    Ok(binary_path)
}

/// Read the metadata envelope from a built binary.
///
/// The binary must emit exactly one JSON document on stdout and exit zero. Any
/// other outcome is an error: a partially-parsed manifest would silently drop
/// plugins, routes, or access rules from the assembled app.
pub async fn export_metadata(binary_path: &Path) -> Result<ExportEnvelope> {
    debug!("Exporting metadata from {}", binary_path.display());

    let output = Command::new(binary_path)
        .env(EXPORT_ENV_VAR, "1")
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .output()
        .await
        .with_context(|| {
            format!(
                "Failed to run {} for metadata export",
                binary_path.display()
            )
        })?;

    if !output.status.success() {
        anyhow::bail!(
            "{} exited with {} during metadata export.\n{}",
            binary_path.display(),
            output.status,
            String::from_utf8_lossy(&output.stderr).trim()
        );
    }

    let stdout = String::from_utf8(output.stdout)
        .context("metadata export produced non-UTF-8 output on stdout")?;

    parse_export_envelope(&stdout)
        .with_context(|| format!("reading metadata export from {}", binary_path.display()))
}

/// Parse the stdout of an export run into an envelope.
///
/// The whole stream must be one envelope. Recovering a payload from a partly
/// polluted stream is exactly what the previous "scan for a JSON array"
/// heuristic did, and it silently produced manifests missing plugins or routes.
pub(crate) fn parse_export_envelope(stdout: &str) -> Result<ExportEnvelope> {
    let trimmed = stdout.trim();

    if trimmed.is_empty() {
        anyhow::bail!("metadata export wrote nothing to stdout");
    }

    let envelope: ExportEnvelope = serde_json::from_str(trimmed).map_err(|error| {
        anyhow::anyhow!(
            "stdout is not a metadata envelope ({error}). \
             Application logs must go to stderr so stdout carries only the envelope."
        )
    })?;

    if envelope.schema_version != EXPORT_SCHEMA_VERSION {
        anyhow::bail!(
            "metadata envelope has schema version {}, but this CLI understands {}. \
             Rebuild the application against a matching yeollin version.",
            envelope.schema_version,
            EXPORT_SCHEMA_VERSION
        );
    }

    Ok(envelope)
}

pub async fn run(args: PrebuildArgs) -> Result<()> {
    let current_dir = std::env::current_dir()?;
    let output_dir = args
        .output_dir
        .unwrap_or_else(|| current_dir.join(".yeollin").join("app"));

    // Detect Rust crate (new structure: Cargo.toml at root, or old: api/)
    let crate_dir = detect_crate_dir();

    info!("Prebuild starting...");
    info!("  Current dir: {}", current_dir.display());
    info!("  Output:      {}", output_dir.display());
    info!(
        "  Mode:        {}",
        if args.proxy { "proxy" } else { "copy" }
    );
    if let Some(ref dir) = crate_dir {
        info!("  Crate:       {}", dir.display());
    }

    // Detect app/ in current directory
    let frontend = detect_current_app();

    if let Some(ref app) = frontend {
        info!("Found frontend: {} at {}", app.name, app.app_path.display());
    } else {
        info!("No app/ directory found, creating template only");
    }

    // Build crate first if exists
    if let Some(ref crate_path) = crate_dir {
        info!("Building crate...");
        let build_status = Command::new("cargo")
            .current_dir(crate_path)
            .args(["build"])
            .stdout(Stdio::inherit())
            .stderr(Stdio::inherit())
            .status()
            .await?;

        if !build_status.success() {
            anyhow::bail!("Failed to build crate");
        }
    }

    // A failed export is fatal: assembling the frontend from partial metadata
    // would silently drop plugins, routes, or access rules.
    let metadata = match crate_dir {
        Some(ref crate_path) => {
            let binary_path = find_binary_path(crate_path).await?;
            let envelope = export_metadata(&binary_path).await?;
            info!(
                plugins = envelope.plugins.len(),
                routes = envelope.routes.len(),
                "Exported metadata from binary"
            );
            Some(envelope)
        }
        None => None,
    };

    let frontend = frontend.or_else(|| frontend_of_plugins(&current_dir, metadata.as_ref()));
    run_prebuild(
        &output_dir,
        &current_dir,
        frontend.as_ref(),
        metadata.as_ref(),
        args.force,
        args.proxy,
    )
    .await
}

/// Run prebuild with optional frontend and exported application metadata
pub async fn run_prebuild(
    output_dir: &Path,
    app_dir: &Path,
    frontend: Option<&AppFrontend>,
    metadata: Option<&ExportEnvelope>,
    force: bool,
    use_proxy: bool,
) -> Result<()> {
    check_personal_data(metadata)?;
    check_images(metadata)?;
    check_needs(metadata)?;

    // 1. Prepare output directory
    prepare_output_dir(output_dir, force).await?;

    // 2. Create .gitignore in .yeollin/ directory
    if let Some(yeollin_dir) = output_dir.parent() {
        let gitignore_path = yeollin_dir.join(".gitignore");
        fs::write(&gitignore_path, "*\n").await?;
    }

    // 3. Extract embedded template
    AppTemplate::extract_to(output_dir).await?;
    info!("Extracted app template to {}", output_dir.display());

    // 4. Copy openapi.json from api/ if it exists
    copy_openapi_json(app_dir, output_dir).await?;

    // 5. If frontend exists, merge dependencies, link, and collect public routes
    if let Some(app) = frontend {
        merge_dependencies(output_dir, app_dir, metadata).await?;
        info!("Merged dependencies");

        if !app.app_path.is_dir() {
            info!("The application has no pages of its own");
        } else if use_proxy {
            link_frontend_proxy(output_dir, app).await?;
            info!("Linked frontend (proxy mode - instant HMR)");
        } else {
            link_frontend_copy(output_dir, app).await?;
            info!("Linked frontend (copy mode)");
        }
    }

    // 6. Write the generated manifests
    write_manifests(app_dir, output_dir, metadata).await?;

    // 7. Copy plugin frontend files (always copy, no proxy for plugins)
    let has_plugins = copy_plugin_frontends(output_dir, metadata).await?;
    copy_plugin_ui(output_dir, metadata).await?;
    write_menu_icons(output_dir, metadata).await?;

    // 8. Ensure (auth)/layout.tsx exists if plugins were copied
    if has_plugins {
        let auth_dir = output_dir.join("src").join("app").join("(auth)");
        let auth_layout = auth_dir.join("layout.tsx");
        if !auth_layout.exists() {
            generate_auth_layout(&auth_dir).await?;
            info!("Generated (auth)/layout.tsx for plugins");
        }
    }

    check_pages(output_dir, metadata).await?;

    info!("Prebuild complete!");
    Ok(())
}

/// Whoever handles personal data must be able to show who used it.
fn check_personal_data(metadata: Option<&ExportEnvelope>) -> Result<()> {
    let plugins = metadata.map_or(&[][..], |envelope| &envelope.plugins);
    if plugins.iter().any(|plugin| plugin.shows_activity) {
        return Ok(());
    }
    let names: Vec<_> = plugins
        .iter()
        .filter(|plugin| plugin.personal_data)
        .map(|plugin| format!("`{}`", plugin.name))
        .collect();
    if !names.is_empty() {
        anyhow::bail!(
            "{} handles personal data, so the application needs a plugin that shows who used it. \
             Add `audit_log` to the plugins of `yeollin_app!`.",
            names.join(", ")
        );
    }
    Ok(())
}

/// Nobody could save anything with a plugin that needs images if there are none.
fn check_images(metadata: Option<&ExportEnvelope>) -> Result<()> {
    let plugins = metadata.map_or(&[][..], |envelope| &envelope.plugins);
    if plugins.iter().any(|plugin| plugin.serves_images) {
        return Ok(());
    }
    let names: Vec<_> = plugins
        .iter()
        .filter(|plugin| plugin.needs_images)
        .map(|plugin| format!("`{}`", plugin.name))
        .collect();
    if !names.is_empty() {
        anyhow::bail!(
            "{} cannot do without images, so the application needs a plugin that serves them. \
             Add `media` to the plugins of `yeollin_app!`.",
            names.join(", ")
        );
    }
    Ok(())
}

/// Some plugins only work together with others, such as members with policies to agree to.
fn check_needs(metadata: Option<&ExportEnvelope>) -> Result<()> {
    let plugins = metadata.map_or(&[][..], |envelope| &envelope.plugins);
    let is_there = |name: &str| plugins.iter().any(|plugin| plugin.name == name);
    let missing: Vec<_> = plugins
        .iter()
        .flat_map(|plugin| plugin.needs.iter().map(move |name| (&plugin.name, name)))
        .filter(|(_, name)| !is_there(name))
        .map(|(plugin, name)| format!("`{plugin}` needs `{name}`"))
        .collect();
    if !missing.is_empty() {
        anyhow::bail!(
            "{}. Add what is missing to the plugins of `yeollin_app!`.",
            missing.join(", ")
        );
    }
    Ok(())
}

/// Every address that the menu and the access rules know must have a page.
///
/// The binary finds routes by itself, so a page that was not copied would only be
/// noticed by whoever follows the link.
async fn check_pages(output_dir: &Path, metadata: Option<&ExportEnvelope>) -> Result<()> {
    let app_dir = output_dir.join("src").join("app");
    let mut pages = std::collections::HashSet::new();
    let mut walker = WalkDir::new(&app_dir);
    while let Some(entry) = walker.next().await {
        let path = entry?.path();
        if path.file_name().is_some_and(|name| name == "page.tsx") {
            let dir = path.strip_prefix(&app_dir)?.parent().unwrap_or(Path::new(""));
            pages.insert(Path::new("/").join(strip_route_groups(dir)));
        }
    }
    let missing: Vec<_> = metadata
        .into_iter()
        .flat_map(|envelope| &envelope.routes)
        .map(|route| route.path.as_str())
        .filter(|path| !pages.contains(Path::new(path)))
        .collect();
    if !missing.is_empty() {
        anyhow::bail!("these pages are missing from the assembled app: {}", missing.join(", "));
    }
    Ok(())
}

/// Copy openapi.json from api/ directory to output if it exists
async fn copy_openapi_json(app_dir: &Path, output_dir: &Path) -> Result<()> {
    let api_openapi = app_dir.join("api").join("openapi.json");

    if api_openapi.exists() {
        let dest = output_dir.join("openapi.json");
        fs::copy(&api_openapi, &dest).await?;
        info!("Copied openapi.json from api/");
    } else {
        // Create empty openapi.json placeholder so the Devup API plugin can initialize
        let placeholder = serde_json::json!({
            "openapi": "3.1.0",
            "info": {
                "title": "API",
                "version": "0.1.0"
            },
            "paths": {}
        });
        let dest = output_dir.join("openapi.json");
        fs::write(&dest, serde_json::to_string_pretty(&placeholder)?).await?;
        debug!("Created placeholder openapi.json");
    }

    Ok(())
}

/// Prepare output directory
async fn prepare_output_dir(output_dir: &Path, force: bool) -> Result<()> {
    if output_dir.exists() {
        if force {
            fs::remove_dir_all(output_dir).await.with_context(|| {
                format!("Failed to remove existing output: {}", output_dir.display())
            })?;
        } else {
            // Clean route group directories IN PARALLEL
            let app_base = output_dir.join("src").join("app");
            let dirs_to_remove: Vec<_> = ["(public)", "(auth)", "(app)"]
                .iter()
                .map(|name| app_base.join(name))
                .filter(|dir| dir.exists())
                .collect();

            let mut futures = FuturesUnordered::new();
            for dir in dirs_to_remove {
                futures.push(async move { fs::remove_dir_all(&dir).await });
            }
            while let Some(result) = futures.next().await {
                result?;
            }
        }
    }

    fs::create_dir_all(output_dir).await.with_context(|| {
        format!(
            "Failed to create output directory: {}",
            output_dir.display()
        )
    })?;

    Ok(())
}

/// Merge dependencies from current directory's package.json into output
/// Merge the frontend dependencies of the host app and every plugin into the
/// generated app.
///
/// Only `dependencies` are merged. A `devDependencies` entry belongs to that
/// crate's own editor and typecheck setup; the assembled app gets its tooling
/// from the template.
///
/// A conflicting requirement is an error rather than a silent skip: the loser
/// would resolve against a version its pages were not written for, which is
/// exactly the failure this merge exists to prevent.
async fn merge_dependencies(
    output_dir: &Path,
    app_dir: &Path,
    metadata: Option<&ExportEnvelope>,
) -> Result<()> {
    let output_package = output_dir.join("package.json");
    if !output_package.exists() {
        return Ok(());
    }

    let mut output_json: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(&output_package).await?)?;

    let mut sources: Vec<(String, PathBuf)> =
        vec![("the application".to_string(), app_dir.to_path_buf())];
    if let Some(envelope) = metadata {
        for plugin in &envelope.plugins {
            if let Some(frontend) = plugin.frontend_path.as_deref() {
                if let Some(crate_dir) = Path::new(frontend).parent() {
                    sources.push((format!("plugin `{}`", plugin.name), crate_dir.to_path_buf()));
                }
            }
        }
    }

    // Remembers who asked for each requirement so a conflict can name both sides.
    let mut declared_by: std::collections::HashMap<String, (String, String)> =
        std::collections::HashMap::new();
    if let Some(existing) = output_json.get("dependencies").and_then(|d| d.as_object()) {
        for (name, requirement) in existing {
            declared_by.insert(
                name.clone(),
                (
                    "the app template".to_string(),
                    requirement.as_str().unwrap_or_default().to_string(),
                ),
            );
        }
    }

    let mut added = 0usize;
    for (label, dir) in sources {
        let manifest = dir.join("package.json");
        if !manifest.exists() {
            continue;
        }

        let source_json: serde_json::Value =
            serde_json::from_str(&fs::read_to_string(&manifest).await?)?;
        let Some(deps) = source_json.get("dependencies").and_then(|d| d.as_object()) else {
            continue;
        };

        for (name, requirement) in deps {
            let requirement_str = requirement.as_str().unwrap_or_default().to_string();

            if let Some((owner, existing)) = declared_by.get(name) {
                if existing != &requirement_str {
                    anyhow::bail!(
                        "frontend dependency `{name}` is required as `{existing}` by {owner} \
                         and as `{requirement_str}` by {label}. Align the two declarations, \
                         or drop the redundant one if the template already provides it."
                    );
                }
                continue;
            }

            debug!("Adding dependency from {label}: {name} = {requirement_str}");
            if let Some(target) = output_json
                .get_mut("dependencies")
                .and_then(|d| d.as_object_mut())
            {
                target.insert(name.clone(), requirement.clone());
                added += 1;
            }
            declared_by.insert(name.clone(), (label.clone(), requirement_str));
        }
    }

    fs::write(&output_package, serde_json::to_string_pretty(&output_json)?).await?;
    if added > 0 {
        info!(added, "Merged frontend dependencies");
    }

    Ok(())
}

/// Link frontend using PROXY mode - creates re-export files that import from source
/// This enables instant HMR since Vite watches the original source files
async fn link_frontend_proxy(output_dir: &Path, frontend: &AppFrontend) -> Result<()> {
    let public_dir = output_dir.join("src").join("app").join("(public)");
    let auth_dir = output_dir.join("src").join("app").join("(auth)");

    let mut has_public_routes = false;
    let mut has_auth_routes = false;

    // Collect all files
    let mut files_to_proxy: Vec<(PathBuf, PathBuf, PathBuf, bool)> = Vec::new(); // (src, dest, rel_for_import, is_public)

    let mut walker = WalkDir::new(&frontend.app_path);
    while let Some(entry) = walker.next().await {
        let entry: DirEntry = entry?;
        let src_path = entry.path();

        if src_path.is_dir() {
            continue;
        }

        let rel_path = src_path
            .strip_prefix(&frontend.app_path)
            .unwrap_or(&src_path);
        let rel_str = rel_path.to_string_lossy();
        let is_public = rel_str.contains("(public)");
        let clean_path = strip_route_groups(rel_path);

        let dest_path = if is_public {
            has_public_routes = true;
            public_dir.join(&clean_path)
        } else {
            has_auth_routes = true;
            auth_dir.join(&clean_path)
        };

        files_to_proxy.push((
            src_path.to_path_buf(),
            dest_path,
            rel_path.to_path_buf(),
            is_public,
        ));
    }

    // Create all parent directories first
    let mut dirs_to_create: std::collections::HashSet<PathBuf> = std::collections::HashSet::new();
    for (_, dest_path, _, _) in &files_to_proxy {
        if let Some(parent) = dest_path.parent() {
            dirs_to_create.insert(parent.to_path_buf());
        }
    }
    for dir in dirs_to_create {
        fs::create_dir_all(&dir).await?;
    }

    // Create proxy files IN PARALLEL
    let mut futures = FuturesUnordered::new();

    for (src_path, dest_path, rel_path, is_public) in files_to_proxy {
        let future = async move {
            let extension = dest_path.extension().and_then(|e| e.to_str()).unwrap_or("");

            match extension {
                // TypeScript/JavaScript files - create re-export proxy
                "tsx" | "ts" | "jsx" | "js" => {
                    // Calculate relative path from dest to source
                    // dest: .yeollin/app/src/app/(public)/signin/page.tsx
                    // src:  app/(public)/signin/page.tsx
                    // We need: ../../../../../../app/(public)/signin/page

                    let dest_dir = dest_path.parent().unwrap();
                    let depth = dest_dir
                        .strip_prefix(std::env::current_dir().unwrap().join(".yeollin"))
                        .map(|p| p.components().count())
                        .unwrap_or(5);

                    let up_path = "../".repeat(depth + 1); // +1 for .yeollin itself

                    // Remove extension for import
                    let import_path = rel_path.with_extension("");
                    let import_path_str = import_path.to_string_lossy().replace('\\', "/");

                    let content = if extension == "tsx" || extension == "jsx" {
                        // For React components, re-export default and named exports
                        format!(
                            "export {{ default }} from \"{up_path}app/{import_path_str}\";\nexport * from \"{up_path}app/{import_path_str}\";\n"
                        )
                    } else {
                        // For plain TS/JS, just re-export everything
                        format!("export * from \"{up_path}app/{import_path_str}\";\n")
                    };

                    fs::write(&dest_path, content).await?;
                    debug!(
                        "Proxy {} -> {} ({})",
                        rel_path.display(),
                        dest_path.display(),
                        if is_public { "public" } else { "auth" }
                    );
                }
                // Non-JS files (CSS, images, etc.) - copy directly
                _ => {
                    fs::copy(&src_path, &dest_path).await?;
                    debug!(
                        "Copied {} -> {} ({})",
                        rel_path.display(),
                        dest_path.display(),
                        if is_public { "public" } else { "auth" }
                    );
                }
            }

            Ok::<_, anyhow::Error>(())
        };
        futures.push(future);
    }

    while let Some(result) = futures.next().await {
        result?;
    }

    // Generate layout files if needed
    if has_public_routes {
        let public_layout = public_dir.join("layout.tsx");
        if !public_layout.exists() {
            generate_public_layout(&public_dir).await?;
            info!("Generated (public)/layout.tsx");
        }
    }
    if has_auth_routes {
        let auth_layout = auth_dir.join("layout.tsx");
        if !auth_layout.exists() {
            generate_auth_layout(&auth_dir).await?;
            info!("Generated (auth)/layout.tsx");
        }
    }

    Ok(())
}

/// Link frontend using COPY mode - copies files directly
async fn link_frontend_copy(output_dir: &Path, frontend: &AppFrontend) -> Result<()> {
    let public_dir = output_dir.join("src").join("app").join("(public)");
    let auth_dir = output_dir.join("src").join("app").join("(auth)");

    let mut has_public_routes = false;
    let mut has_auth_routes = false;

    let mut files_to_copy: Vec<(PathBuf, PathBuf, bool)> = Vec::new();

    let mut walker = WalkDir::new(&frontend.app_path);
    while let Some(entry) = walker.next().await {
        let entry: DirEntry = entry?;
        let src_path = entry.path();

        if src_path.is_dir() {
            continue;
        }

        let rel_path = src_path
            .strip_prefix(&frontend.app_path)
            .unwrap_or(&src_path);
        let rel_str = rel_path.to_string_lossy();
        let is_public = rel_str.contains("(public)");
        let clean_path = strip_route_groups(rel_path);

        let dest_path = if is_public {
            has_public_routes = true;
            public_dir.join(&clean_path)
        } else {
            has_auth_routes = true;
            auth_dir.join(&clean_path)
        };

        files_to_copy.push((src_path.to_path_buf(), dest_path, is_public));
    }

    // Create directories
    let mut dirs_to_create: std::collections::HashSet<PathBuf> = std::collections::HashSet::new();
    for (_, dest_path, _) in &files_to_copy {
        if let Some(parent) = dest_path.parent() {
            dirs_to_create.insert(parent.to_path_buf());
        }
    }
    for dir in dirs_to_create {
        fs::create_dir_all(&dir).await?;
    }

    // Copy files IN PARALLEL
    const PARALLEL_COPIES: usize = 32;
    let mut futures = FuturesUnordered::new();

    for (src_path, dest_path, is_public) in files_to_copy {
        let future = async move {
            fs::copy(&src_path, &dest_path).await?;
            debug!(
                "Copied {} -> {} ({})",
                src_path.display(),
                dest_path.display(),
                if is_public { "public" } else { "auth" }
            );
            Ok::<_, anyhow::Error>(())
        };
        futures.push(future);

        if futures.len() >= PARALLEL_COPIES {
            if let Some(result) = futures.next().await {
                result?;
            }
        }
    }

    while let Some(result) = futures.next().await {
        result?;
    }

    // Generate layout files
    if has_public_routes {
        let public_layout = public_dir.join("layout.tsx");
        if !public_layout.exists() {
            generate_public_layout(&public_dir).await?;
            info!("Generated (public)/layout.tsx");
        }
    }
    if has_auth_routes {
        let auth_layout = auth_dir.join("layout.tsx");
        if !auth_layout.exists() {
            generate_auth_layout(&auth_dir).await?;
            info!("Generated (auth)/layout.tsx");
        }
    }

    Ok(())
}

/// Strip all route groups (parenthesized segments) from a path
fn strip_route_groups(path: &Path) -> PathBuf {
    let mut result = PathBuf::new();
    for component in path.components() {
        if let std::path::Component::Normal(name) = component {
            let name_str = name.to_string_lossy();
            if !(name_str.starts_with('(') && name_str.ends_with(')')) {
                result.push(name);
            }
        }
    }
    result
}

/// Generate a minimal layout for public routes (no auth required)
async fn generate_public_layout(public_dir: &Path) -> Result<()> {
    let layout_path = public_dir.join("layout.tsx");
    let content = r#"export default function PublicLayout({
  children,
}: {
  children: React.ReactNode;
}) {
  return <>{children}</>;
}
"#;
    fs::create_dir_all(public_dir).await?;
    fs::write(&layout_path, content).await?;
    Ok(())
}

/// Generate a minimal layout for authenticated routes
async fn generate_auth_layout(auth_dir: &Path) -> Result<()> {
    let layout_path = auth_dir.join("layout.tsx");
    let content = r#"export default function AuthLayout({
  children,
}: {
  children: React.ReactNode;
}) {
  // TODO: Add authentication check here
  return <>{children}</>;
}
"#;
    fs::create_dir_all(auth_dir).await?;
    fs::write(&layout_path, content).await?;
    Ok(())
}

/// A menu entry with the plugin it comes from, which can be hidden from the menu.
#[derive(Serialize)]
struct OwnedMenuItem<'a> {
    plugin: &'a str,
    #[serde(flatten)]
    item: &'a MenuItem,
}

/// A plugin as the list of plugins shows it.
#[derive(Serialize)]
struct ListedPlugin<'a> {
    #[serde(flatten)]
    plugin: &'a PluginInfo,
    /// Where it can be configured, if anywhere.
    settings_page: Option<String>,
    /// Such as `GET /api/media/file`.
    public_apis: Vec<String>,
}

/// Public paths with their methods. Paths say nothing about methods where they are
/// declared, but the OpenAPI document of the application does.
fn public_apis(plugin: &PluginInfo, openapi: &Value) -> Vec<String> {
    let methods_of = |route: &str| {
        let known: Vec<_> = ["get", "post", "put", "patch", "delete"]
            .into_iter()
            .filter(|method| openapi["paths"][route][method].is_object())
            .map(str::to_uppercase)
            .collect();
        // Collections are mounted at run time and can only be read by the public.
        match known.is_empty() {
            true => vec!["GET".to_string()],
            false => known,
        }
    };
    plugin
        .public_api_routes
        .iter()
        .flat_map(|route| methods_of(route).into_iter().map(move |method| format!("{method} {route}")))
        .collect()
}

/// Write the manifests the frontend reads at build time.
///
/// Route access rules are deliberately absent: they are compiled into the binary
/// by `yeollin_plugin!`, so emitting them here as well would create a second
/// copy that nothing reads and that could silently disagree.
async fn write_manifests(
    app_dir: &Path,
    output_dir: &Path,
    metadata: Option<&ExportEnvelope>,
) -> Result<()> {
    let src_dir = output_dir.join("src");
    // Written when the application was compiled, just before this.
    let openapi = fs::read(app_dir.join("openapi.json")).await.unwrap_or_default();
    let openapi: Value = serde_json::from_slice(&openapi).unwrap_or_default();

    let (menu_items, plugins) = match metadata {
        Some(envelope) => (
            envelope
                .menus
                .iter()
                .flat_map(|config| {
                    let plugin = config.plugin.as_str();
                    config.items.iter().map(move |item| OwnedMenuItem { plugin, item })
                })
                .collect(),
            envelope
                .plugins
                .iter()
                .map(|plugin| ListedPlugin {
                    plugin,
                    settings_page: plugin.settings_page(),
                    public_apis: public_apis(plugin, &openapi),
                })
                .collect(),
        ),
        None => (vec![], vec![]),
    };

    fs::write(
        src_dir.join("menus.json"),
        serde_json::to_string_pretty(&menu_items)?,
    )
    .await?;
    fs::write(
        src_dir.join("plugins.json"),
        serde_json::to_string_pretty(&plugins)?,
    )
    .await?;

    info!(
        menus = menu_items.len(),
        plugins = plugins.len(),
        "Wrote generated manifests"
    );
    Ok(())
}

/// Files in the `ui/` of a plugin that other screens use, and the type of the export
/// with the same name. `packages/app/src/lib/plugin-parts.ts` tells what they are for.
const PLUGIN_PARTS: [(&str, &str); 8] = [
    ("account", "PluginAccount"),
    ("activity", "PluginActivity"),
    ("consent", "PluginConsent"),
    ("demo", "PluginDemo"),
    ("home", "PluginHome"),
    ("images", "ImageLibrary"),
    ("member", "PluginMember"),
    ("menu", "PluginMenu"),
];

/// Copy what the pages of each plugin are made of.
///
/// `ui/` beside `app/` becomes `src/plugins/<name>/`, so only the plugins of this
/// build bring their screens. Pages import it as `@/plugins/<name>/...`.
async fn copy_plugin_ui(output_dir: &Path, metadata: Option<&ExportEnvelope>) -> Result<()> {
    let plugins_dir = output_dir.join("src").join("plugins");
    for plugin in metadata.into_iter().flat_map(|envelope| &envelope.plugins) {
        let Some(crate_dir) = plugin.frontend_path.as_deref().map(Path::new).and_then(Path::parent)
        else {
            continue;
        };
        let source = crate_dir.join("ui");
        if source.is_dir() {
            copy_dir_contents_parallel(&source, &plugins_dir.join(&plugin.name)).await?;
            info!(plugin = %plugin.name, "Copied plugin UI");
        }
    }

    let names: Vec<_> = metadata
        .into_iter()
        .flat_map(|envelope| &envelope.plugins)
        .map(|plugin| plugin.name.as_str())
        .collect();
    for (part, kind) in PLUGIN_PARTS {
        let owners: Vec<_> = names
            .iter()
            .filter(|name| {
                ["ts", "tsx"]
                    .iter()
                    .any(|extension| plugins_dir.join(name).join(part).with_extension(extension).is_file())
            })
            .collect();
        let imports: String = owners
            .iter()
            .enumerate()
            .map(|(index, name)| {
                format!("import {{ {part} as part{index} }} from '@/plugins/{name}/{part}'\n")
            })
            .collect();
        let entries: String = owners
            .iter()
            .enumerate()
            .map(|(index, name)| format!("  '{name}': part{index},\n"))
            .collect();
        fs::write(
            output_dir.join("src").join("plugin-parts").join(part).with_extension("ts"),
            format!(
                "import type {{ {kind} }} from '@/lib/plugin-parts'\n{imports}\n\
                 export const parts: Record<string, {kind}> = {{\n{entries}}}\n"
            ),
        )
        .await?;
    }
    Ok(())
}

/// Import the icons that plugins have in the menu, and no others of the thousands there are.
///
/// Only entries without a section have a place for one.
async fn write_menu_icons(output_dir: &Path, metadata: Option<&ExportEnvelope>) -> Result<()> {
    let mut icons = BTreeSet::new();
    for menu in metadata.into_iter().flat_map(|envelope| &envelope.menus) {
        for item in menu.items.iter().filter(|item| item.group.is_none()) {
            let Some(icon) = item.icon.as_deref() else {
                continue;
            };
            let named = icon.starts_with(|first: char| first.is_ascii_uppercase())
                && icon.chars().all(|letter| letter.is_ascii_alphanumeric());
            if !named {
                anyhow::bail!(
                    "the menu entry `{}` of the plugin `{}` has the icon `{icon}`. \
                     Take a name from https://phosphoricons.com and write it like `FileText`.",
                    item.path,
                    menu.plugin
                );
            }
            icons.insert(icon);
        }
    }
    let imports: String = icons
        .iter()
        .map(|icon| {
            format!("import {{ {icon}Icon }} from '@phosphor-icons/react/dist/ssr/{icon}'\n")
        })
        .collect();
    let entries: String = icons.iter().map(|icon| format!("  {icon}: {icon}Icon,\n")).collect();
    fs::write(
        output_dir.join("src/plugin-parts/icons.ts"),
        format!(
            "import type {{ Icon }} from '@phosphor-icons/react'\n{imports}\n\
             export const icons: Record<string, Icon> = {{\n{entries}}}\n"
        ),
    )
    .await?;
    Ok(())
}

/// Copy plugin frontend files
async fn copy_plugin_frontends(
    output_dir: &Path,
    metadata: Option<&ExportEnvelope>,
) -> Result<bool> {
    let Some(envelope) = metadata else {
        return Ok(false);
    };

    let mut copied_any = false;
    let auth_dir = output_dir.join("src").join("app").join("(auth)");
    let mut home: Option<&str> = None;
    // The first page of the application itself goes before that of a plugin.
    let own_home = envelope
        .routes
        .iter()
        .any(|route| route.path == "/" && route.plugin.is_none());

    for plugin in &envelope.plugins {
        let name = plugin.name.as_str();
        let dest_base = auth_dir.join(name);

        if let Some(settings) = &plugin.settings {
            let settings_dir = dest_base.join("settings");
            if settings.custom_page {
                copy_settings_page(plugin, &settings_dir).await?;
            } else {
                write_generated_settings_page(&settings_dir, plugin, settings).await?;
                info!(plugin = name, "Generated plugin settings page");
            }
            copied_any = true;
        } else if plugin.own_settings_page {
            copy_settings_page(plugin, &dest_base.join("settings")).await?;
            copied_any = true;
        } else if plugin.settings_page().is_some() {
            write_menu_settings_page(&dest_base.join("settings"), plugin).await?;
            info!(plugin = name, "Generated page to hide the plugin from the menu");
            copied_any = true;
        }

        if let Some(frontend_path) = plugin.frontend_path.as_deref() {
            let frontend_dir = Path::new(frontend_path);
            if !frontend_dir.exists() || !frontend_dir.is_dir() {
                debug!("Plugin {} frontend path not found: {}", name, frontend_path);
            } else {
                let mut entries = fs::read_dir(frontend_dir).await?;
                while let Some(entry) = entries.next_entry().await? {
                    let entry_path = entry.path();

                    if !entry_path.is_dir() {
                        continue;
                    }

                    let dir_name = entry.file_name();
                    let dir_name_str = dir_name.to_str().unwrap_or("");

                    let Some(dest) = page_dir(&auth_dir, name, dir_name_str, own_home) else {
                        continue;
                    };
                    if dir_name_str == HOME_DIR {
                        if let Some(other) = home.replace(name) {
                            anyhow::bail!(
                                "the plugins `{other}` and `{name}` both bring the first page of the admin"
                            );
                        }
                    }
                    copy_dir_contents_parallel(&entry_path, &dest).await?;
                    info!("Copied plugin frontend: {} from {}", name, dir_name_str);
                    copied_any = true;
                }
            }
        }

        if !plugin.collections.is_empty() {
            write_generated_content_pages(&dest_base, name, &plugin.collections).await?;
            info!(
                plugin = name,
                collections = plugin.collections.len(),
                "Generated typed content collection pages"
            );
            copied_any = true;
        }
    }

    Ok(copied_any)
}

/// Where a directory in the `app/` of a plugin goes, as the routes are found.
///
/// A group adds nothing to the address, and the settings page is copied by itself.
fn page_dir(auth_dir: &Path, plugin: &str, dir_name: &str, own_home: bool) -> Option<PathBuf> {
    match dir_name {
        HOME_DIR => (!own_home).then(|| auth_dir.to_path_buf()),
        "settings" => None,
        hidden if hidden.starts_with(['.', '_']) => None,
        group if group.starts_with('(') && group.ends_with(')') => Some(auth_dir.join(plugin)),
        page => Some(auth_dir.join(plugin).join(page)),
    }
}

/// Where prebuild has copied a file of a plugin to, if it copies it.
pub fn copied_to(output_dir: &Path, envelope: &ExportEnvelope, file: &Path) -> Option<PathBuf> {
    let own_home = envelope
        .routes
        .iter()
        .any(|route| route.path == "/" && route.plugin.is_none());
    let src_dir = output_dir.join("src");
    envelope.plugins.iter().find_map(|plugin| {
        let app_dir = Path::new(plugin.frontend_path.as_deref()?);
        if let Ok(rest) = file.strip_prefix(app_dir.parent()?.join("ui")) {
            return Some(src_dir.join("plugins").join(&plugin.name).join(rest));
        }
        let mut rest = file.strip_prefix(app_dir).ok()?.components();
        let first = rest.next()?.as_os_str().to_str()?;
        let auth_dir = src_dir.join("app").join("(auth)");
        let dir = match first {
            "settings" => auth_dir.join(&plugin.name).join("settings"),
            other => page_dir(&auth_dir, &plugin.name, other, own_home)?,
        };
        Some(dir.join(rest))
    })
}

/// Copy the settings page that a plugin brings itself.
async fn copy_settings_page(plugin: &PluginInfo, settings_dir: &Path) -> Result<()> {
    let name = plugin.name.as_str();
    let frontend_path = plugin.frontend_path.as_deref().with_context(|| {
        format!("plugin `{name}` declares a custom settings page without a frontend")
    })?;
    let source = Path::new(frontend_path).join("settings");
    if !source.is_dir() {
        anyhow::bail!(
            "plugin `{name}` declares a custom settings page, but {} is missing",
            source.display()
        );
    }
    copy_dir_contents_parallel(&source, settings_dir).await?;
    info!(plugin = name, "Copied custom plugin settings page");
    Ok(())
}

async fn write_generated_content_pages(
    plugin_dir: &Path,
    plugin_name: &str,
    collections: &[ContentCollectionInfo],
) -> Result<()> {
    fs::create_dir_all(plugin_dir).await?;
    let hub_path = plugin_dir.join("page.tsx");
    if !hub_path.exists() {
        let plugin_name = serde_json::to_string(plugin_name)?;
        let links = collections
            .iter()
            .map(|collection| {
                Ok(format!(
                    "  {{ label: {}, path: {} }}",
                    serde_json::to_string(&collection.label)?,
                    serde_json::to_string(&collection.page_path)?,
                ))
            })
            .collect::<Result<Vec<_>>>()?
            .join(",\n");
        let content = format!(
            r#"import {{ ContentCollectionsHub }} from '@/components/content/ContentCollectionsHub'

const collections = [
{links}
]

export default function ContentHubPage() {{
  return <ContentCollectionsHub collections={{collections}} pluginName={plugin_name} />
}}
"#
        );
        fs::write(hub_path, content).await?;
    }

    for collection in collections {
        let collection_dir = plugin_dir.join(&collection.name);
        fs::create_dir_all(&collection_dir).await?;
        let page_path = collection_dir.join("page.tsx");
        if page_path.exists() {
            anyhow::bail!(
                "generated content page {} collides with a plugin frontend page",
                page_path.display()
            );
        }
        write_generated_content_page(&page_path, collection).await?;
    }
    Ok(())
}

async fn write_generated_content_page(
    page_path: &Path,
    collection: &ContentCollectionInfo,
) -> Result<()> {
    let api_path = serde_json::to_string(&collection.api_path)?;
    let label = serde_json::to_string(&collection.label)?;
    let label_ko = serde_json::to_string(collection.label_ko.as_ref().unwrap_or(&collection.label))?;
    let schema = serde_json::to_string_pretty(&collection.schema)?;
    let default_value = serde_json::to_string_pretty(&collection.default_value)?;
    let content = format!(
        r#"import {{ ContentCollectionCrud, type ContentFieldSchema }} from '@/components/content/ContentCollectionCrud'

const schema = {schema} as ContentFieldSchema
const defaultValue = {default_value} as Record<string, unknown>

export default function ContentCollectionPage() {{
  return (
    <ContentCollectionCrud
      apiPath={api_path}
      defaultValue={{defaultValue}}
      label={label}
      labelKo={{{label_ko}}}
      schema={{schema}}
    />
  )
}}
"#
    );
    fs::write(page_path, content).await?;
    Ok(())
}

/// Properties that name a plugin on its settings page.
fn title_props(plugin: &PluginInfo) -> Result<String> {
    let title = plugin.title.as_ref().unwrap_or(&plugin.name);
    let title_ko = plugin.title_ko.as_ref().unwrap_or(title);
    Ok(format!(
        "plugin={{{}}}\n      title={{{}}}\n      titleKo={{{}}}",
        serde_json::to_string(&plugin.name)?,
        serde_json::to_string(title)?,
        serde_json::to_string(title_ko)?,
    ))
}

async fn write_generated_settings_page(
    settings_dir: &Path,
    plugin: &PluginInfo,
    settings: &PluginSettingsInfo,
) -> Result<()> {
    fs::create_dir_all(settings_dir).await?;
    let titles = title_props(plugin)?;
    let api_path = serde_json::to_string(&settings.api_path)?;
    let schema = serde_json::to_string_pretty(&settings.schema)?;
    let content = format!(
        r#"import {{ PluginSettingsForm, type SettingsSchema }} from '@/components/settings/PluginSettingsForm'

const schema = {schema} as SettingsSchema

export default function SettingsPage() {{
  return (
    <PluginSettingsForm
      apiPath={api_path}
      {titles}
      schema={{schema}}
    />
  )
}}
"#
    );
    fs::write(settings_dir.join("page.tsx"), content).await?;
    Ok(())
}

/// For a plugin that has nothing to configure but its place in the menu.
async fn write_menu_settings_page(settings_dir: &Path, plugin: &PluginInfo) -> Result<()> {
    fs::create_dir_all(settings_dir).await?;
    let titles = title_props(plugin)?;
    let content = format!(
        r#"import {{ MenuSettings }} from '@/components/settings/MenuSettings'

export default function SettingsPage() {{
  return (
    <MenuSettings
      {titles}
    />
  )
}}
"#
    );
    fs::write(settings_dir.join("page.tsx"), content).await?;
    Ok(())
}

/// Copy contents of a directory to destination with parallel file copying
pub(super) async fn copy_dir_contents_parallel(src: &Path, dst: &Path) -> Result<()> {
    fs::create_dir_all(dst).await?;

    let mut files: Vec<(PathBuf, PathBuf)> = Vec::new();
    let mut dirs: Vec<(PathBuf, PathBuf)> = Vec::new();

    let mut entries = fs::read_dir(src).await?;
    while let Some(entry) = entries.next_entry().await? {
        let src_path = entry.path();
        let dst_path = dst.join(entry.file_name());

        if src_path.is_dir() {
            dirs.push((src_path, dst_path));
        } else {
            files.push((src_path, dst_path));
        }
    }

    // Copy files in parallel
    let mut futures = FuturesUnordered::new();
    for (src_path, dst_path) in files {
        futures.push(async move { fs::copy(&src_path, &dst_path).await });
    }
    while let Some(result) = futures.next().await {
        result?;
    }

    // Recurse into directories in parallel
    let mut dir_futures = FuturesUnordered::new();
    for (src_path, dst_path) in dirs {
        dir_futures.push(copy_dir_recursive_parallel(src_path, dst_path));
    }
    while let Some(result) = dir_futures.next().await {
        result?;
    }

    Ok(())
}

async fn copy_dir_recursive_parallel(src: PathBuf, dst: PathBuf) -> Result<()> {
    fs::create_dir_all(&dst).await?;

    let mut files: Vec<(PathBuf, PathBuf)> = Vec::new();
    let mut dirs: Vec<(PathBuf, PathBuf)> = Vec::new();

    let mut entries = fs::read_dir(&src).await?;
    while let Some(entry) = entries.next_entry().await? {
        let src_path = entry.path();
        let dst_path = dst.join(entry.file_name());

        if src_path.is_dir() {
            dirs.push((src_path, dst_path));
        } else {
            files.push((src_path, dst_path));
        }
    }

    let mut futures = FuturesUnordered::new();
    for (src_path, dst_path) in files {
        futures.push(async move { fs::copy(&src_path, &dst_path).await });
    }
    while let Some(result) = futures.next().await {
        result?;
    }

    let mut dir_futures = FuturesUnordered::new();
    for (src_path, dst_path) in dirs {
        dir_futures.push(copy_dir_recursive_parallel(src_path, dst_path));
    }
    while let Some(result) = dir_futures.next().await {
        result?;
    }

    Ok(())
}

#[cfg(test)]
mod copy_tests {
    use super::{copied_to, frontend_of_plugins, parse_export_envelope};
    use std::path::Path;
    use yeollin_core::EXPORT_SCHEMA_VERSION;

    #[rstest::rstest]
    #[case::with_screens(r#","frontend_path":"/w/plugins/memo/app""#, true)]
    #[case::with_an_api_only("", false)]
    fn plugins_can_bring_the_only_screens(#[case] path: &str, #[case] expected: bool) {
        let envelope = parse_export_envelope(&format!(
            r#"{{"schemaVersion":{EXPORT_SCHEMA_VERSION},"plugins":[{{"name":"memo","version":"0.1.0"{path}}}],"menus":[],"routes":[]}}"#
        ))
        .unwrap();
        let app = Path::new("/w/apps/admin");

        assert_eq!(frontend_of_plugins(app, Some(&envelope)).is_some(), expected);
        assert!(frontend_of_plugins(app, None).is_none());
    }

    #[rstest::rstest]
    #[case("/w/plugins/memo/ui/lib/api.ts", Some("src/plugins/memo/lib/api.ts"))]
    #[case("/w/plugins/memo/app/(memo)/page.tsx", Some("src/app/(auth)/memo/page.tsx"))]
    #[case("/w/plugins/memo/app/archive/page.tsx", Some("src/app/(auth)/memo/archive/page.tsx"))]
    #[case("/w/plugins/memo/app/settings/page.tsx", Some("src/app/(auth)/memo/settings/page.tsx"))]
    #[case("/w/plugins/memo/app/home/page.tsx", Some("src/app/(auth)/page.tsx"))]
    #[case("/w/plugins/memo/app/_notes/page.tsx", None)]
    #[case("/w/plugins/memo/src/lib.rs", None)]
    #[case("/w/plugins/other/ui/api.ts", None)]
    fn a_saved_file_is_found_again(#[case] file: &str, #[case] copy: Option<&str>) {
        let envelope = parse_export_envelope(&format!(
            r#"{{"schemaVersion":{EXPORT_SCHEMA_VERSION},"plugins":[{{"name":"memo","version":"0.1.0","frontend_path":"/w/plugins/memo/app"}}],"menus":[],"routes":[]}}"#
        ))
        .unwrap();
        let out = Path::new("/out");

        assert_eq!(copied_to(out, &envelope, Path::new(file)), copy.map(|copy| out.join(copy)));
    }
}

#[cfg(test)]
mod export_tests {
    use super::parse_export_envelope;
    use yeollin_core::EXPORT_SCHEMA_VERSION;

    fn envelope(schema_version: u32) -> String {
        format!(
            r#"{{"schemaVersion":{schema_version},"plugins":[{{"name":"memo","version":"0.1.0"}}],"menus":[],"routes":[{{"path":"/memo","label":"Memo","order":50,"access":"authenticated","menu":true}}]}}"#
        )
    }

    #[test]
    fn accepts_a_lone_envelope() {
        let parsed = parse_export_envelope(&envelope(EXPORT_SCHEMA_VERSION)).unwrap();

        assert_eq!(parsed.schema_version, EXPORT_SCHEMA_VERSION);
        assert_eq!(parsed.plugins.len(), 1);
        assert_eq!(parsed.plugins[0].name, "memo");
        assert_eq!(parsed.routes.len(), 1);
        assert_eq!(parsed.routes[0].path, "/memo");
    }

    #[test]
    fn tolerates_surrounding_whitespace_only() {
        let padded = format!("\n  {}  \n", envelope(EXPORT_SCHEMA_VERSION));
        assert!(parse_export_envelope(&padded).is_ok());
    }

    #[test]
    fn rejects_log_polluted_stdout() {
        let polluted = format!("INFO starting up\n{}", envelope(EXPORT_SCHEMA_VERSION));

        let error = parse_export_envelope(&polluted).unwrap_err().to_string();
        assert!(
            error.contains("logs must go to stderr"),
            "unexpected error: {error}"
        );
    }

    #[test]
    fn rejects_trailing_output_after_the_envelope() {
        let polluted = format!("{}\nINFO shutting down", envelope(EXPORT_SCHEMA_VERSION));
        assert!(parse_export_envelope(&polluted).is_err());
    }

    #[test]
    fn rejects_empty_stdout() {
        assert!(parse_export_envelope("   \n ").is_err());
    }

    #[test]
    fn rejects_a_bare_json_array() {
        // The shape the old heuristic scanned for must no longer be accepted.
        assert!(parse_export_envelope(r#"[{"name":"memo"}]"#).is_err());
    }

    #[test]
    fn rejects_a_mismatched_schema_version() {
        let error = parse_export_envelope(&envelope(EXPORT_SCHEMA_VERSION + 1))
            .unwrap_err()
            .to_string();
        assert!(
            error.contains("schema version"),
            "unexpected error: {error}"
        );
    }
}

#[cfg(test)]
mod assembly_tests {
    use super::{public_apis, run_prebuild, AppFrontend};
    use rstest::rstest;
    use std::path::{Path, PathBuf};
    use tempfile::TempDir;
    use yeollin_core::{
        compile_route_manifest, ContentCollectionInfo, ExportEnvelope, MenuConfig, PluginInfo,
        PluginSettingsInfo, RouteSource, EXPORT_SCHEMA_VERSION,
    };

    fn write(path: &Path, contents: &str) {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, contents).unwrap();
    }

    fn page(root: &Path, relative: &str) {
        write(
            &root.join(relative).join("page.tsx"),
            "export default function Page() { return null }",
        );
    }

    fn plugin(name: &str, dir: &Path) -> PluginInfo {
        PluginInfo {
            name: name.to_string(),
            version: "0.1.0".to_string(),
            author: None,
            title: None,
            title_ko: None,
            description: None,
            description_ko: None,
            always_in_menu: false,
            restores_trash: false,
            chooses_periods: false,
            sends_mail: false,
            personal_data: false,
            shows_activity: false,
            needs: vec![],
            set_up: vec![],
            serves_images: false,
            needs_images: false,
            in_menu: false,
            own_settings_page: false,
            public_api_routes: vec![],
            license: None,
            frontend_path: Some(dir.to_string_lossy().into_owned()),
            settings: None,
            collections: vec![],
            own_content: vec![],
        }
    }

    #[test]
    fn public_paths_are_listed_with_their_methods() {
        let mut plugin = plugin("auth", Path::new("auth"));
        plugin.public_api_routes = vec![
            "/api/auth/setup".to_string(),
            "/api/content/pages/published".to_string(),
        ];
        let openapi = serde_json::json!({
            "paths": { "/api/auth/setup": { "get": {}, "post": {}, "parameters": [] } }
        });
        assert_eq!(
            public_apis(&plugin, &openapi),
            [
                "GET /api/auth/setup",
                "POST /api/auth/setup",
                "GET /api/content/pages/published",
            ]
        );
    }

    /// One host app plus two plugin frontends, all inside a temp directory so
    /// the assembly never depends on the process working directory.
    fn fixture(tmp: &TempDir) -> (PathBuf, PathBuf, AppFrontend, ExportEnvelope) {
        let root = tmp.path();
        let app_dir = root.join("host");
        let output_dir = root.join("out");

        write(&app_dir.join("package.json"), r#"{"dependencies":{}}"#);
        page(&app_dir.join("app"), "(main)");

        // Mirrors a real plugin crate: the manifest sits beside `app/`, which is
        // what `frontend_path` points at.
        let alpha = root.join("plugin-alpha").join("app");
        page(&alpha, "(alpha)");
        page(&alpha, "(alpha)/items");
        page(&alpha, "security");

        let beta = root.join("plugin-beta").join("app");
        page(&beta, "(beta)");

        let frontend = AppFrontend {
            name: "host".to_string(),
            app_path: app_dir.join("app"),
        };

        let metadata = ExportEnvelope {
            schema_version: EXPORT_SCHEMA_VERSION,
            plugins: vec![plugin("plugin-alpha", &alpha), plugin("plugin-beta", &beta)],
            menus: vec![],
            routes: vec![],
        };

        (app_dir, output_dir, frontend, metadata)
    }

    fn tree(root: &Path) -> Vec<String> {
        let mut found = Vec::new();
        let mut stack = vec![root.to_path_buf()];
        while let Some(dir) = stack.pop() {
            let Ok(entries) = std::fs::read_dir(&dir) else {
                continue;
            };
            for entry in entries.flatten() {
                let path = entry.path();
                if path.is_dir() {
                    stack.push(path);
                } else if let Ok(rel) = path.strip_prefix(root) {
                    found.push(rel.to_string_lossy().replace('\\', "/"));
                }
            }
        }
        found.sort();
        found
    }

    #[tokio::test]
    async fn prebuild_assembles_two_plugins() {
        let tmp = TempDir::new().unwrap();
        let (app_dir, output_dir, frontend, metadata) = fixture(&tmp);

        run_prebuild(
            &output_dir,
            &app_dir,
            Some(&frontend),
            Some(&metadata),
            true,
            false,
        )
        .await
        .expect("prebuild must succeed");

        let files = tree(&output_dir);
        for expected in [
            "src/menus.json",
            "src/plugins.json",
            "src/app/(auth)/layout.tsx",
            "src/app/(auth)/plugin-alpha/page.tsx",
            "src/app/(auth)/plugin-alpha/items/page.tsx",
            "src/app/(auth)/plugin-alpha/security/page.tsx",
            "src/app/(auth)/plugin-beta/page.tsx",
        ] {
            assert!(
                files.contains(&expected.to_string()),
                "missing {expected} in assembled output:\n{}",
                files.join("\n")
            );
        }

        let plugins: Vec<PluginInfo> = serde_json::from_str(
            &std::fs::read_to_string(output_dir.join("src").join("plugins.json")).unwrap(),
        )
        .unwrap();
        assert_eq!(plugins.len(), 2);
        assert_eq!(plugins[0].name, "plugin-alpha");

        // Access rules are compiled into the binary, not emitted here, so a
        // second copy must never reappear in the generated app.
        assert!(
            !files.iter().any(|file| file.contains("route-manifest")),
            "prebuild must not emit a route manifest"
        );
    }

    /// The menu would otherwise lead to a page that does not exist.
    #[tokio::test]
    async fn a_route_without_a_page_fails_the_build() {
        let tmp = TempDir::new().unwrap();
        let (app_dir, output_dir, frontend, mut metadata) = fixture(&tmp);
        let alpha = PathBuf::from(metadata.plugins[0].frontend_path.as_ref().unwrap());
        metadata.routes = compile_route_manifest(&[RouteSource::plugin("plugin-alpha", &alpha)])
            .unwrap()
            .routes;
        let assemble = |metadata: ExportEnvelope| {
            let (output_dir, app_dir, frontend) = (&output_dir, &app_dir, &frontend);
            async move {
                run_prebuild(output_dir, app_dir, Some(frontend), Some(&metadata), true, false).await
            }
        };
        assemble(metadata.clone()).await.unwrap();

        std::fs::remove_dir_all(alpha.join("security")).unwrap();
        let error = assemble(metadata).await.unwrap_err().to_string();
        assert!(error.ends_with(": /plugin-alpha/security"), "{error}");
    }

    #[tokio::test]
    async fn only_the_plugins_of_a_build_bring_their_ui() {
        let tmp = TempDir::new().unwrap();
        let (app_dir, output_dir, frontend, mut metadata) = fixture(&tmp);
        for name in ["plugin-alpha", "plugin-beta"] {
            write(
                &tmp.path().join(name).join("ui").join("parts").join("List.tsx"),
                "export const List = () => null",
            );
        }
        for (left, expected) in [(2, ["plugin-alpha", "plugin-beta"].as_slice()), (1, &["plugin-alpha"])] {
            metadata.plugins.truncate(left);
            run_prebuild(&output_dir, &app_dir, Some(&frontend), Some(&metadata), true, false)
                .await
                .unwrap();
            let found: Vec<_> = tree(&output_dir)
                .into_iter()
                .filter(|file| file.ends_with("parts/List.tsx"))
                .collect();
            let expected: Vec<_> = expected
                .iter()
                .map(|name| format!("src/plugins/{name}/parts/List.tsx"))
                .collect();
            assert_eq!(found, expected);
        }
    }

    /// What other screens show of a plugin comes from the plugins of the build.
    #[tokio::test]
    async fn parts_are_collected_from_the_plugins_that_have_them() {
        let tmp = TempDir::new().unwrap();
        let (app_dir, output_dir, frontend, metadata) = fixture(&tmp);
        write(&tmp.path().join("plugin-alpha/ui/menu.ts"), "export const menu = {}");
        write(&tmp.path().join("plugin-beta/ui/menu.ts"), "export const menu = {}");
        write(&tmp.path().join("plugin-beta/ui/home.tsx"), "export const home = {}");
        run_prebuild(&output_dir, &app_dir, Some(&frontend), Some(&metadata), true, false)
            .await
            .unwrap();
        let part = |name: &str| {
            std::fs::read_to_string(output_dir.join("src/plugin-parts").join(name)).unwrap()
        };

        assert_eq!(
            part("menu.ts"),
            "import type { PluginMenu } from '@/lib/plugin-parts'\n\
             import { menu as part0 } from '@/plugins/plugin-alpha/menu'\n\
             import { menu as part1 } from '@/plugins/plugin-beta/menu'\n\n\
             export const parts: Record<string, PluginMenu> = {\n\
             \x20 'plugin-alpha': part0,\n\
             \x20 'plugin-beta': part1,\n}\n"
        );
        assert!(part("home.ts").contains("'plugin-beta': part0"));
        assert!(part("images.ts").ends_with("= {\n}\n"));
    }

    fn menu(plugin: &str, items: serde_json::Value) -> MenuConfig {
        serde_json::from_value(serde_json::json!({ "plugin": plugin, "items": items })).unwrap()
    }

    #[tokio::test]
    async fn only_the_icons_of_the_menu_are_imported() {
        let tmp = TempDir::new().unwrap();
        let (app_dir, output_dir, frontend, mut metadata) = fixture(&tmp);
        let entry = |icon: &str| serde_json::json!({ "id": "a", "label": "A", "path": "/a", "icon": icon });
        let mut in_a_section = entry("Cube");
        in_a_section["group"] = "site".into();
        metadata.menus = vec![
            menu("plugin-alpha", serde_json::json!([entry("Heartbeat"), in_a_section])),
            menu("plugin-beta", serde_json::json!([entry("Flag"), entry("Heartbeat")])),
        ];
        run_prebuild(&output_dir, &app_dir, Some(&frontend), Some(&metadata), true, false)
            .await
            .unwrap();
        assert_eq!(
            std::fs::read_to_string(output_dir.join("src/plugin-parts/icons.ts")).unwrap(),
            "import type { Icon } from '@phosphor-icons/react'\n\
             import { FlagIcon } from '@phosphor-icons/react/dist/ssr/Flag'\n\
             import { HeartbeatIcon } from '@phosphor-icons/react/dist/ssr/Heartbeat'\n\n\
             export const icons: Record<string, Icon> = {\n\
             \x20 Flag: FlagIcon,\n\
             \x20 Heartbeat: HeartbeatIcon,\n}\n"
        );

        metadata.menus = vec![menu("plugin-beta", serde_json::json!([entry("file-text")]))];
        let error = run_prebuild(&output_dir, &app_dir, Some(&frontend), Some(&metadata), true, false)
            .await
            .unwrap_err()
            .to_string();
        assert!(error.contains("`plugin-beta` has the icon `file-text`"), "{error}");
    }

    #[tokio::test]
    async fn one_plugin_may_bring_the_first_page() {
        let tmp = TempDir::new().unwrap();
        let (app_dir, output_dir, frontend, metadata) = fixture(&tmp);
        let assemble = || {
            run_prebuild(&output_dir, &app_dir, Some(&frontend), Some(&metadata), true, false)
        };
        let home = |plugin: &str| tmp.path().join(plugin).join("app/home/page.tsx");
        write(&home("plugin-beta"), "export default function Beta() { return null }");
        assemble().await.unwrap();
        let page = std::fs::read_to_string(output_dir.join("src/app/(auth)/page.tsx")).unwrap();
        assert!(page.contains("Beta"), "{page}");

        write(&home("plugin-alpha"), "export default function Alpha() { return null }");
        let error = assemble().await.unwrap_err().to_string();
        assert!(error.contains("`plugin-alpha` and `plugin-beta`"), "{error}");
    }

    #[rstest]
    #[case::nobody_shows_it(true, false, false)]
    #[case::shown(true, true, true)]
    #[case::nothing_to_show(false, false, true)]
    #[tokio::test]
    async fn personal_data_needs_someone_who_shows_its_use(
        #[case] personal_data: bool,
        #[case] shows_activity: bool,
        #[case] assembled: bool,
    ) {
        let tmp = TempDir::new().unwrap();
        let (app_dir, output_dir, frontend, mut metadata) = fixture(&tmp);
        metadata.plugins[0].personal_data = personal_data;
        metadata.plugins[1].shows_activity = shows_activity;
        let result =
            run_prebuild(&output_dir, &app_dir, Some(&frontend), Some(&metadata), true, false)
                .await;
        match result {
            Ok(()) => assert!(assembled),
            Err(error) => {
                assert!(!assembled);
                assert!(error.to_string().contains("`plugin-alpha`"), "{error}");
            }
        }
    }

    #[rstest]
    #[case::nothing_needed(&[], None)]
    #[case::there(&["plugin-beta"], None)]
    #[case::missing(&["plugin-beta", "policies"], Some("`plugin-alpha` needs `policies`"))]
    #[tokio::test]
    async fn some_plugins_need_others_by_name(
        #[case] needs: &[&str],
        #[case] refused: Option<&str>,
    ) {
        let tmp = TempDir::new().unwrap();
        let (app_dir, output_dir, frontend, mut metadata) = fixture(&tmp);
        metadata.plugins[0].needs = needs.iter().map(|name| name.to_string()).collect();
        let result =
            run_prebuild(&output_dir, &app_dir, Some(&frontend), Some(&metadata), true, false)
                .await;
        let error = result.err().map(|error| error.to_string());
        match refused {
            Some(reason) => assert!(error.is_some_and(|error| error.starts_with(reason))),
            None => assert_eq!(error, None),
        }
    }

    #[rstest]
    #[case::nobody_serves_them(true, false, false)]
    #[case::served(true, true, true)]
    #[case::not_needed(false, false, true)]
    #[tokio::test]
    async fn some_plugins_need_another_one_that_serves_images(
        #[case] needs_images: bool,
        #[case] serves_images: bool,
        #[case] assembled: bool,
    ) {
        let tmp = TempDir::new().unwrap();
        let (app_dir, output_dir, frontend, mut metadata) = fixture(&tmp);
        metadata.plugins[0].needs_images = needs_images;
        metadata.plugins[1].serves_images = serves_images;
        let result =
            run_prebuild(&output_dir, &app_dir, Some(&frontend), Some(&metadata), true, false)
                .await;
        match result {
            Ok(()) => assert!(assembled),
            Err(error) => {
                assert!(!assembled);
                assert!(error.to_string().contains("`plugin-alpha`"), "{error}");
            }
        }
    }

    #[tokio::test]
    async fn settings_pages_are_generated_or_overridden_per_plugin() {
        let tmp = TempDir::new().unwrap();
        let (app_dir, output_dir, frontend, mut metadata) = fixture(&tmp);
        metadata.plugins[0].settings = Some(PluginSettingsInfo {
            schema: serde_json::json!({
                "type": "object",
                "properties": { "enabled": { "type": "boolean" } }
            }),
            default_value: serde_json::json!({ "enabled": false }),
            api_path: "/api/plugin-alpha/settings".to_string(),
            page_path: "/plugin-alpha/settings".to_string(),
            custom_page: false,
        });
        metadata.plugins[1].settings = Some(PluginSettingsInfo {
            schema: serde_json::json!({ "type": "object" }),
            default_value: serde_json::json!({}),
            api_path: "/api/plugin-beta/settings".to_string(),
            page_path: "/plugin-beta/settings".to_string(),
            custom_page: true,
        });
        let beta_frontend = PathBuf::from(metadata.plugins[1].frontend_path.as_ref().unwrap());
        write(
            &beta_frontend.join("settings").join("page.tsx"),
            "export default function CustomSettings() { return null }",
        );

        run_prebuild(
            &output_dir,
            &app_dir,
            Some(&frontend),
            Some(&metadata),
            true,
            false,
        )
        .await
        .unwrap();

        let generated = std::fs::read_to_string(
            output_dir
                .join("src/app/(auth)/plugin-alpha/settings/page.tsx"),
        )
        .unwrap();
        assert!(generated.contains("PluginSettingsForm"));
        assert!(generated.contains("/api/plugin-alpha/settings"));
        assert!(generated.contains("enabled"));

        let custom = std::fs::read_to_string(
            output_dir.join("src/app/(auth)/plugin-beta/settings/page.tsx"),
        )
        .unwrap();
        assert!(custom.contains("CustomSettings"));
        assert!(!custom.contains("PluginSettingsForm"));

        // Also without typed settings, and in place of the page that only has the menu.
        metadata.plugins[1].settings = None;
        metadata.plugins[1].in_menu = true;
        for (own_settings_page, expected) in [(true, "CustomSettings"), (false, "MenuSettings")] {
            metadata.plugins[1].own_settings_page = own_settings_page;
            run_prebuild(
                &output_dir,
                &app_dir,
                Some(&frontend),
                Some(&metadata),
                true,
                false,
            )
            .await
            .unwrap();
            let page = output_dir.join("src/app/(auth)/plugin-beta/settings/page.tsx");
            assert!(std::fs::read_to_string(page).unwrap().contains(expected), "{expected}");
        }
    }

    #[tokio::test]
    async fn typed_content_pages_are_generated_from_exported_schema() {
        let tmp = TempDir::new().unwrap();
        let (app_dir, output_dir, frontend, mut metadata) = fixture(&tmp);
        metadata.plugins[0].collections.push(ContentCollectionInfo {
            name: "articles".to_string(),
            label: "Articles".to_string(),
            label_ko: Some("글".to_string()),
            order: 30,
            schema: serde_json::json!({
                "type": "object",
                "properties": { "body": { "type": "string" } },
                "required": ["body"],
            }),
            default_value: serde_json::json!({ "body": "" }),
            api_path: "/api/plugin-alpha/articles".to_string(),
            page_path: "/plugin-alpha/articles".to_string(),
            public_api_path: "/api/plugin-alpha/articles/published".to_string(),
        });

        run_prebuild(
            &output_dir,
            &app_dir,
            Some(&frontend),
            Some(&metadata),
            true,
            false,
        )
        .await
        .unwrap();

        let generated = std::fs::read_to_string(
            output_dir.join("src/app/(auth)/plugin-alpha/articles/page.tsx"),
        )
        .unwrap();
        assert!(generated.contains("ContentCollectionCrud"));
        assert!(generated.contains("/api/plugin-alpha/articles"));
        assert!(generated.contains("\"body\""));
        assert!(generated.contains("defaultValue"));
    }

    #[tokio::test]
    async fn prebuild_is_deterministic_across_runs() {
        let tmp = TempDir::new().unwrap();
        let (app_dir, output_dir, frontend, metadata) = fixture(&tmp);

        run_prebuild(
            &output_dir,
            &app_dir,
            Some(&frontend),
            Some(&metadata),
            true,
            false,
        )
        .await
        .unwrap();
        let first = tree(&output_dir);

        run_prebuild(
            &output_dir,
            &app_dir,
            Some(&frontend),
            Some(&metadata),
            true,
            false,
        )
        .await
        .unwrap();
        let second = tree(&output_dir);

        assert_eq!(first, second, "re-running prebuild changed the output tree");
    }

    #[tokio::test]
    async fn prebuild_without_metadata_emits_empty_manifests() {
        let tmp = TempDir::new().unwrap();
        let (app_dir, output_dir, frontend, _) = fixture(&tmp);

        run_prebuild(&output_dir, &app_dir, Some(&frontend), None, true, false)
            .await
            .unwrap();

        let plugins = std::fs::read_to_string(output_dir.join("src").join("plugins.json")).unwrap();
        assert_eq!(plugins.trim(), "[]");

        let files = tree(&output_dir);
        assert!(
            !files.iter().any(|f| f.contains("plugin-alpha")),
            "no plugin frontend should be copied without metadata"
        );
    }

    fn manifest_of(tmp: &TempDir, plugin: &str, contents: &str) {
        write(&tmp.path().join(plugin).join("package.json"), contents);
    }

    fn dependencies_of(output_dir: &Path) -> serde_json::Value {
        let raw = std::fs::read_to_string(output_dir.join("package.json")).unwrap();
        serde_json::from_str::<serde_json::Value>(&raw).unwrap()["dependencies"].clone()
    }

    async fn assemble(
        tmp: &TempDir,
        app_dir: &Path,
        output_dir: &Path,
        frontend: &AppFrontend,
        metadata: &ExportEnvelope,
    ) -> anyhow::Result<()> {
        // The template supplies the base dependency set the plugins merge into.
        write(
            &output_dir.join("package.json"),
            r#"{"dependencies":{"react":"^19.2.8"},"devDependencies":{}}"#,
        );
        let _ = tmp;
        run_prebuild(
            output_dir,
            app_dir,
            Some(frontend),
            Some(metadata),
            false,
            false,
        )
        .await
    }

    #[tokio::test]
    async fn plugin_dependencies_reach_the_generated_app() {
        let tmp = TempDir::new().unwrap();
        let (app_dir, output_dir, frontend, metadata) = fixture(&tmp);
        manifest_of(
            &tmp,
            "plugin-alpha",
            r#"{"dependencies":{"dayjs":"^1.11.23"}}"#,
        );

        assemble(&tmp, &app_dir, &output_dir, &frontend, &metadata)
            .await
            .expect("prebuild must succeed");

        assert_eq!(dependencies_of(&output_dir)["dayjs"], "^1.11.23");
    }

    #[tokio::test]
    async fn plugin_dev_dependencies_stay_local() {
        let tmp = TempDir::new().unwrap();
        let (app_dir, output_dir, frontend, metadata) = fixture(&tmp);
        manifest_of(
            &tmp,
            "plugin-alpha",
            r#"{"devDependencies":{"typescript":"^7.0"}}"#,
        );

        assemble(&tmp, &app_dir, &output_dir, &frontend, &metadata)
            .await
            .unwrap();

        // A plugin's devDependencies configure its own editor and typecheck run;
        // the assembled app takes its tooling from the template.
        assert!(dependencies_of(&output_dir)["typescript"].is_null());
    }

    #[tokio::test]
    async fn identical_requirements_merge_quietly() {
        let tmp = TempDir::new().unwrap();
        let (app_dir, output_dir, frontend, metadata) = fixture(&tmp);
        manifest_of(
            &tmp,
            "plugin-alpha",
            r#"{"dependencies":{"dayjs":"^1.11.23"}}"#,
        );
        manifest_of(
            &tmp,
            "plugin-beta",
            r#"{"dependencies":{"dayjs":"^1.11.23"}}"#,
        );

        assemble(&tmp, &app_dir, &output_dir, &frontend, &metadata)
            .await
            .expect("agreeing plugins must merge");

        assert_eq!(dependencies_of(&output_dir)["dayjs"], "^1.11.23");
    }

    #[tokio::test]
    async fn conflicting_requirements_fail_with_both_sides_named() {
        let tmp = TempDir::new().unwrap();
        let (app_dir, output_dir, frontend, metadata) = fixture(&tmp);
        manifest_of(
            &tmp,
            "plugin-alpha",
            r#"{"dependencies":{"dayjs":"^1.11.23"}}"#,
        );
        manifest_of(
            &tmp,
            "plugin-beta",
            r#"{"dependencies":{"dayjs":"^2.0.0"}}"#,
        );

        let error = assemble(&tmp, &app_dir, &output_dir, &frontend, &metadata)
            .await
            .expect_err("disagreeing plugins must not silently resolve")
            .to_string();

        assert!(error.contains("dayjs"), "unexpected error: {error}");
        assert!(error.contains("plugin-alpha"), "unexpected error: {error}");
        assert!(error.contains("plugin-beta"), "unexpected error: {error}");
    }

    #[tokio::test]
    async fn a_plugin_may_not_contradict_the_template() {
        let tmp = TempDir::new().unwrap();
        let (app_dir, output_dir, frontend, metadata) = fixture(&tmp);
        manifest_of(
            &tmp,
            "plugin-alpha",
            r#"{"dependencies":{"react":"^18.0.0"}}"#,
        );

        let error = assemble(&tmp, &app_dir, &output_dir, &frontend, &metadata)
            .await
            .expect_err("a plugin must not silently downgrade a template dependency")
            .to_string();

        assert!(error.contains("react"), "unexpected error: {error}");
    }
}
