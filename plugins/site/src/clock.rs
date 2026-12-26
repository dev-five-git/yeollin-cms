//! What time it is at the site.

use chrono::{DateTime, Duration, NaiveDate, NaiveDateTime, NaiveTime, TimeZone, Utc};
use chrono_tz::Tz;
use yeollin_plugin::{
    days::{start_of, today, zone_named},
    sea_orm::ConnectionTrait,
    PluginResult, SettingsStore,
};

use crate::{SiteSettings, PLUGIN_NAME};

/// When hardly anyone uses the site.
const NIGHT: NaiveTime = NaiveTime::from_hms_opt(3, 0, 0).unwrap();

/// Now, as the site sees it.
#[derive(Clone, Copy, Debug)]
pub struct Clock {
    pub now: DateTime<Utc>,
    zone: Tz,
}

impl Clock {
    pub fn new(now: DateTime<Utc>, zone: Tz) -> Self {
        Self { now, zone }
    }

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
        match NaiveDateTime::parse_from_str(text, "%Y-%m-%dT%H:%M") {
            Ok(local) => Ok(self.when(local)),
            Err(_) => DateTime::parse_from_rfc3339(text).map(|time| time.to_utc()),
        }
    }

    /// When the night of a day has come, at three, for work that nobody should notice.
    pub fn night_of(&self, day: NaiveDate) -> DateTime<Utc> {
        self.when(day.and_time(NIGHT))
    }

    /// The first night after now.
    pub fn next_night(&self) -> DateTime<Utc> {
        let tonight = self.night_of(self.today());
        if tonight > self.now {
            tonight
        } else {
            self.night_of(self.today() + Duration::days(1))
        }
    }

    /// When clocks at the site show this.
    pub fn when(&self, local: NaiveDateTime) -> DateTime<Utc> {
        // Clocks skip an hour in spring.
        let later = |quarters: i64| local.checked_add_signed(Duration::minutes(15 * quarters));
        let found = (0..=8)
            .filter_map(later)
            .find_map(|local| self.zone.from_local_datetime(&local).earliest());
        found.map_or_else(|| local.and_utc(), |time| time.to_utc())
    }
}

#[cfg(test)]
mod tests {
    use rstest::rstest;

    use super::*;

    fn clock(now: &str, zone: Tz) -> Clock {
        Clock { now: now.parse().unwrap(), zone }
    }

    #[rstest]
    #[case::before_three("2026-12-25T17:59:00Z", Tz::Asia__Seoul, "2026-12-26 03:00")]
    #[case::at_three("2026-12-25T18:00:00Z", Tz::Asia__Seoul, "2026-12-27 03:00")]
    #[case::in_the_evening("2026-12-26T13:00:00Z", Tz::Asia__Seoul, "2026-12-27 03:00")]
    #[case::elsewhere("2026-12-26T13:00:00Z", Tz::America__New_York, "2026-12-27 03:00")]
    #[case::when_clocks_skip_three("2027-03-27T12:00:00Z", Tz::Europe__Helsinki, "2027-03-28 04:00")]
    #[case::when_three_comes_twice("2027-10-30T12:00:00Z", Tz::Europe__Helsinki, "2027-10-31 03:00")]
    fn the_next_night_is_at_three(#[case] now: &str, #[case] zone: Tz, #[case] expected: &str) {
        let clock = clock(now, zone);
        let night = clock.next_night();
        assert_eq!(clock.shown(night), expected);
        assert!(night > clock.now);
        assert_eq!(clock.night_of(clock.day_of(night)), night);
    }
}
