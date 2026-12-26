//! Administrator audit history backed directly by the core event outbox.

mod actions;
mod routes;

use std::time::Duration;

use serde::{de, Deserialize, Deserializer, Serialize};
use vespera::Schema;
use yeollin_plugin::{
    yeollin_core::{carry_activity, purge_audited_events_before, Previous},
    AuditKind, CarryOver, DatabaseConnection, EventEnvelope, JobContext, PluginJob, SettingsStore, SubscriberRegistration,
};

const PLUGIN_NAME: &str = "audit-log";
/// The least that is allowed is also the default.
const LEAST_ACCESS_YEARS: u32 = 1;
const LEAST_CHANGE_YEARS: u32 = 3;
const MOST_YEARS: u32 = 10;

/// How long records are kept. Older ones are deleted for good.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Schema)]
#[serde(rename_all = "camelCase")]
pub struct AuditLogSettings {
    /// Years for sign-ins and for what is done with personal data, from 1 to 10
    pub access_years: u32,
    /// Years for changes of content, settings, and accounts, from 3 to 10
    pub change_years: u32,
}

impl AuditLogSettings {
    pub(crate) fn checked(access_years: u32, change_years: u32) -> Result<Self, String> {
        for (name, years, least) in [
            ("accessYears", access_years, LEAST_ACCESS_YEARS),
            ("changeYears", change_years, LEAST_CHANGE_YEARS),
        ] {
            if !(least..=MOST_YEARS).contains(&years) {
                return Err(format!("{name} must be between {least} and {MOST_YEARS}"));
            }
        }
        Ok(Self {
            access_years,
            change_years,
        })
    }

    /// The moments before which records of each kind have expired.
    pub(crate) fn cutoffs(&self) -> [(AuditKind, chrono::DateTime<chrono::FixedOffset>); 3] {
        let ago = |years: u32| {
            chrono::Utc::now()
                .checked_sub_months(chrono::Months::new(12 * years))
                .unwrap_or_default()
                .into()
        };
        [
            (AuditKind::Access, ago(self.access_years)),
            (AuditKind::Personal, ago(self.access_years)),
            (AuditKind::Change, ago(self.change_years)),
        ]
    }
}

impl Default for AuditLogSettings {
    fn default() -> Self {
        Self {
            access_years: LEAST_ACCESS_YEARS,
            change_years: LEAST_CHANGE_YEARS,
        }
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct RawAuditLogSettings {
    access_years: Option<u32>,
    change_years: Option<u32>,
    /// From before records were kept for years. One number was for all of them.
    retention_days: Option<u32>,
}

impl<'de> Deserialize<'de> for AuditLogSettings {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        let raw = RawAuditLogSettings::deserialize(deserializer)?;
        let years = |name: &'static str, given: Option<u32>, least: u32| {
            // Rounded up, so an upgrade never deletes what a site wanted to keep.
            let before = raw
                .retention_days
                .map(|days| days.div_ceil(365).clamp(least, MOST_YEARS));
            given.or(before).ok_or_else(|| de::Error::missing_field(name))
        };
        Self::checked(
            years("accessYears", raw.access_years, LEAST_ACCESS_YEARS)?,
            years("changeYears", raw.change_years, LEAST_CHANGE_YEARS)?,
        )
        .map_err(de::Error::custom)
    }
}

async fn enforce_retention(
    db: &DatabaseConnection,
    settings: &AuditLogSettings,
) -> anyhow::Result<()> {
    let mut deleted = 0;
    for (kind, cutoff) in settings.cutoffs() {
        deleted += purge_audited_events_before(db, kind, cutoff).await?;
    }
    if deleted > 0 {
        tracing::info!(deleted, "Pruned expired audit events");
    }
    Ok(())
}

/// Only touches the core tables. Plugins start one after another, and those of
/// `auth` may not have been migrated yet.
async fn initialize(db: DatabaseConnection) -> anyhow::Result<()> {
    let settings = SettingsStore::read_persisted::<AuditLogSettings>(&db, PLUGIN_NAME).await?;
    enforce_retention(&db, &settings).await
}

async fn enforce_after_event(_event: EventEnvelope, db: DatabaseConnection) -> anyhow::Result<()> {
    let settings = SettingsStore::read_persisted::<AuditLogSettings>(&db, PLUGIN_NAME).await?;
    enforce_retention(&db, &settings).await
}

/// Nobody waits for a username that has been taken for years.
const AN_HOUR: Duration = Duration::from_secs(60 * 60);

async fn forget_accounts(context: JobContext) -> anyhow::Result<()> {
    let JobContext { db, events, accounts, .. } = context;
    let settings = SettingsStore::read_persisted::<AuditLogSettings>(&db, PLUGIN_NAME).await?;
    enforce_retention(&db, &settings).await?;
    // As long as any kind of record may still mention them.
    let cutoffs = settings.cutoffs().map(|(_, cutoff)| cutoff);
    if let Some(earliest) = cutoffs.into_iter().min() {
        let forgotten = auth::forget_deleted_accounts(&events, &accounts, earliest).await?;
        if forgotten > 0 {
            tracing::info!(forgotten, "Forgot accounts that were deleted long ago");
        }
    }
    Ok(())
}

/// A restore must not take back who did what since the backup.
async fn carry_over(context: JobContext, previous: Previous) -> anyhow::Result<()> {
    Ok(carry_activity(&context.db, &previous).await?)
}

yeollin_plugin::yeollin_plugin! {
    name: "audit-log",
    author: "DevFive",
    title: "Activity log",
    title_ko: "활동 기록",
    description: "Records who did what and when, and finds it again.",
    description_ko: "누가 언제 무엇을 했는지 남기고 찾아봅니다.",
    always_in_menu: true,
    shows_activity: true,
    on_init: initialize,
    settings: AuditLogSettings,
    carries_over: CarryOver::new(10, "the activity log", "활동 기록", carry_over),
    jobs: [PluginJob::new("forget accounts", AN_HOUR, forget_accounts)],
    subscribers: [SubscriberRegistration::deferred(
        "retention",
        [],
        enforce_after_event,
    )],
}

#[cfg(test)]
mod tests {
    use rstest::rstest;
    use serde_json::{json, Value};

    use super::*;

    #[rstest]
    #[case::least(json!({ "accessYears": 1, "changeYears": 3 }), Some((1, 3)))]
    #[case::longer(json!({ "accessYears": 3, "changeYears": 5 }), Some((3, 5)))]
    #[case::no_access_years(json!({ "accessYears": 0, "changeYears": 3 }), None)]
    #[case::few_change_years(json!({ "accessYears": 1, "changeYears": 2 }), None)]
    #[case::too_many(json!({ "accessYears": 11, "changeYears": 3 }), None)]
    #[case::incomplete(json!({ "accessYears": 1 }), None)]
    #[case::the_old_default(json!({ "retentionDays": 90 }), Some((1, 3)))]
    #[case::an_old_year_and_a_day(json!({ "retentionDays": 366 }), Some((2, 3)))]
    #[case::the_old_most(json!({ "retentionDays": 3650 }), Some((10, 10)))]
    fn records_are_kept_for_years(#[case] value: Value, #[case] expected: Option<(u32, u32)>) {
        let settings = serde_json::from_value::<AuditLogSettings>(value).ok();
        assert_eq!(
            settings.map(|settings| (settings.access_years, settings.change_years)),
            expected
        );
    }

    #[test]
    fn records_expire_by_their_kind() {
        let [access, personal, change] = AuditLogSettings::default().cutoffs();
        let years = |cutoff: chrono::DateTime<chrono::FixedOffset>| {
            chrono::Utc::now().years_since(cutoff.to_utc()).unwrap()
        };
        assert_eq!(
            [years(access.1), years(personal.1), years(change.1)],
            [1, 1, 3]
        );
    }
}
