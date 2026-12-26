//! dashboard plugin routes, mounted under the plugin API namespace.

use axum::{
    extract::{Path, Query},
    Extension, Json,
};
use serde::{Deserialize, Serialize};
use site::SiteSettings;
use vespera::Schema;
use yeollin_plugin::{
    days::{days_until, today, zone_named},
    yeollin_core::{SiteBackups, Trash},
    Authorize, ChartData, CurrentUser, DatabaseConnection, InstalledWidget, NumberData,
    PluginError, SettingsStore, ShortcutRegistry, WidgetContext, WidgetPart, WidgetRegistry,
    WidgetSource, WidgetText,
};

use crate::{
    arrange, arrange_shortcuts, ArrangedLink, Content, DashboardSettings, PLUGIN_NAME,
};

/// What the dashboard shows and what the detail page starts with.
const DEFAULT_DAYS: u64 = 30;
/// Three years, one of them a leap year.
const MAX_DAYS: u64 = 1_096;

#[derive(Serialize, Schema)]
#[serde(rename_all = "camelCase")]
pub struct DashboardResponse {
    pub widgets: Vec<WidgetSummary>,
    pub shortcuts: Vec<ShownShortcut>,
}

#[derive(Serialize, Schema)]
#[serde(rename_all = "camelCase")]
pub struct ShownShortcut {
    pub id: String,
    /// What an administrator has written is the same in every language.
    pub name: WidgetText,
    /// A page of the admin, or an outside `https` address.
    pub address: String,
}

impl From<ArrangedLink> for ShownShortcut {
    fn from(link: ArrangedLink) -> Self {
        let name = link.shortcut.name;
        Self {
            id: link.shortcut.id,
            name: match link.offered {
                Some(offer) => offer.name,
                None => WidgetText::new(name.clone(), name),
            },
            address: link.shortcut.address,
        }
    }
}

#[derive(Serialize, Schema)]
#[serde(rename_all = "camelCase")]
pub struct WidgetSummary {
    pub id: String,
    /// `number`, `chart`, or `shortcuts`.
    pub kind: String,
    pub title: WidgetText,
    /// Page the widget leads to.
    pub path: Option<String>,
}

impl From<Content<'_>> for WidgetSummary {
    fn from(content: Content<'_>) -> Self {
        Self {
            id: content.id().to_string(),
            kind: content.kind().to_string(),
            title: content.title(),
            path: content.path(),
        }
    }
}

#[derive(Serialize, Schema)]
#[serde(rename_all = "camelCase")]
pub struct ArrangementResponse {
    pub widgets: Vec<ArrangedWidget>,
    pub shortcuts: Vec<ArrangedShortcut>,
    /// When shortcuts of plugins come and go.
    pub shortcut_help: Vec<WidgetText>,
}

#[derive(Serialize, Schema)]
#[serde(rename_all = "camelCase")]
pub struct ArrangedShortcut {
    pub id: String,
    pub name: String,
    pub address: String,
    pub shown: bool,
    /// Set if a plugin offers it. Administrators only turn those on and off, and put
    /// them in order.
    pub offered: Option<Offered>,
    /// Offered since the arrangement was last saved.
    pub new: bool,
    /// Has a place in the saved arrangement. The others show where they would go.
    pub placed: bool,
}

#[derive(Serialize, Schema)]
#[serde(rename_all = "camelCase")]
pub struct Offered {
    pub name: WidgetText,
    /// What it belongs to, such as "board".
    pub kind: WidgetText,
    /// Name of that board.
    pub owner: WidgetText,
}

impl From<ArrangedLink> for ArrangedShortcut {
    fn from(link: ArrangedLink) -> Self {
        Self {
            id: link.shortcut.id,
            name: link.shortcut.name,
            address: link.shortcut.address,
            shown: link.shortcut.shown,
            offered: link.offered.map(|offer| Offered {
                name: offer.name,
                kind: offer.kind,
                owner: offer.owner,
            }),
            new: link.new,
            placed: link.placed,
        }
    }
}

#[derive(Serialize, Schema)]
#[serde(rename_all = "camelCase")]
pub struct ArrangedWidget {
    pub id: String,
    pub kind: String,
    pub title: WidgetText,
    /// Name of the plugin that offers it.
    pub plugin: String,
    pub shown: bool,
    /// Installed after the arrangement was last saved.
    pub new: bool,
    /// Has a place in the saved arrangement. The others show where they would go.
    pub placed: bool,
}

#[derive(Deserialize, Schema)]
#[serde(rename_all = "camelCase")]
pub struct WidgetDataQuery {
    /// How many days a chart covers, up to today. 30 when left out.
    pub days: Option<u64>,
    /// First day of a chart, such as `2026-12-01`. Needs `to`; replaces `days`.
    pub from: Option<chrono::NaiveDate>,
    /// Last day of a chart, at most today.
    pub to: Option<chrono::NaiveDate>,
    /// Also answers what each part of a chart contributes, such as every board.
    #[serde(default)]
    pub parts: bool,
}

/// What a chart adds up.
#[derive(Serialize, Schema)]
#[serde(rename_all = "camelCase")]
pub struct ChartParts {
    /// What one of them is, such as "board".
    pub title: WidgetText,
    pub items: Vec<ChartPart>,
}

#[derive(Serialize, Schema)]
#[serde(rename_all = "camelCase")]
pub struct ChartPart {
    pub id: String,
    pub name: WidgetText,
    /// One for every day of the chart.
    pub counts: Vec<u64>,
}

impl ChartPart {
    /// The last days of it.
    fn of(part: WidgetPart, days: usize) -> Self {
        let before = part.days.len().saturating_sub(days);
        Self {
            id: part.id,
            name: part.name,
            counts: part.days.iter().skip(before).map(|day| day.count).collect(),
        }
    }
}

/// Has either a number or a chart, depending on the kind of the widget.
#[derive(Serialize, Schema)]
#[serde(rename_all = "camelCase")]
pub struct WidgetDataResponse {
    pub title: WidgetText,
    pub number: Option<NumberData>,
    pub chart: Option<ChartData>,
    /// Total of the equally long period right before the one of the chart.
    pub previous_total: Option<u64>,
    /// If they were asked for, and the chart adds up something.
    pub parts: Option<ChartParts>,
}

/// Last day and number of days that a chart should cover.
fn period(
    query: &WidgetDataQuery,
    today: chrono::NaiveDate,
) -> Result<(chrono::NaiveDate, u64), PluginError> {
    let (last, count) = match (query.from, query.to) {
        (Some(from), Some(to)) => {
            // A reversed period comes out as 0 days.
            let count = u64::try_from((to - from).num_days() + 1).unwrap_or(0);
            (to, count)
        }
        (None, None) => (today, query.days.unwrap_or(DEFAULT_DAYS)),
        _ => return Err(PluginError::bad_request("from and to go together")),
    };
    if last > today {
        return Err(PluginError::bad_request("to must not be after today"));
    }
    if !(1..=MAX_DAYS).contains(&count) {
        return Err(PluginError::bad_request(format!(
            "a chart must cover 1 to {MAX_DAYS} days"
        )));
    }
    Ok((last, count))
}

fn is_admin(user: &CurrentUser) -> bool {
    user.role.as_deref() == Some("admin")
}

/// Those that their plugins offer at the moment.
async fn offered<'a>(
    registry: &'a WidgetRegistry,
    db: &DatabaseConnection,
) -> Vec<&'a InstalledWidget> {
    let mut widgets = vec![];
    for installed in registry.iter() {
        match installed.widget.is_offered(db).await {
            Ok(true) => widgets.push(installed),
            Ok(false) => {}
            Err(error) => {
                tracing::error!(widget = %installed.id, %error, "dashboard widget failed");
                // It says so in its place, and lets people try again.
                widgets.push(installed);
            }
        }
    }
    widgets
}

/// What the dashboard shows to the caller
#[vespera::route(get, path = "/", tags = ["dashboard"])]
pub async fn get_dashboard(
    Extension(db): Extension<DatabaseConnection>,
    Extension(settings): Extension<SettingsStore>,
    Extension(registry): Extension<WidgetRegistry>,
    Extension(links): Extension<ShortcutRegistry>,
    Extension(current): Extension<CurrentUser>,
) -> Result<Json<DashboardResponse>, PluginError> {
    let settings = settings.get::<DashboardSettings>(PLUGIN_NAME).await?;
    let shortcuts: Vec<_> = arrange_shortcuts(links.load(&db).await, &settings)
        .into_iter()
        .filter(|link| link.shortcut.shown)
        .map(ShownShortcut::from)
        .collect();
    let widgets = arrange(&offered(&registry, &db).await, &settings)
        .into_iter()
        .filter(|arranged| arranged.shown)
        .map(|arranged| arranged.content)
        .filter(|content| is_admin(&current) || !content.is_admin_only())
        .filter(|content| !matches!(content, Content::Shortcuts) || !shortcuts.is_empty())
        .map(WidgetSummary::from)
        .collect();

    Ok(Json(DashboardResponse { widgets, shortcuts }))
}

/// Load the data of one widget
#[vespera::route(get, path = "/widgets/{id}", tags = ["dashboard"])]
pub async fn get_widget_data(
    Extension(db): Extension<DatabaseConnection>,
    Extension(registry): Extension<WidgetRegistry>,
    Extension(trash): Extension<Trash>,
    site_backups: Option<Extension<SiteBackups>>,
    Extension(current): Extension<CurrentUser>,
    Path(id): Path<String>,
    Query(query): Query<WidgetDataQuery>,
) -> Result<Json<WidgetDataResponse>, PluginError> {
    let installed = registry
        .get(&id)
        .ok_or_else(|| PluginError::not_found("No such widget"))?;
    if installed.widget.is_admin_only() {
        current.require_role("admin")?;
    }

    let failed = |error: anyhow::Error| {
        tracing::error!(widget = %id, %error, "dashboard widget failed");
        PluginError::internal()
    };
    let site = SettingsStore::read_persisted::<SiteSettings>(&db, site::PLUGIN_NAME).await?;
    let zone = zone_named(&site.time_zone);
    let today = today(chrono::Utc::now(), zone);
    let title = installed.widget.title().clone();

    let backups = site_backups.map(|Extension(own)| own);
    let context = |days| WidgetContext { db: db.clone(), days, trash, backups: backups.clone() };

    Ok(Json(match installed.widget.source() {
        WidgetSource::Number(load) => WidgetDataResponse {
            title,
            number: Some(load(context(days_until(today, zone, 1))).await.map_err(failed)?),
            chart: None,
            previous_total: None,
            parts: None,
        },
        WidgetSource::Chart(load) => {
            let (last, count) = period(&query, today)?;
            let context = context(days_until(last, zone, count * 2));
            let parts = if query.parts {
                installed.widget.load_parts(context.clone()).await.map_err(failed)?
            } else {
                None
            };
            let mut chart = load(context).await.map_err(failed)?;
            // The first half is only there to compare with.
            let days = chart
                .days
                .split_off(chart.days.len().saturating_sub(count as usize));
            let previous = std::mem::replace(&mut chart.days, days);
            WidgetDataResponse {
                title,
                number: None,
                chart: Some(chart),
                previous_total: Some(previous.iter().map(|day| day.count).sum()),
                parts: parts.map(|(title, parts)| ChartParts {
                    title,
                    items: parts.into_iter().map(|part| ChartPart::of(part, count as usize)).collect(),
                }),
            }
        }
    }))
}

/// Every installed widget with its place. Administrators only.
#[vespera::route(get, path = "/arrangement", tags = ["dashboard"])]
pub async fn get_arrangement(
    Extension(db): Extension<DatabaseConnection>,
    Extension(settings): Extension<SettingsStore>,
    Extension(registry): Extension<WidgetRegistry>,
    Extension(links): Extension<ShortcutRegistry>,
    Extension(current): Extension<CurrentUser>,
) -> Result<Json<ArrangementResponse>, PluginError> {
    current.require_role("admin")?;

    let settings = settings.get::<DashboardSettings>(PLUGIN_NAME).await?;
    let widgets = arrange(&offered(&registry, &db).await, &settings)
        .into_iter()
        .map(|arranged| ArrangedWidget {
            id: arranged.content.id().to_string(),
            kind: arranged.content.kind().to_string(),
            title: arranged.content.title(),
            plugin: arranged.content.plugin().to_string(),
            shown: arranged.shown,
            new: arranged.new,
            placed: arranged.placed,
        })
        .collect();

    let shortcuts = arrange_shortcuts(links.load(&db).await, &settings);
    Ok(Json(ArrangementResponse {
        widgets,
        shortcuts: shortcuts.into_iter().map(ArrangedShortcut::from).collect(),
        shortcut_help: links.help(),
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn date(value: &str) -> chrono::NaiveDate {
        value.parse().unwrap()
    }

    fn asked(days: Option<u64>, from: Option<&str>, to: Option<&str>) -> Option<(String, u64)> {
        let query = WidgetDataQuery {
            days,
            from: from.map(date),
            to: to.map(date),
            parts: false,
        };
        period(&query, date("2026-12-23"))
            .ok()
            .map(|(last, count)| (last.to_string(), count))
    }

    #[test]
    fn a_period_ends_today_unless_someone_picks_it() {
        let ending = |last: &str, count| Some((last.to_string(), count));
        assert_eq!(asked(None, None, None), ending("2026-12-23", 30));
        assert_eq!(asked(Some(7), None, None), ending("2026-12-23", 7));
        assert_eq!(
            asked(None, Some("2026-12-01"), Some("2026-12-10")),
            ending("2026-12-10", 10)
        );
        assert_eq!(
            asked(None, Some("2023-12-24"), Some("2026-12-23")),
            ending("2026-12-23", MAX_DAYS)
        );
    }

    #[test]
    fn a_period_must_make_sense() {
        assert_eq!(asked(Some(0), None, None), None);
        assert_eq!(asked(Some(MAX_DAYS + 1), None, None), None);
        assert_eq!(asked(None, Some("2026-12-10"), None), None);
        assert_eq!(asked(None, Some("2026-12-10"), Some("2026-12-09")), None);
        assert_eq!(asked(None, Some("2026-12-10"), Some("2026-12-24")), None);
        assert_eq!(asked(None, Some("2020-01-01"), Some("2026-12-23")), None);
    }
}
