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
    yeollin_core::Trash,
    Authorize, ChartData, CurrentUser, DatabaseConnection, NumberData, PluginError, SettingsStore,
    WidgetContext, WidgetRegistry, WidgetSource, WidgetText,
};

use crate::{arrange, Content, DashboardSettings, Shortcut, PLUGIN_NAME};

/// What the dashboard shows and what the detail page starts with.
const DEFAULT_DAYS: u64 = 30;
/// Three years, one of them a leap year.
const MAX_DAYS: u64 = 1_096;

#[derive(Serialize, Schema)]
#[serde(rename_all = "camelCase")]
pub struct DashboardResponse {
    pub widgets: Vec<WidgetSummary>,
    pub shortcuts: Vec<Shortcut>,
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
    pub shortcuts: Vec<Shortcut>,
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

/// What the dashboard shows to the caller
#[vespera::route(get, path = "/", tags = ["dashboard"])]
pub async fn get_dashboard(
    Extension(settings): Extension<SettingsStore>,
    Extension(registry): Extension<WidgetRegistry>,
    Extension(current): Extension<CurrentUser>,
) -> Result<Json<DashboardResponse>, PluginError> {
    let settings = settings.get::<DashboardSettings>(PLUGIN_NAME).await?;
    let shortcuts: Vec<_> = settings
        .shortcuts
        .iter()
        .filter(|shortcut| shortcut.shown)
        .cloned()
        .collect();
    let widgets = arrange(&registry, &settings)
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

    let context = |days| WidgetContext { db: db.clone(), days, trash };

    Ok(Json(match installed.widget.source() {
        WidgetSource::Number(load) => WidgetDataResponse {
            title,
            number: Some(load(context(days_until(today, zone, 1))).await.map_err(failed)?),
            chart: None,
            previous_total: None,
        },
        WidgetSource::Chart(load) => {
            let (last, count) = period(&query, today)?;
            let mut chart = load(context(days_until(last, zone, count * 2)))
                .await
                .map_err(failed)?;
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
            }
        }
    }))
}

/// Every installed widget with its place. Administrators only.
#[vespera::route(get, path = "/arrangement", tags = ["dashboard"])]
pub async fn get_arrangement(
    Extension(settings): Extension<SettingsStore>,
    Extension(registry): Extension<WidgetRegistry>,
    Extension(current): Extension<CurrentUser>,
) -> Result<Json<ArrangementResponse>, PluginError> {
    current.require_role("admin")?;

    let settings = settings.get::<DashboardSettings>(PLUGIN_NAME).await?;
    let widgets = arrange(&registry, &settings)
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

    Ok(Json(ArrangementResponse {
        widgets,
        shortcuts: settings.shortcuts,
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
