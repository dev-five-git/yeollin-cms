//! Plugin registration commands.
//!
//! Cargo resolves the dependency graph before proc macros run, so a plugin
//! cannot be discovered at compile time — the application must declare it as a
//! dependency *and* list it in `yeollin_app!`. Missing either one fails to
//! compile or silently omits the plugin, so both edits belong to one command.

use std::{
    path::{Path, PathBuf},
    process::Stdio,
};

use anyhow::{Context, Result};
use clap::{Args, Subcommand};
use tokio::{fs, process::Command};
use tracing::{info, warn};

#[derive(Args)]
pub struct PluginArgs {
    #[command(subcommand)]
    pub command: PluginCommand,
}

#[derive(Subcommand)]
pub enum PluginCommand {
    /// Register a plugin with an application
    Add(AddArgs),
    /// Report plugins that are half-registered
    Doctor(DoctorArgs),
    /// Print what the plugins of an application do, need, and bring
    Catalog(super::catalog::CatalogArgs),
}

#[derive(Args)]
pub struct AddArgs {
    /// Plugin crate name, for example `media-library`
    ///
    /// Without a crate in `plugins/`, it is taken from where `yeollin-app` comes from.
    pub name: String,

    /// Application directory (default: current directory)
    #[arg(long)]
    pub app: Option<PathBuf>,
}

#[derive(Args)]
pub struct DoctorArgs {
    /// Application directory (default: current directory)
    #[arg(long)]
    pub app: Option<PathBuf>,
}

pub async fn run(args: PluginArgs) -> Result<()> {
    match args.command {
        PluginCommand::Add(args) => add(args).await,
        PluginCommand::Doctor(args) => doctor(args).await,
        PluginCommand::Catalog(args) => super::catalog::run(args).await,
    }
}

/// An application's two registration points, read from disk.
struct Registration {
    app_dir: PathBuf,
    manifest: PathBuf,
    main_rs: PathBuf,
    /// Names of every declared dependency
    declared: Vec<String>,
    /// Those that are plugins: crates in `plugins/`, and what comes from the git
    /// repository of `yeollin-app`
    dependencies: Vec<String>,
    /// Module idents listed in `yeollin_app! { plugins: [...] }`
    listed: Vec<String>,
}

fn to_ident(name: &str) -> String {
    name.replace('-', "_")
}

fn resolve_app_dir(app: Option<PathBuf>) -> Result<PathBuf> {
    let dir = match app {
        // Whoever looks for the workspace goes up from here.
        Some(dir) => std::path::absolute(dir)?,
        None => std::env::current_dir()?,
    };

    if !dir.join("Cargo.toml").is_file() {
        anyhow::bail!(
            "{} is not a crate directory (no Cargo.toml). Pass --app <dir>.",
            dir.display()
        );
    }

    Ok(dir)
}

/// Walk up from the application to the manifest that declares `[workspace]`.
fn workspace_root(app_dir: &Path) -> Result<PathBuf> {
    for ancestor in app_dir.ancestors() {
        let manifest = ancestor.join("Cargo.toml");
        if manifest.is_file() {
            let raw = std::fs::read_to_string(&manifest).unwrap_or_default();
            if raw.contains("[workspace]") {
                return Ok(ancestor.to_path_buf());
            }
        }
    }

    anyhow::bail!("could not find a workspace root above {}", app_dir.display())
}

async fn read_registration(app_dir: PathBuf) -> Result<Registration> {
    let manifest = app_dir.join("Cargo.toml");
    let main_rs = app_dir.join("src").join("main.rs");

    let manifest_raw = fs::read_to_string(&manifest)
        .await
        .with_context(|| format!("reading {}", manifest.display()))?;
    let document: toml_edit::DocumentMut = manifest_raw.parse()?;

    let root = workspace_root(&app_dir)
        .and_then(|root| Ok(std::fs::read_to_string(root.join("Cargo.toml"))?.parse()?))
        .unwrap_or_default();
    let framework = document
        .get("dependencies")
        .and_then(|deps| deps.get("yeollin-app"))
        .and_then(|entry| git_source("yeollin-app", entry, &root));

    let mut declared = vec![];
    let mut dependencies = vec![];
    if let Some(deps) = document.get("dependencies").and_then(|deps| deps.as_table_like()) {
        for (name, value) in deps.iter() {
            declared.push(name.to_string());
            let is_local = value
                .get("path")
                .and_then(|path| path.as_str())
                .is_some_and(|path| path.replace('\\', "/").contains("/plugins/"));
            let comes_along = !name.starts_with("yeollin-")
                && git_source(name, value, &root)
                    .zip(framework.as_ref())
                    .is_some_and(|(own, framework)| {
                        let address = |source: &toml_edit::InlineTable| {
                            source.get("git").and_then(|git| git.as_str().map(str::to_string))
                        };
                        address(&own) == address(framework)
                    });
            if is_local || comes_along {
                dependencies.push(name.to_string());
            }
        }
    }

    let listed = match fs::read_to_string(&main_rs).await {
        Ok(source) => parse_plugin_list(&source),
        Err(_) => vec![],
    };

    Ok(Registration {
        app_dir,
        manifest,
        main_rs,
        declared,
        dependencies,
        listed,
    })
}

/// Where a dependency comes from if that is a git repository, also when the workspace says so.
fn git_source(
    name: &str,
    entry: &toml_edit::Item,
    root: &toml_edit::DocumentMut,
) -> Option<toml_edit::InlineTable> {
    let is_shared = entry.get("workspace").and_then(|own| own.as_bool()) == Some(true);
    let entry = match is_shared {
        true => root.get("workspace")?.get("dependencies")?.get(name)?,
        false => entry,
    };
    let entry = entry.as_table_like()?;
    entry.get("git")?;
    let mut source = toml_edit::InlineTable::new();
    for key in ["git", "branch", "tag", "rev"] {
        if let Some(value) = entry.get(key).and_then(|value| value.as_str()) {
            source.insert(key, value.into());
        }
    }
    Some(source)
}

/// Extract the idents from `yeollin_app! { plugins: [a, b] }`.
fn parse_plugin_list(source: &str) -> Vec<String> {
    let Some(start) = source.find("plugins:") else {
        return vec![];
    };
    let after = &source[start + "plugins:".len()..];
    let Some(open) = after.find('[') else {
        return vec![];
    };
    let Some(close) = after[open..].find(']') else {
        return vec![];
    };

    after[open + 1..open + close]
        .split(',')
        .map(str::trim)
        .filter(|entry| !entry.is_empty())
        .map(str::to_string)
        .collect()
}

fn replace_plugin_list(source: &str, entries: &[String]) -> Option<String> {
    let start = source.find("plugins:")?;
    let after = &source[start + "plugins:".len()..];
    let open = after.find('[')?;
    let close = after[open..].find(']')?;

    let absolute_open = start + "plugins:".len() + open;
    let absolute_close = absolute_open + close;

    let mut replaced = String::with_capacity(source.len() + 32);
    replaced.push_str(&source[..absolute_open + 1]);
    replaced.push_str(&entries.join(", "));
    replaced.push_str(&source[absolute_close..]);
    Some(replaced)
}

async fn add(args: AddArgs) -> Result<()> {
    let app_dir = resolve_app_dir(args.app)?;
    let root = workspace_root(&app_dir)?;
    let places = [app_dir.join("Cargo.toml"), app_dir.join("src").join("main.rs"), root.join("Cargo.lock")];
    let mut before = vec![];
    for place in &places {
        before.push(fs::read(place).await.ok());
    }

    if !register(app_dir, &root, &args.name).await? {
        info!(plugin = %args.name, "Nothing to do");
        return Ok(());
    }
    if let Err(error) = lock(&root, before[2].as_deref()).await {
        for (place, content) in places.iter().zip(before) {
            match content {
                Some(content) => fs::write(place, content).await?,
                None => fs::remove_file(place).await.or_else(|error| match error.kind() {
                    std::io::ErrorKind::NotFound => Ok(()),
                    _ => Err(error),
                })?,
            }
        }
        return Err(error.context(format!("could not add `{}`, and nothing has changed", args.name)));
    }
    info!(plugin = %args.name, "Registered");
    Ok(())
}

/// Whether anything was missing in the two places.
async fn register(app_dir: PathBuf, root: &Path, name: &str) -> Result<bool> {
    let registration = read_registration(app_dir).await?;
    let ident = to_ident(name);

    let mut changed = false;

    if registration.declared.iter().any(|own| own == name) {
        info!(plugin = %name, "Already a dependency");
    } else {
        add_dependency(&registration, root, name).await?;
        changed = true;
    }

    if registration.listed.contains(&ident) {
        info!(plugin = %ident, "Already listed in yeollin_app!");
    } else {
        add_to_plugin_list(&registration, &ident).await?;
        changed = true;
    }

    Ok(changed)
}

/// Write the plugin into `Cargo.lock`, from the commit of the framework that is there already.
/// Left to itself, Cargo takes the latest one of the branch for everything, which is an upgrade
/// that nobody has asked for.
async fn lock(root: &Path, before: Option<&[u8]>) -> Result<()> {
    let before = before.map(String::from_utf8_lossy);
    let commit = before.as_deref().and_then(framework_commit);
    let arguments = match commit {
        Some(commit) => vec!["update", "-p", "yeollin-app", "--precise", commit],
        None => vec!["metadata", "--format-version", "1"],
    };
    let output = Command::new("cargo")
        .current_dir(root)
        .args(arguments)
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .output()
        .await
        .context("Failed to run `cargo`")?;
    if output.status.success() {
        return Ok(());
    }
    let said = String::from_utf8_lossy(&output.stderr);
    let said = said.trim();
    match commit {
        Some(commit) if said.contains("no matching package named") => anyhow::bail!(
            "Yeollin CMS does not have it at {}, which this application uses. Check the name, or upgrade first: read `Upgrading` in its CHANGELOG.md, change its `tag` in every Cargo.toml, and run `cargo update -p yeollin-app`\n{said}",
            &commit[..7]
        ),
        _ => anyhow::bail!("Cargo says:\n{said}"),
    }
}

/// The commit of the framework that a `Cargo.lock` has, if it comes from git.
fn framework_commit(lockfile: &str) -> Option<&str> {
    let (_, package) = lockfile.split_once("name = \"yeollin-app\"")?;
    let (package, _) = package.split_once("[[package]]").unwrap_or((package, ""));
    let (_, source) = package.split_once("source = \"git+")?;
    let (source, _) = source.split_once('"')?;
    let (_, commit) = source.rsplit_once('#')?;
    (commit.len() >= 7 && commit.is_ascii()).then_some(commit)
}

async fn add_dependency(registration: &Registration, root: &Path, name: &str) -> Result<()> {
    let raw = fs::read_to_string(&registration.manifest).await?;
    let mut document: toml_edit::DocumentMut = raw.parse()?;

    let plugin_dir = root.join("plugins").join(name);
    let entry = if plugin_dir.join("Cargo.toml").is_file() {
        let relative = relative_plugin_path(&registration.app_dir, root, name);
        toml_edit::InlineTable::from_iter([("path", relative)])
    } else {
        let workspace = fs::read_to_string(root.join("Cargo.toml")).await?.parse()?;
        document
            .get("dependencies")
            .and_then(|deps| deps.get("yeollin-app"))
            .and_then(|entry| git_source("yeollin-app", entry, &workspace))
            .with_context(|| {
                format!(
                    "no plugin crate at {}. Create it first with `yeollin init {name}`.",
                    plugin_dir.display()
                )
            })?
    };

    document["dependencies"][name] = toml_edit::value(entry);

    fs::write(&registration.manifest, document.to_string()).await?;
    info!(plugin = %name, "Added dependency");
    Ok(())
}

/// Path from the application crate to a plugin crate, in Cargo's forward-slash form.
fn relative_plugin_path(app_dir: &Path, root: &Path, plugin: &str) -> String {
    let depth = app_dir
        .strip_prefix(root)
        .map(|rest| rest.components().count())
        .unwrap_or(2);

    let up = "../".repeat(depth.max(1));
    format!("{up}plugins/{plugin}")
}

async fn add_to_plugin_list(registration: &Registration, ident: &str) -> Result<()> {
    let source = fs::read_to_string(&registration.main_rs)
        .await
        .with_context(|| format!("reading {}", registration.main_rs.display()))?;

    let mut entries = parse_plugin_list(&source);
    if entries.is_empty() && !source.contains("plugins:") {
        anyhow::bail!(
            "could not find a `yeollin_app! {{ plugins: [...] }}` list in {}",
            registration.main_rs.display()
        );
    }

    // Not sorted: people see the plugins in this order.
    entries.push(ident.to_string());

    let updated = replace_plugin_list(&source, &entries).with_context(|| {
        format!(
            "could not rewrite the plugin list in {}",
            registration.main_rs.display()
        )
    })?;

    fs::write(&registration.main_rs, updated).await?;
    info!(plugin = %ident, "Added to yeollin_app!");
    Ok(())
}

async fn doctor(args: DoctorArgs) -> Result<()> {
    let app_dir = resolve_app_dir(args.app)?;
    let registration = read_registration(app_dir).await?;

    let mut problems = 0usize;

    for name in &registration.dependencies {
        let ident = to_ident(name);
        if !registration.listed.contains(&ident) {
            warn!(
                plugin = %name,
                "Declared as a dependency but missing from yeollin_app!; its routes and migrations will not load"
            );
            problems += 1;
        }
    }

    for ident in &registration.listed {
        let expected = ident.replace('_', "-");
        if !registration
            .declared
            .iter()
            .any(|name| to_ident(name) == *ident)
        {
            warn!(
                plugin = %expected,
                "Listed in yeollin_app! but not declared as a dependency; the crate will not resolve"
            );
            problems += 1;
        }
    }

    let mut seen = std::collections::HashSet::new();
    for ident in &registration.listed {
        if !seen.insert(ident) {
            warn!(plugin = %ident, "Listed twice in yeollin_app!");
            problems += 1;
        }
    }

    if problems == 0 {
        info!(
            plugins = registration.listed.len(),
            "Every plugin is registered on both sides"
        );
        return Ok(());
    }

    anyhow::bail!("{problems} registration problem(s); run `yeollin plugin add <name>` to fix")
}

#[cfg(test)]
mod tests {
    use std::{path::Path, process::Command};

    use rstest::rstest;

    use super::{
        add, doctor, framework_commit, parse_plugin_list, register, replace_plugin_list, to_ident,
        AddArgs, DoctorArgs,
    };

    /// An application in a repository of its own, which gets the framework from git.
    fn outside_project(shared: bool) -> tempfile::TempDir {
        let root = tempfile::tempdir().unwrap();
        let git = r#"{ git = "https://example.com/cms", branch = "main" }"#;
        let write = |path: &str, content: &str| {
            let path = root.path().join(path);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, content).unwrap();
        };
        write(
            "Cargo.toml",
            &format!("[workspace]\nmembers = [\"apps/admin\"]\n[workspace.dependencies]\nyeollin-app = {git}\nsite = {git}\n"),
        );
        let own = if shared { "{ workspace = true }" } else { git };
        write(
            "apps/admin/Cargo.toml",
            &format!("[package]\nname = \"admin\"\n[dependencies]\nserde = \"1\"\nyeollin-app = {own}\nsite = {own}\nauth = {git}\n"),
        );
        write("apps/admin/src/main.rs", "yeollin_app! { plugins: [site, auth] }");
        write("plugins/orders/Cargo.toml", "[package]\nname = \"orders\"\n");
        root
    }

    #[rstest]
    #[case::declared_in_the_application(false)]
    #[case::declared_in_the_workspace(true)]
    #[tokio::test]
    async fn plugins_can_come_from_the_repository_of_the_framework(#[case] shared: bool) {
        let root = outside_project(shared);
        let app = Some(root.path().join("apps/admin"));
        let check = || doctor(DoctorArgs { app: app.clone() });
        check().await.unwrap();

        for name in ["orders", "audit-log", "audit-log"] {
            register(app.clone().unwrap(), root.path(), name).await.unwrap();
        }
        check().await.unwrap();
        let read = |path: &str| std::fs::read_to_string(root.path().join("apps/admin").join(path)).unwrap();
        let manifest = read("Cargo.toml");
        for line in [
            r#"orders = { path = "../../plugins/orders" }"#,
            r#"audit-log = { git = "https://example.com/cms", branch = "main" }"#,
        ] {
            assert!(manifest.contains(line), "{line} is not in {manifest}");
        }
        // In the order in which people see them.
        assert_eq!(parse_plugin_list(&read("src/main.rs")), ["site", "auth", "orders", "audit_log"]);

        std::fs::write(root.path().join("apps/admin/src/main.rs"), "yeollin_app! { plugins: [site, orders, audit_log] }").unwrap();
        assert!(check().await.is_err(), "`auth` would be left out");
    }

    #[tokio::test]
    async fn a_plugin_that_is_nowhere_is_refused() {
        let root = outside_project(false);
        let app = root.path().join("apps/admin");
        std::fs::write(app.join("Cargo.toml"), "[package]\nname = \"admin\"\n[dependencies]\nyeollin-app = { path = \"../../crates/app\" }\n").unwrap();
        let refused = add(AddArgs { name: "nowhere".to_string(), app: Some(app) }).await;
        assert!(refused.unwrap_err().to_string().contains("yeollin init nowhere"));
    }

    /// Adding a plugin does not upgrade the framework.
    #[tokio::test]
    async fn a_plugin_comes_from_the_commit_that_is_there() {
        let root = tempfile::tempdir().unwrap();
        let write = |path: &str, content: &str| {
            let path = root.path().join(path);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, content).unwrap();
        };
        let git = |arguments: &[&str]| {
            let who = ["-c", "user.name=test", "-c", "user.email=test@example.com"];
            let done = Command::new("git").current_dir(root.path().join("cms")).args(who).args(arguments).output().unwrap();
            assert!(done.status.success(), "{done:?}");
        };
        let krate = |name: &str| {
            write(&format!("cms/{name}/Cargo.toml"), &format!("[package]\nname = \"{name}\"\nversion = \"0.1.0\"\n"));
            write(&format!("cms/{name}/src/lib.rs"), "");
        };
        write("cms/Cargo.toml", "[workspace]\nresolver = \"2\"\nmembers = [\"*-*\"]\n");
        krate("yeollin-app");
        krate("audit-log");
        git(&["init", "-q", "-b", "main"]);
        git(&["add", "-A"]);
        git(&["commit", "-qm", "first"]);

        let address = format!("file://{}", root.path().join("cms").display());
        write("own/Cargo.toml", "[workspace]\nresolver = \"2\"\nmembers = [\"apps/admin\"]\n");
        write("own/apps/admin/Cargo.toml", &format!("[package]\nname = \"admin\"\nversion = \"0.1.0\"\n[dependencies]\nyeollin-app = {{ git = \"{address}\", branch = \"main\" }}\n"));
        write("own/apps/admin/src/main.rs", "yeollin_app! { plugins: [] }");
        let own = root.path().join("own");
        let commit = |own: &Path| {
            let lockfile = std::fs::read_to_string(own.join("Cargo.lock")).unwrap();
            framework_commit(&lockfile).unwrap().to_string()
        };
        let add = |name: &str| add(AddArgs { name: name.to_string(), app: Some(own.join("apps/admin")) });
        let cargo = |arguments: &[&str]| Command::new("cargo").current_dir(&own).args(arguments).output().unwrap();
        assert!(cargo(&["metadata", "--format-version", "1"]).status.success());
        let first = commit(&own);

        krate("live-chat");
        git(&["add", "-A"]);
        git(&["commit", "-qm", "second"]);
        add("audit-log").await.unwrap();
        assert_eq!(commit(&own), first, "nobody has asked for an upgrade");
        assert!(cargo(&["metadata", "--format-version", "1", "--locked"]).status.success());

        let read = || {
            ["Cargo.lock", "apps/admin/Cargo.toml", "apps/admin/src/main.rs"]
                .map(|path| std::fs::read_to_string(own.join(path)).unwrap())
        };
        let before = read();
        let refused = format!("{:#}", add("live-chat").await.unwrap_err());
        for told in ["could not add `live-chat`, and nothing has changed", &first[..7], "upgrade first"] {
            assert!(refused.contains(told), "{told}: {refused}");
        }
        assert_eq!(read(), before);

        assert!(cargo(&["update"]).status.success());
        assert_ne!(commit(&own), first);
        add("live-chat").await.unwrap();

        // Without a lockfile there is nothing to keep.
        std::fs::remove_file(own.join("Cargo.lock")).unwrap();
        assert!(add("no-such").await.is_err());
        assert!(!own.join("Cargo.lock").exists());
    }

    const SOURCE: &str = r#"
    let app = yeollin::yeollin_app! {
        plugins: [auth, example_plugin],
        openapi: "openapi.json",
    };
"#;

    #[test]
    fn reads_the_declared_plugins() {
        assert_eq!(parse_plugin_list(SOURCE), vec!["auth", "example_plugin"]);
    }

    #[test]
    fn reads_an_empty_list() {
        assert!(parse_plugin_list("plugins: [],").is_empty());
    }

    #[test]
    fn ignores_a_source_without_a_list() {
        assert!(parse_plugin_list("fn main() {}").is_empty());
    }

    #[test]
    fn rewrites_only_the_list() {
        let updated = replace_plugin_list(
            SOURCE,
            &["auth".to_string(), "example_plugin".to_string(), "memo".to_string()],
        )
        .unwrap();

        assert!(updated.contains("plugins: [auth, example_plugin, memo]"));
        assert!(
            updated.contains(r#"openapi: "openapi.json""#),
            "surrounding macro fields must survive"
        );
    }

    #[rstest]
    #[case::from_git("source = \"git+https://example.com/cms?branch=main#0123456789\"", Some("0123456789"))]
    #[case::of_a_version("source = \"git+https://example.com/cms?tag=v0.1.0#0123456789\"", Some("0123456789"))]
    #[case::beside_it("dependencies = []", None)]
    #[case::of_the_next("[[package]]\nname = \"z\"\nsource = \"git+https://example.com/z#0123456789\"", None)]
    #[case::cut_off("source = \"git+https://example.com/cms#0123\"", None)]
    fn the_lockfile_tells_the_commit(#[case] rest: &str, #[case] expected: Option<&str>) {
        let lockfile = format!("[[package]]\nname = \"yeollin-app\"\nversion = \"0.1.0\"\n{rest}\n");
        assert_eq!(framework_commit(&lockfile), expected);
        assert_eq!(framework_commit(""), None);
    }

    #[test]
    fn crate_names_become_module_idents() {
        assert_eq!(to_ident("media-library"), "media_library");
        assert_eq!(to_ident("auth"), "auth");
    }
}
