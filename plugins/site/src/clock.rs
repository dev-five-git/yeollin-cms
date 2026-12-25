//! What time it is at the site.

use chrono::{DateTime, NaiveDate, NaiveDateTime, TimeZone, Utc};
use chrono_tz::Tz;
use yeollin_plugin::{
    days::{start_of, today, zone_named},
    sea_orm::ConnectionTrait,
    PluginResult, SettingsStore,
};

use crate::{SiteSettings, PLUGIN_NAME};

/// Now, as the site sees it.
#[derive(Clone, Copy, Debug)]
pub struct Clock {
    pub now: DateTime<Utc>,
    zone: Tz,
}

impl Clock {
    pub async fn read(db: &impl ConnectionTrait) -> PluginResult<Self> {
        let site = SettingsStore::read_persisted::<SiteSettings>(db, PLUGIN_NAME).await?;
        Ok(Self {
            now: Utc::now(),
            zone: zone_named(&site.time_zone),
        })
    }

    pub fn today(&self) -> NaiveDate {
        self.day_of(self.now)
    }

    pub fn day_of(&self, time: DateTime<Utc>) -> NaiveDate {
        today(time, self.zone)
    }

    /// What clocks at the site show then, such as `2026-12-20 09:00`.
    pub fn shown(&self, time: DateTime<Utc>) -> String {
        time.with_timezone(&self.zone).format("%Y-%m-%d %H:%M").to_string()
    }

    /// When a day begins.
    pub fn start_of(&self, day: NaiveDate) -> DateTime<Utc> {
        start_of(day, self.zone)
    }

    /// A moment such as `2026-12-20T09:00:00+09:00`, or without an offset what clocks at
    /// the site show then.
    pub fn moment(&self, text: &str) -> Result<DateTime<Utc>, chrono::ParseError> {
        let Ok(local) = NaiveDateTime::parse_from_str(text, "%Y-%m-%dT%H:%M") else {
            return DateTime::parse_from_rfc3339(text).map(|time| time.to_utc());
        };
        // Clocks skip an hour in spring.
        let later = |quarters: i64| local + chrono::Duration::minutes(15 * quarters);
        let found = (0..=8).find_map(|more| self.zone.from_local_datetime(&later(more)).earliest());
        Ok(found.map_or_else(|| local.and_utc(), |time| time.to_utc()))
    }
}
