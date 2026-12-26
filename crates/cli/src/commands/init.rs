//! Init command
//!
//! Creates a new Yeollin plugin with both API and frontend scaffolding.

use anyhow::Result;
use clap::Args;
use std::path::{Path, PathBuf};
use tokio::fs;
use tracing::info;
use yeollin_core::address_taken_by;

use crate::template::AppTemplate;

#[derive(Args)]
pub struct InitArgs {
    /// Plugin name (e.g., "blog", "media-library")
    pub name: String,

    /// Project root directory (default: current directory)
    #[arg(short, long)]
    pub project_dir: Option<PathBuf>,

    /// Plugin description
    #[arg(short, long, default_value = "A Yeollin CMS plugin")]
    pub description: String,

    /// App/package name for Cargo.toml and package.json (default: same as plugin name)
    #[arg(short, long)]
    pub app_name: Option<String>,
}

pub async fn run(args: InitArgs) -> Result<()> {
    let project_dir = args
        .project_dir
        .unwrap_or_else(|| std::env::current_dir().expect("Failed to get current directory"));

    let plugin_name = sanitize_name(&args.name);
    if let Some(owner) = address_taken_by(&format!("/{plugin_name}")) {
        anyhow::bail!(
            "`/{plugin_name}`, where the plugin would have its page, is already used by {owner}; choose another name"
        );
    }
    let app_name = args
        .app_name
        .map(|n| sanitize_name(&n))
        .unwrap_or_else(|| plugin_name.clone());
    let plugin_dir = project_dir.join("plugins").join(&plugin_name);

    if plugin_dir.exists() {
        anyhow::bail!("Plugin directory already exists: {}", plugin_dir.display());
    }

    info!("Creating plugin '{}'...", plugin_name);

    // Flat crate layout: the manifest sits at the plugin root so that
    // `CARGO_MANIFEST_DIR` resolves to the directory holding `app/`.
    let src_dir = plugin_dir.join("src");
    // Handlers in `routes/mod.rs` sit at the root of the namespace, which comes from
    // the name of the plugin: `media-library` serves `/api/media-library`.
    let routes_dir = src_dir.join("routes");
    let app_dir = plugin_dir.join("app");
    let app_plugin_dir = app_dir.join(format!("({})", plugin_name));
    let ui_dir = plugin_dir.join("ui");

    // Create directories in parallel
    tokio::try_join!(
        fs::create_dir_all(&routes_dir),
        fs::create_dir_all(&app_plugin_dir),
        fs::create_dir_all(&ui_dir),
    )?;

    // Pre-compute all content (CPU-bound, synchronous)
    let cargo_toml_content = generate_cargo_toml_content(&app_name, &args.description);
    let lib_rs_content = generate_lib_rs_content(&plugin_name, &args.description);
    let routes_content = generate_routes_content(&plugin_name);
    let package_json_content = generate_package_json_content(&app_name);
    let tsconfig_content = generate_tsconfig_content(&plugin_name, &frontend_dir(&project_dir));
    let page_tsx_content = generate_page_tsx_content(&plugin_name);
    let screen_tsx_content = generate_screen_tsx_content(&plugin_name);
    let screen_file = format!("{}.tsx", to_pascal_case(&plugin_name));
    let route_meta_content = generate_route_meta_content(&plugin_name);

    // Write ALL files IN PARALLEL
    tokio::try_join!(
        fs::write(plugin_dir.join("Cargo.toml"), &cargo_toml_content),
        fs::write(src_dir.join("lib.rs"), &lib_rs_content),
        fs::write(routes_dir.join("mod.rs"), &routes_content),
        fs::write(plugin_dir.join("package.json"), &package_json_content),
        fs::write(plugin_dir.join("tsconfig.json"), &tsconfig_content),
        fs::write(app_plugin_dir.join("page.tsx"), &page_tsx_content),
        fs::write(ui_dir.join(screen_file), &screen_tsx_content),
        fs::write(
            app_plugin_dir.join("route.meta.json"),
            &route_meta_content
        ),
    )?;

    info!(
        "Plugin '{}' created at {}",
        plugin_name,
        plugin_dir.display()
    );
    if app_name != plugin_name {
        info!("  Crate name: {}", app_name);
        info!("  Package name: @yeollin-plugin/{}", app_name);
    }
    info!("");
    info!("Next steps:");
    info!("  1. Register it, from the directory of your app:");
    info!("     yeollin plugin add {}", plugin_name);
    info!("");
    info!("  2. Start development from there:");
    info!("     yeollin dev");

    Ok(())
}

/// Sanitize plugin name for use as crate/directory name
fn sanitize_name(name: &str) -> String {
    name.to_lowercase()
        .replace(' ', "-")
        .chars()
        .filter(|c| c.is_alphanumeric() || *c == '-' || *c == '_')
        .collect()
}

/// The frontend that pages are written against, relative to a project.
///
/// Only this repository has `packages/app`. Any other project has the copy that prebuild
/// puts together in its app.
fn frontend_dir(project_dir: &Path) -> String {
    if project_dir.join("packages/app/package.json").is_file() {
        return "packages/app".to_string();
    }
    let mut apps: Vec<_> = std::fs::read_dir(project_dir.join("apps"))
        .into_iter()
        .flatten()
        .flatten()
        .filter(|entry| {
            std::fs::read_to_string(entry.path().join("Cargo.toml"))
                .is_ok_and(|manifest| manifest.contains("yeollin-app"))
        })
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .collect();
    apps.sort();
    let app = apps.first().map_or("admin", String::as_str);
    format!("apps/{app}/.yeollin/app")
}

/// Convert plugin name to PascalCase
fn to_pascal_case(name: &str) -> String {
    name.split(&['-', '_'][..])
        .map(|part| {
            let mut chars = part.chars();
            match chars.next() {
                None => String::new(),
                Some(first) => first.to_uppercase().collect::<String>() + chars.as_str(),
            }
        })
        .collect()
}

// ============================================================================
// Content Generation (pure functions, no I/O)
// ============================================================================

fn generate_cargo_toml_content(name: &str, description: &str) -> String {
    format!(
        r#"[package]
name = "{name}"
version = "0.1.0"
edition = "2021"
description = "{description}"

[lib]
path = "src/lib.rs"

[dependencies]
yeollin-plugin = {{ workspace = true }}
vespera = {{ workspace = true }}
serde = {{ workspace = true }}
serde_json = {{ workspace = true }}
"#
    )
}

fn generate_lib_rs_content(name: &str, description: &str) -> String {
    format!(
        r#"//! {description}

mod routes;

yeollin_plugin::yeollin_plugin! {{
    name: "{name}",
    description: "{description}",
}}
"#
    )
}

fn generate_routes_content(name: &str) -> String {
    let pascal_name = to_pascal_case(name);
    format!(
        r#"//! Routes below `/api/{name}`.

use serde::Serialize;
use vespera::axum::{{Extension, Json}};
use vespera::Schema;
use yeollin_plugin::{{Authorize, CurrentUser, PluginError}};

/// {pascal_name} item
#[derive(Debug, Serialize, Schema)]
#[serde(rename_all = "camelCase")]
pub struct {pascal_name}Item {{
    pub id: String,
    pub name: String,
}}

/// List all items
///
/// Signing in is not enough to be allowed to do something, so every handler asks.
#[vespera::route(get, tags = ["{name}"])]
pub async fn list(
    Extension(current): Extension<CurrentUser>,
) -> Result<Json<Vec<{pascal_name}Item>>, PluginError> {{
    current.require_staff()?;
    Ok(Json(vec![{pascal_name}Item {{
        id: "1".to_string(),
        name: "Example".to_string(),
    }}]))
}}
"#
    )
}

/// Only for editors and type checks: prebuild merges `dependencies`, and refuses one that
/// asks for another version than the template.
fn generate_package_json_content(name: &str) -> String {
    let dev_dependencies: Vec<_> = [
        "@devup-ui/components",
        "@devup-ui/react",
        "@types/react",
        "react",
        "typescript",
        "vinext",
    ]
    .into_iter()
    .filter_map(|package| {
        let requirement = AppTemplate::requirement(package)?;
        Some(format!("    \"{package}\": \"{requirement}\""))
    })
    .collect();
    let dev_dependencies = dev_dependencies.join(",\n");
    format!(
        r#"{{
  "name": "@yeollin-plugin/{name}",
  "version": "0.1.0",
  "private": true,
  "devDependencies": {{
{dev_dependencies}
  }}
}}
"#
    )
}

fn generate_tsconfig_content(name: &str, frontend: &str) -> String {
    format!(
        r#"{{
  "extends": "../../{frontend}/tsconfig.json",
  "compilerOptions": {{
    "paths": {{
      "@/plugins/{name}/*": ["./ui/*"],
      "@/*": ["../../{frontend}/src/*"]
    }},
    "noEmit": true
  }},
  "include": [
    "../../{frontend}/vite-env.d.ts",
    "app/**/*.ts",
    "app/**/*.tsx",
    "ui/**/*.ts",
    "ui/**/*.tsx"
  ],
  "exclude": ["node_modules"]
}}
"#
    )
}

fn generate_route_meta_content(name: &str) -> String {
    let pascal_name = to_pascal_case(name);
    // `access` is spelled out rather than left to the default so that the first
    // thing a plugin author sees is where access is declared.
    format!(
        r#"{{
  "label": "{pascal_name}",
  "order": 50,
  "access": "authenticated"
}}
"#
    )
}

fn generate_page_tsx_content(name: &str) -> String {
    let pascal_name = to_pascal_case(name);
    format!(
        r#"import {{ {pascal_name} }} from '@/plugins/{name}/{pascal_name}'

export default function {pascal_name}Page() {{
  return <{pascal_name} />
}}
"#
    )
}

/// The page itself only leads here, so that everything it is made of is in `ui/`.
fn generate_screen_tsx_content(name: &str) -> String {
    let pascal_name = to_pascal_case(name);
    format!(
        r#"'use client'

import {{ Text }} from '@devup-ui/react'

import {{ PageBody }} from '@/components/layout/PageBody'

export function {pascal_name}() {{
  return (
    <PageBody title="{pascal_name}">
      <Text color="$caption" typography="body">
        This is the {name} plugin. Start building your feature here.
      </Text>
    </PageBody>
  )
}}
"#
    )
}

#[cfg(test)]
mod tests {
    use super::{run, InitArgs};

    async fn created_in(files: &[(&str, &str)]) -> tempfile::TempDir {
        let root = tempfile::tempdir().unwrap();
        for (path, content) in files {
            let path = root.path().join(path);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, content).unwrap();
        }
        let args = InitArgs {
            name: "media-library".to_string(),
            project_dir: Some(root.path().to_path_buf()),
            description: "Files".to_string(),
            app_name: None,
        };
        run(args).await.unwrap();
        root
    }

    #[tokio::test]
    async fn nothing_is_created_where_the_page_would_not_open() {
        let root = tempfile::tempdir().unwrap();
        let args = InitArgs {
            name: "Health".to_string(),
            project_dir: Some(root.path().to_path_buf()),
            description: "Files".to_string(),
            app_name: None,
        };
        let refused = run(args).await.unwrap_err().to_string();
        assert!(refused.contains("`/health`") && refused.contains("choose another name"), "{refused}");
        assert!(!root.path().join("plugins").exists());
    }

    #[rstest::rstest]
    #[case::in_this_repository(&[("packages/app/package.json", "{}")], "packages/app")]
    #[case::in_another_one(
        &[("apps/front/package.json", "{}"), ("apps/office/Cargo.toml", r#"yeollin-app = "0.1""#)],
        "apps/office/.yeollin/app"
    )]
    #[case::before_there_is_an_application(&[], "apps/admin/.yeollin/app")]
    #[tokio::test]
    async fn types_come_from_the_frontend_of_the_project(
        #[case] files: &[(&str, &str)],
        #[case] frontend: &str,
    ) {
        let root = created_in(files).await;
        let config = std::fs::read_to_string(root.path().join("plugins/media-library/tsconfig.json"));
        let config: serde_json::Value = serde_json::from_str(&config.unwrap()).unwrap();

        assert_eq!(config["extends"], format!("../../{frontend}/tsconfig.json"));
        assert_eq!(config["compilerOptions"]["paths"]["@/*"][0], format!("../../{frontend}/src/*"));
    }

    /// The namespace comes from the name of the plugin, so a directory for it would repeat it.
    #[tokio::test]
    async fn routes_sit_at_the_root_of_the_namespace() {
        let root = created_in(&[]).await;
        let plugin = root.path().join("plugins/media-library");
        let mut routes = std::fs::read_dir(plugin.join("src/routes")).unwrap();

        assert_eq!(routes.next().unwrap().unwrap().file_name(), "mod.rs");
        assert!(routes.next().is_none());
        // Prebuild refuses a dependency that asks for another version than the template.
        let manifest = std::fs::read_to_string(plugin.join("package.json")).unwrap();
        let manifest: serde_json::Value = serde_json::from_str(&manifest).unwrap();
        assert!(manifest["dependencies"].is_null());
        assert!(manifest["devDependencies"]["react"].is_string());
    }
}
