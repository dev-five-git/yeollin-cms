//! What the plugins of an application do, need, and bring, for people and for tools.
//!
//! Everything comes from the binary, so the list cannot differ from what is installed.

use std::fmt::Write;
use std::path::PathBuf;
use std::process::Stdio;

use anyhow::{Context, Result};
use clap::{Args, ValueEnum};
use serde::Serialize;
use tokio::process::Command;
use yeollin_core::{ExportEnvelope, MenuGroup, MenuItem, PluginInfo, SetUpStep};

use super::prebuild::{export_metadata, find_binary_path};

/// Version of the JSON that `--json` prints.
const CATALOG_VERSION: u32 = 1;

#[derive(Args)]
pub struct CatalogArgs {
    /// Application directory (default: current directory)
    #[arg(long)]
    pub app: Option<PathBuf>,

    /// Language of the text
    #[arg(long, value_enum, default_value_t = Language::En)]
    pub lang: Language,

    /// Print JSON with both languages instead of Markdown
    #[arg(long)]
    pub json: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, ValueEnum)]
pub enum Language {
    En,
    Ko,
}

impl Language {
    fn pick<'a>(self, en: &'a str, ko: &'a str) -> &'a str {
        match self {
            Self::En => en,
            Self::Ko => ko,
        }
    }
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct Catalog<'a> {
    version: u32,
    plugins: Vec<Entry<'a>>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct Entry<'a> {
    name: &'a str,
    title: Text<'a>,
    description: Text<'a>,
    /// Plugins that have to be there too.
    needs: Vec<&'a str>,
    set_up: Vec<Step<'a>>,
    pages: Vec<Page<'a>>,
    /// What the site calls, without signing in to the admin.
    public_api: &'a [String],
    personal_data: bool,
    settings: Option<Settings<'a>>,
}

#[derive(Debug, Serialize)]
struct Text<'a> {
    en: &'a str,
    ko: &'a str,
}

impl<'a> Text<'a> {
    fn new(en: &'a str, ko: Option<&'a String>) -> Self {
        Self { en, ko: ko.map_or(en, String::as_str) }
    }
}

#[derive(Debug, Serialize)]
struct Step<'a> {
    required: bool,
    text: Text<'a>,
    page: Option<&'a str>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct Page<'a> {
    path: &'a str,
    label: Text<'a>,
    admin_only: bool,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct Settings<'a> {
    api_path: &'a str,
    schema: &'a serde_json::Value,
    default_value: &'a serde_json::Value,
}

pub async fn run(args: CatalogArgs) -> Result<()> {
    let app_dir = match args.app {
        Some(dir) => std::path::absolute(dir)?,
        None => std::env::current_dir()?,
    };
    if !app_dir.join("Cargo.toml").is_file() {
        anyhow::bail!("{} is not a crate directory (no Cargo.toml). Pass --app <dir>.", app_dir.display());
    }
    // Only the catalog goes to stdout, as people send it to a file.
    let built = Command::new("cargo")
        .current_dir(&app_dir)
        .args(["build"])
        .stdout(Stdio::null())
        .stderr(Stdio::inherit())
        .status()
        .await
        .context("running `cargo build`")?;
    if !built.success() {
        anyhow::bail!("the application does not build");
    }
    let envelope = export_metadata(&find_binary_path(&app_dir).await?).await?;
    let catalog = Catalog::of(&envelope);
    let text = if args.json {
        serde_json::to_string_pretty(&catalog)? + "\n"
    } else {
        catalog.markdown(args.lang)
    };
    print!("{text}");
    Ok(())
}

impl<'a> Catalog<'a> {
    fn of(envelope: &'a ExportEnvelope) -> Self {
        let plugins = &envelope.plugins;
        Self {
            version: CATALOG_VERSION,
            plugins: plugins.iter().map(|plugin| Entry::of(plugin, envelope)).collect(),
        }
    }

    fn markdown(&self, lang: Language) -> String {
        let mut text = format!("# {}\n", lang.pick("Plugins", "플러그인 목록"));
        for entry in &self.plugins {
            entry.write(&mut text, lang);
        }
        text
    }
}

impl<'a> Entry<'a> {
    fn of(plugin: &'a PluginInfo, envelope: &'a ExportEnvelope) -> Self {
        let that = |does: fn(&PluginInfo) -> bool| {
            envelope.plugins.iter().find(|other| does(other)).map(|other| other.name.as_str())
        };
        let mut needs: Vec<_> = plugin.needs.iter().map(String::as_str).collect();
        needs.extend(plugin.needs_images.then(|| that(|other| other.serves_images)).flatten());
        needs.extend(plugin.personal_data.then(|| that(|other| other.shows_activity)).flatten());

        let mut pages = vec![];
        for menu in envelope.menus.iter().filter(|menu| menu.plugin == plugin.name) {
            add_pages(&mut pages, &menu.items, false);
        }
        Self {
            name: &plugin.name,
            title: Text::new(plugin.title.as_ref().unwrap_or(&plugin.name), plugin.title_ko.as_ref()),
            description: Text::new(plugin.description.as_deref().unwrap_or_default(), plugin.description_ko.as_ref()),
            needs,
            set_up: plugin.set_up.iter().map(Step::of).collect(),
            pages,
            public_api: &plugin.public_api_routes,
            personal_data: plugin.personal_data,
            settings: plugin.settings.as_ref().map(|settings| Settings {
                api_path: &settings.api_path,
                schema: &settings.schema,
                default_value: &settings.default_value,
            }),
        }
    }

    fn write(&self, text: &mut String, lang: Language) {
        let say = |own: &Text<'a>| lang.pick(own.en, own.ko).to_string();
        let code = |names: &[&str]| names.iter().map(|name| format!("`{name}`")).collect::<Vec<_>>().join(", ");
        let pages = self.pages.iter().map(|page| {
            let only = if page.admin_only { lang.pick(", only for the role `admin`", ", 최고 관리자만") } else { "" };
            format!("{} (`{}`{only})", say(&page.label), page.path)
        });
        let public: Vec<_> = self.public_api.iter().map(String::as_str).collect();
        writeln!(text, "\n## {} (`{}`)\n\n{}", say(&self.title), self.name, say(&self.description)).expect("a string takes everything");
        if !(self.needs.is_empty() && self.pages.is_empty() && self.public_api.is_empty()) || self.personal_data {
            text.push('\n');
        }
        let mut line = |label: &str, what: String| {
            if !what.is_empty() {
                writeln!(text, "- **{label}:** {what}").expect("a string takes everything");
            }
        };
        line(lang.pick("Needs", "함께 필요한 플러그인"), code(&self.needs));
        line(lang.pick("Pages", "화면"), pages.collect::<Vec<_>>().join(", "));
        line(lang.pick("Public API", "공개 API"), code(&public));
        if self.personal_data {
            line(lang.pick("Personal data", "개인정보"), lang.pick("Yes", "다룸").to_string());
        }
        if !self.set_up.is_empty() {
            writeln!(text, "\n{}\n", lang.pick("Before it works:", "쓰기 전에 할 일:")).expect("a string takes everything");
        }
        for (step, number) in self.set_up.iter().zip(1..) {
            let kind = if step.required { lang.pick("required", "필수") } else { lang.pick("optional", "선택") };
            let page = step.page.map(|page| format!(" (`{page}`)")).unwrap_or_default();
            writeln!(text, "{number}. **{kind}** {}{page}", say(&step.text)).expect("a string takes everything");
        }
    }
}

impl<'a> Step<'a> {
    fn of(step: &'a SetUpStep) -> Self {
        Self {
            required: step.required,
            text: Text { en: &step.text, ko: &step.text_ko },
            page: step.page.as_deref(),
        }
    }
}

/// Whoever may not see a page does not see those below it either.
fn add_pages<'a>(pages: &mut Vec<Page<'a>>, items: &'a [MenuItem], hidden: bool) {
    for item in items {
        let admin_only =
            hidden || item.admin_only || item.group.is_some_and(MenuGroup::is_admin_only);
        pages.push(Page { path: &item.path, label: Text::new(&item.label, item.label_ko.as_ref()), admin_only });
        add_pages(pages, &item.children, admin_only);
    }
}

#[cfg(test)]
mod tests {
    use rstest::rstest;
    use serde_json::json;
    use yeollin_core::ExportEnvelope;

    use super::{Catalog, Language};

    fn envelope() -> ExportEnvelope {
        serde_json::from_value(json!({
            "schemaVersion": 3,
            "plugins": [
                {
                    "name": "members", "version": "0.1.0", "title": "Members", "title_ko": "회원",
                    "description": "Lets people join.", "description_ko": "가입하게 합니다.",
                    "needs": ["mail"], "needs_images": true, "personal_data": true,
                    "public_api_routes": ["/api/members/public"],
                    "set_up": [
                        { "required": true, "text": "Choose how.", "text_ko": "방법을 정합니다.", "page": "/members/settings" },
                        { "required": false, "text": "Set a folder.", "text_ko": "폴더를 정합니다." }
                    ]
                },
                { "name": "pictures", "version": "0.1.0", "serves_images": true },
                { "name": "log", "version": "0.1.0", "shows_activity": true }
            ],
            "menus": [{ "plugin": "log", "items": [
                { "id": "log", "label": "Log", "path": "/log", "group": "security" }
            ] }, { "plugin": "members", "items": [{
                "id": "members", "label": "Members", "labelKo": "회원 목록", "path": "/members", "adminOnly": true,
                "children": [{ "id": "settings", "label": "Settings", "path": "/members/settings" }]
            }] }],
            "routes": []
        }))
        .unwrap()
    }

    #[rstest]
    #[case::english(Language::En, &[
        "# Plugins\n\n## Members (`members`)\n\nLets people join.\n\n- **Needs:** `mail`, `pictures`, `log`\n",
        "- **Pages:** Members (`/members`, only for the role `admin`), Settings (`/members/settings`, only for the role `admin`)\n",
        "- **Public API:** `/api/members/public`\n",
        "\nBefore it works:\n\n1. **required** Choose how. (`/members/settings`)\n2. **optional** Set a folder.\n",
        "\n## pictures (`pictures`)\n\n\n\n## log (`log`)\n",
        "- **Pages:** Log (`/log`, only for the role `admin`)\n",
    ])]
    #[case::korean(Language::Ko, &[
        "# 플러그인 목록\n\n## 회원 (`members`)\n\n가입하게 합니다.\n\n- **함께 필요한 플러그인:** `mail`, `pictures`, `log`\n",
        "- **화면:** 회원 목록 (`/members`, 최고 관리자만), Settings (`/members/settings`, 최고 관리자만)\n",
        "- **개인정보:** 다룸\n",
        "\n쓰기 전에 할 일:\n\n1. **필수** 방법을 정합니다. (`/members/settings`)\n2. **선택** 폴더를 정합니다.\n",
    ])]
    fn people_read_what_a_plugin_needs(#[case] lang: Language, #[case] parts: &[&str]) {
        let envelope = envelope();
        let text = Catalog::of(&envelope).markdown(lang);
        for part in parts {
            assert!(text.contains(part), "{part} is not in {text}");
        }
    }

    #[test]
    fn tools_get_both_languages() {
        let envelope = envelope();
        let catalog = serde_json::to_value(Catalog::of(&envelope)).unwrap();
        assert_eq!(catalog["version"], 1);
        let members = &catalog["plugins"][0];
        assert_eq!(members["title"], json!({ "en": "Members", "ko": "회원" }));
        assert_eq!(members["needs"], json!(["mail", "pictures", "log"]));
        assert_eq!(members["setUp"][1], json!({ "required": false, "text": { "en": "Set a folder.", "ko": "폴더를 정합니다." }, "page": null }));
    }
}
