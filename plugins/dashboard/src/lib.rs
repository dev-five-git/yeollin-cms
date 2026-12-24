//! First page of the admin, arranged from the widgets of installed plugins.

mod routes;

use std::collections::HashSet;

use serde::{de, Deserialize, Deserializer, Serialize};
use vespera::Schema;
use yeollin_plugin::{InstalledShortcut, InstalledWidget, WidgetSource, WidgetText};

pub const PLUGIN_NAME: &str = "dashboard";
/// The widget that holds the shortcuts. It comes with the dashboard itself.
const SHORTCUTS_ID: &str = "dashboard.shortcuts";
const MAX_SHORTCUTS: usize = 50;
const MAX_NAME_CHARS: usize = 50;
const MAX_ADDRESS_CHARS: usize = 2_000;

/// One arrangement for the whole site.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Schema)]
#[serde(rename_all = "camelCase")]
pub struct DashboardSettings {
    /// Widgets in the order they appear. Empty until someone saves.
    pub widgets: Vec<PlacedWidget>,
    /// Those of plugins are among them. They keep their place while the plugin does not
    /// offer them, such as those of a board that is in the trash.
    pub shortcuts: Vec<Shortcut>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, Schema)]
#[serde(rename_all = "camelCase")]
pub struct PlacedWidget {
    pub id: String,
    pub shown: bool,
}

/// Link to a page of the admin or to an outside tool.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, Schema)]
#[serde(rename_all = "camelCase")]
pub struct Shortcut {
    /// Tells it apart from the others. Whoever adds it may leave this out. Only those
    /// that a plugin offers have a dot in it.
    #[serde(default)]
    pub id: String,
    /// Those of plugins show the name and the address that the plugin tells instead.
    pub name: String,
    /// Starts with `/` for a page of the admin, or with `https://`.
    pub address: String,
    pub shown: bool,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct RawDashboardSettings {
    widgets: Vec<PlacedWidget>,
    shortcuts: Vec<Shortcut>,
}

impl<'de> Deserialize<'de> for DashboardSettings {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        let mut raw = RawDashboardSettings::deserialize(deserializer)?;
        let own = raw.shortcuts.iter().filter(|shortcut| !shortcut.is_offered());
        if own.count() > MAX_SHORTCUTS {
            return Err(de::Error::custom(format!(
                "there can be at most {MAX_SHORTCUTS} shortcuts"
            )));
        }
        for shortcut in &mut raw.shortcuts {
            shortcut.name = shortcut.name.trim().to_string();
            shortcut.address = shortcut.address.trim().to_string();
            check(shortcut).map_err(de::Error::custom)?;
        }
        identify(&mut raw.shortcuts).map_err(de::Error::custom)?;
        let mut seen = HashSet::new();
        raw.widgets.retain(|widget| seen.insert(widget.id.clone()));

        Ok(Self {
            widgets: raw.widgets,
            shortcuts: raw.shortcuts,
        })
    }
}

impl Shortcut {
    /// Whether it comes from a plugin instead of an administrator.
    fn is_offered(&self) -> bool {
        self.id.contains('.')
    }
}

/// Number the shortcuts without an id, which those from before an upgrade lack.
///
/// They get the same numbers at every reading, until someone saves them.
fn identify(shortcuts: &mut [Shortcut]) -> Result<(), String> {
    let mut ids = HashSet::new();
    for Shortcut { id, .. } in shortcuts.iter().filter(|shortcut| !shortcut.id.is_empty()) {
        if !ids.insert(id.clone()) {
            return Err(format!("two shortcuts have the id `{id}`"));
        }
    }
    let mut free = (1..=2 * MAX_SHORTCUTS)
        .map(|number| number.to_string())
        .filter(|id| !ids.contains(id));
    for shortcut in shortcuts.iter_mut().filter(|shortcut| shortcut.id.is_empty()) {
        shortcut.id = free.next().unwrap_or_default();
    }
    Ok(())
}

fn check(shortcut: &Shortcut) -> Result<(), String> {
    let length = shortcut.name.chars().count();
    if length == 0 || length > MAX_NAME_CHARS {
        return Err(format!(
            "a shortcut name must have 1 to {MAX_NAME_CHARS} characters"
        ));
    }
    if !is_address(&shortcut.address) {
        return Err(format!(
            "`{}` must start with / or https://",
            shortcut.address
        ));
    }
    Ok(())
}

/// A page of the admin, or an `https` address with a host.
///
/// `//host` and `/\host` look like a page but lead browsers to another site.
fn is_address(address: &str) -> bool {
    if address.len() > MAX_ADDRESS_CHARS
        || address
            .chars()
            .any(|c| c.is_whitespace() || c.is_control() || c == '\\')
    {
        return false;
    }
    match address.strip_prefix("https://") {
        Some(rest) => rest.starts_with(|c: char| c.is_alphanumeric()),
        None => address.starts_with('/') && !address.starts_with("//"),
    }
}

#[derive(Clone, Copy)]
enum Content<'a> {
    Installed(&'a InstalledWidget),
    Shortcuts,
}

impl Content<'_> {
    fn id(&self) -> &str {
        match self {
            Self::Installed(installed) => &installed.id,
            Self::Shortcuts => SHORTCUTS_ID,
        }
    }

    /// `number`, `chart`, or `shortcuts`.
    fn kind(&self) -> &'static str {
        match self {
            Self::Installed(installed) => match installed.widget.source() {
                WidgetSource::Number(_) => "number",
                WidgetSource::Chart(_) => "chart",
            },
            Self::Shortcuts => "shortcuts",
        }
    }

    fn title(&self) -> WidgetText {
        match self {
            Self::Installed(installed) => installed.widget.title().clone(),
            Self::Shortcuts => WidgetText::new("Shortcuts", "바로가기"),
        }
    }

    fn plugin(&self) -> &'static str {
        match self {
            Self::Installed(installed) => installed.plugin,
            Self::Shortcuts => PLUGIN_NAME,
        }
    }

    /// Page behind a number, or the details of a chart.
    fn path(&self) -> Option<String> {
        match self {
            Self::Installed(installed) => Some(match installed.widget.path() {
                Some(path) => path.to_string(),
                None => format!("/{PLUGIN_NAME}/widget?id={}", installed.id),
            }),
            Self::Shortcuts => None,
        }
    }

    fn is_admin_only(&self) -> bool {
        matches!(self, Self::Installed(installed) if installed.widget.is_admin_only())
    }

    fn is_shown_at_first(&self) -> bool {
        matches!(self, Self::Installed(installed) if installed.widget.is_shown_at_first())
    }
}

/// A widget with its place on the dashboard.
struct Arranged<'a> {
    content: Content<'a>,
    shown: bool,
    /// Installed after the arrangement was last saved.
    new: bool,
    /// Has a place in the saved arrangement.
    placed: bool,
}

/// Put the installed widgets in the saved order.
///
/// Widgets that the arrangement does not know yet follow at the end, and widgets
/// of removed plugins drop out.
fn arrange<'a>(
    installed: &[&'a InstalledWidget],
    settings: &DashboardSettings,
) -> Vec<Arranged<'a>> {
    let every: Vec<Content<'a>> = installed
        .iter()
        .copied()
        .map(Content::Installed)
        .chain([Content::Shortcuts])
        .collect();
    let placed = settings.widgets.iter().filter_map(|widget| {
        let content = *every.iter().find(|content| content.id() == widget.id)?;
        Some(Arranged {
            content,
            shown: widget.shown,
            new: false,
            placed: true,
        })
    });
    let unplaced = every
        .iter()
        .filter(|content| {
            settings
                .widgets
                .iter()
                .all(|widget| widget.id != content.id())
        })
        .map(|content| Arranged {
            content: *content,
            shown: content.is_shown_at_first(),
            new: !settings.widgets.is_empty(),
            placed: false,
        });
    placed.chain(unplaced).collect()
}

/// A shortcut with its place in the list.
struct ArrangedLink {
    /// With the name and the address to show.
    shortcut: Shortcut,
    /// Set if a plugin offers it.
    offered: Option<InstalledShortcut>,
    /// Offered since the arrangement was last saved.
    new: bool,
    /// Has a place in the saved arrangement.
    placed: bool,
}

/// Put the shortcuts of the administrator and those of plugins in the saved order.
///
/// Those that the arrangement does not know yet follow at the end, turned off.
fn arrange_shortcuts(
    mut offered: Vec<InstalledShortcut>,
    settings: &DashboardSettings,
) -> Vec<ArrangedLink> {
    let link = |offer: InstalledShortcut, shown: bool, placed: bool| ArrangedLink {
        shortcut: Shortcut {
            id: offer.id.clone(),
            name: offer.name.ko.clone(),
            address: offer.address.clone(),
            shown,
        },
        offered: Some(offer),
        new: !placed && !settings.widgets.is_empty(),
        placed,
    };
    let mut links = vec![];
    for shortcut in &settings.shortcuts {
        if !shortcut.is_offered() {
            links.push(ArrangedLink {
                shortcut: shortcut.clone(),
                offered: None,
                new: false,
                placed: true,
            });
        } else if let Some(at) = offered.iter().position(|offer| offer.id == shortcut.id) {
            links.push(link(offered.remove(at), shortcut.shown, true));
        }
    }
    links.extend(offered.into_iter().map(|offer| link(offer, false, false)));
    links
}

yeollin_plugin::yeollin_plugin! {
    name: "dashboard",
    author: "DevFive",
    title: "Dashboard",
    title_ko: "대시보드",
    description: "Shows numbers, charts, and shortcuts on the first page.",
    description_ko: "첫 화면에 숫자, 그래프, 바로가기를 보여 줍니다.",
    always_in_menu: true,
    settings: DashboardSettings,
    settings_lists: { widgets: "id", shortcuts: "id" },
}

#[cfg(test)]
mod tests {
    use super::*;
    use yeollin_plugin::{Widget, WidgetRegistry};

    fn parse(shortcuts: &[(&str, &str)]) -> Result<DashboardSettings, serde_json::Error> {
        let shortcuts: Vec<_> = shortcuts
            .iter()
            .map(|(name, address)| {
                serde_json::json!({ "name": name, "address": address, "shown": true })
            })
            .collect();
        serde_json::from_value(serde_json::json!({ "widgets": [], "shortcuts": shortcuts }))
    }

    #[test]
    fn a_shortcut_leads_to_the_admin_or_to_a_secure_site() {
        for address in [
            "/",
            "/forms?tab=new",
            "https://analytics.google.com/web/",
            "https://한글.kr",
        ] {
            assert!(parse(&[("GA", address)]).is_ok(), "{address}");
        }
        for address in [
            "",
            "forms",
            "http://example.com",
            "javascript:alert(1)",
            "//evil.example",
            "/\\evil.example",
            "https://",
            "https:///path",
            "/a b",
        ] {
            assert!(parse(&[("GA", address)]).is_err(), "{address}");
        }
    }

    #[test]
    fn a_shortcut_needs_a_short_name() {
        assert_eq!(parse(&[("  GA ", " / ")]).unwrap().shortcuts[0].name, "GA");
        assert!(parse(&[("  ", "/")]).is_err());
        assert!(parse(&[(&"가".repeat(MAX_NAME_CHARS + 1), "/")]).is_err());
        assert!(parse(&[("GA", "/"); MAX_SHORTCUTS + 1]).is_err());
    }

    #[test]
    fn every_shortcut_has_an_id_of_its_own() {
        let ids = |given: &[&str]| -> Result<Vec<String>, serde_json::Error> {
            let shortcuts: Vec<_> = given
                .iter()
                .map(|id| {
                    serde_json::json!({ "id": id, "name": "GA", "address": "/", "shown": true })
                })
                .collect();
            let body = serde_json::json!({ "widgets": [], "shortcuts": shortcuts });
            let settings: DashboardSettings = serde_json::from_value(body)?;
            Ok(settings.shortcuts.into_iter().map(|shortcut| shortcut.id).collect())
        };
        assert_eq!(ids(&["", "", ""]).unwrap(), ["1", "2", "3"]);
        assert_eq!(ids(&["2", "", "x", ""]).unwrap(), ["2", "1", "x", "3"]);
        assert!(ids(&["x", "x"]).is_err());
        let old = parse(&[("GA", "/"), ("Forms", "/forms")]).unwrap();
        assert_eq!(old.shortcuts[1].id, "2", "from before shortcuts had an id");
    }

    fn registry() -> WidgetRegistry {
        let number = |id| {
            Widget::number(id, WidgetText::new(id, id), "/", |_| async {
                anyhow::bail!("unused")
            })
        };
        WidgetRegistry::new([
            ("forms", number("new")),
            ("media", number("usage").hidden()),
            ("content", number("drafts")),
        ])
    }

    fn summary(settings: &DashboardSettings) -> Vec<(String, bool, bool)> {
        let registry = registry();
        arrange(&registry.iter().collect::<Vec<_>>(), settings)
            .iter()
            .map(|widget| (widget.content.id().to_string(), widget.shown, widget.new))
            .collect()
    }

    #[test]
    fn shortcuts_of_plugins_keep_their_place() {
        let offer = |board: &str| InstalledShortcut {
            id: format!("boards.new-post.{board}"),
            kind: WidgetText::new("Board", "게시판"),
            owner: WidgetText::new(board, board),
            name: WidgetText::new(format!("New post in {board}"), format!("{board} 새 글 쓰기")),
            address: format!("/boards?board={board}&edit=new"),
        };
        let mut settings = DashboardSettings::default();
        let summary = |boards: &[&str], settings: &DashboardSettings| -> Vec<(String, bool, bool)> {
            arrange_shortcuts(boards.iter().copied().map(offer).collect(), settings)
                .into_iter()
                .map(|link| (link.shortcut.name, link.shortcut.shown, link.new))
                .collect()
        };
        let row = |name: &str, shown, new| (name.to_string(), shown, new);
        assert_eq!(summary(&["a"], &settings), [row("a 새 글 쓰기", false, false)]);

        let saved = |id: &str, name: &str| Shortcut {
            id: id.to_string(),
            name: name.to_string(),
            address: "/".to_string(),
            shown: true,
        };
        settings.widgets = vec![PlacedWidget { id: SHORTCUTS_ID.to_string(), shown: true }];
        settings.shortcuts = vec![saved("boards.new-post.b", "an old name"), saved("1", "GA")];
        assert_eq!(
            summary(&["a", "b"], &settings),
            [row("b 새 글 쓰기", true, false), row("GA", true, false), row("a 새 글 쓰기", false, true)]
        );
        assert_eq!(
            summary(&["a"], &settings),
            [row("GA", true, false), row("a 새 글 쓰기", false, true)],
            "a board in the trash"
        );
    }

    #[test]
    fn shortcuts_of_plugins_do_not_count() {
        let shortcuts = |own: usize| {
            let link = |id: String| {
                serde_json::json!({ "id": id, "name": "x", "address": "/", "shown": true })
            };
            let offered = (0..60).map(|board| link(format!("boards.new-post.{board}")));
            let own = (0..own).map(|number| link(format!("own{number}")));
            serde_json::json!({ "widgets": [], "shortcuts": own.chain(offered).collect::<Vec<_>>() })
        };
        assert!(serde_json::from_value::<DashboardSettings>(shortcuts(MAX_SHORTCUTS)).is_ok());
        assert!(serde_json::from_value::<DashboardSettings>(shortcuts(MAX_SHORTCUTS + 1)).is_err());
    }

    #[test]
    fn plugins_decide_what_shows_before_anyone_arranges_it() {
        assert_eq!(
            summary(&DashboardSettings::default()),
            [
                ("forms.new".to_string(), true, false),
                ("media.usage".to_string(), false, false),
                ("content.drafts".to_string(), true, false),
                (SHORTCUTS_ID.to_string(), false, false),
            ]
        );
    }

    #[test]
    fn new_widgets_follow_the_saved_order_and_removed_ones_drop_out() {
        let placed = |id: &str, shown| PlacedWidget {
            id: id.to_string(),
            shown,
        };
        let settings = DashboardSettings {
            widgets: vec![
                placed(SHORTCUTS_ID, true),
                placed("content.drafts", false),
                placed("gone.widget", true),
            ],
            shortcuts: vec![],
        };
        assert_eq!(
            summary(&settings),
            [
                (SHORTCUTS_ID.to_string(), true, false),
                ("content.drafts".to_string(), false, false),
                ("forms.new".to_string(), true, true),
                ("media.usage".to_string(), false, true),
            ]
        );
    }
}
