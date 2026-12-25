//! Build command
//!
//! Runs prebuild, then builds vinext for static export and the Rust binary.
//! Expects to be run from a directory containing api/ and/or app/ subdirectories.

use anyhow::{Context, Result};
use clap::Args;
use std::path::Path;
use std::process::Stdio;
use tokio::{fs, process::Command};
use tracing::info;

use super::bun_command;
use super::prebuild::{
    copy_dir_contents_parallel, detect_crate_dir, detect_current_app, export_metadata,
    find_binary_path, frontend_of_plugins, run_prebuild,
};

#[derive(Args)]
pub struct BuildArgs {
    /// Skip prebuild step
    #[arg(long)]
    pub skip_prebuild: bool,

    /// Build in release mode
    #[arg(long, default_value = "true")]
    pub release: bool,

    /// Skip frontend build
    #[arg(long)]
    pub skip_frontend: bool,

    /// Skip backend build
    #[arg(long)]
    pub skip_backend: bool,
}

pub async fn run(args: BuildArgs) -> Result<()> {
    let current_dir = std::env::current_dir()?;
    let crate_dir = detect_crate_dir();
    let frontend = detect_current_app();

    info!("Build starting...");
    info!("  Current dir: {}", current_dir.display());
    info!("  Has crate:   {}", crate_dir.is_some());
    info!("  Has app/:    {}", frontend.is_some());

    if crate_dir.is_none() && frontend.is_none() {
        anyhow::bail!("No Cargo.toml or app/ directory found. Run from an app/plugin directory.");
    }

    let yeollin_app_dir = current_dir.join(".yeollin").join("app");

    // 1. Build crate first (debug mode for menu export)
    if let Some(ref crate_path) = crate_dir {
        info!("Building crate (debug)...");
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

    // 2. Export metadata from binary (after build)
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

    // 3. Run prebuild if not skipped and we have frontend
    if !args.skip_prebuild && frontend.is_some() {
        info!("Running prebuild...");
        run_prebuild(
            &yeollin_app_dir,
            &current_dir,
            frontend.as_ref(),
            metadata.as_ref(),
            true,  // copy_mode
            false, // use_proxy - always false for production build
        )
        .await?;
    }

    // 4. Install dependencies and build frontend
    if !args.skip_frontend && frontend.is_some() {
        info!("Installing frontend dependencies...");
        let install_status = bun_command()
            .current_dir(&yeollin_app_dir)
            .args(["install"])
            .stdout(Stdio::inherit())
            .stderr(Stdio::inherit())
            .status()
            .await
            .context("Failed to run bun install")?;

        if !install_status.success() {
            anyhow::bail!("bun install failed");
        }

        info!("Building frontend (vinext static export)...");
        let status = bun_command()
            .current_dir(&yeollin_app_dir)
            .args(["run", "--bun", "build"])
            .stdout(Stdio::inherit())
            .stderr(Stdio::inherit())
            .status()
            .await
            .context("Failed to run vinext build")?;

        if !status.success() {
            anyhow::bail!("vinext build failed");
        }

        let vinext_output_dir = yeollin_app_dir.join("dist").join("client");
        let static_output_dir = yeollin_app_dir.join("out");

        if !vinext_output_dir.is_dir() {
            anyhow::bail!(
                "vinext client output not found: {}",
                vinext_output_dir.display()
            );
        }

        if static_output_dir.exists() {
            fs::remove_dir_all(&static_output_dir)
                .await
                .with_context(|| {
                    format!(
                        "Failed to remove previous static output: {}",
                        static_output_dir.display()
                    )
                })?;
        }

        copy_dir_contents_parallel(&vinext_output_dir, &static_output_dir)
            .await
            .with_context(|| {
                format!(
                    "Failed to copy vinext client output from {} to {}",
                    vinext_output_dir.display(),
                    static_output_dir.display()
                )
            })?;

        let missing = missing_pages(&yeollin_app_dir.join("src").join("app"), &static_output_dir)?;
        if !missing.is_empty() {
            anyhow::bail!(
                "vinext left out {}, so these addresses would answer 404. A page that reads \
                 the query string with `useSearchParams` has to sit inside `<Suspense>`",
                missing.join(", ")
            );
        }

        info!("Frontend build complete: {}", static_output_dir.display());
    }

    // 5. Build Rust binary in release mode
    if !args.skip_backend {
        if let Some(ref crate_path) = crate_dir {
            info!("Building backend (Rust release)...");

            let mut cargo_args = vec!["build"];
            if args.release {
                cargo_args.push("--release");
            }

            let status = Command::new("cargo")
                .current_dir(crate_path)
                .args(&cargo_args)
                .stdout(Stdio::inherit())
                .stderr(Stdio::inherit())
                .status()
                .await
                .context("Failed to run cargo build")?;

            if !status.success() {
                anyhow::bail!("Cargo build failed");
            }

            let profile = if args.release { "release" } else { "debug" };
            info!("Backend build complete: target/{}/", profile);
        }
    }

    info!("Build complete!");
    Ok(())
}

/// Pages that have a source file but no HTML.
///
/// vinext skips a page it cannot render ahead of time and still succeeds.
fn missing_pages(app_dir: &Path, output_dir: &Path) -> Result<Vec<String>> {
    fn visit(dir: &Path, route: &str, output: &Path, missing: &mut Vec<String>) -> Result<()> {
        let html = match route {
            "" => "index.html".to_string(),
            _ => format!("{}.html", &route[1..]),
        };
        if dir.join("page.tsx").is_file() && !output.join(html).is_file() {
            missing.push(if route.is_empty() { "/" } else { route }.to_string());
        }
        for entry in std::fs::read_dir(dir)? {
            let entry = entry?;
            let name = entry.file_name().to_string_lossy().into_owned();
            // Dynamic segments have no page of their own to render.
            if !entry.file_type()?.is_dir() || name.starts_with('[') {
                continue;
            }
            if name.starts_with('(') {
                visit(&entry.path(), route, output, missing)?;
            } else {
                visit(&entry.path(), &format!("{route}/{name}"), output, missing)?;
            }
        }
        Ok(())
    }

    let mut missing = vec![];
    visit(app_dir, "", output_dir, &mut missing)?;
    missing.sort();
    Ok(missing)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_page_without_html_is_reported() {
        let root = tempfile::tempdir().unwrap();
        let write = |path: &str| {
            let path = root.path().join(path);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, "").unwrap();
        };
        for page in ["(auth)", "(auth)/forms", "(auth)/forms/list", "(auth)/forms/[id]"] {
            write(&format!("app/{page}/page.tsx"));
        }
        write("out/index.html");
        write("out/forms.html");
        let missing = || missing_pages(&root.path().join("app"), &root.path().join("out")).unwrap();

        assert_eq!(missing(), ["/forms/list"]);
        write("out/forms/list.html");
        assert_eq!(missing(), Vec::<String>::new());
    }
}
