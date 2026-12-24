//! Calendar days in the time zone of the site.

use chrono::{DateTime, Days, NaiveDate, NaiveTime, TimeZone, Utc};
use chrono_tz::Tz;

use crate::DayRange;

/// The time zone that the site is set to. Names are checked when it is saved.
pub fn zone_named(name: &str) -> Tz {
    name.parse().unwrap_or(Tz::UTC)
}

pub fn today(now: DateTime<Utc>, zone: Tz) -> NaiveDate {
    now.with_timezone(&zone).date_naive()
}

/// The `count` days up to and including `last`.
pub fn days_until(last: NaiveDate, zone: Tz, count: u64) -> DayRange {
    DayRange::new(
        (0..count)
            .rev()
            .filter_map(|ago| last.checked_sub_days(Days::new(ago)))
            .map(|date| (date, start_of(date, zone)))
            .collect(),
        start_of(last.succ_opt().unwrap_or(last), zone),
    )
}

/// Midnight, or the first moment after it where clocks skip midnight.
pub fn start_of(date: NaiveDate, zone: Tz) -> DateTime<Utc> {
    let midnight = date.and_time(NaiveTime::MIN);
    (0..24)
        .find_map(|quarter| {
            zone.from_local_datetime(&(midnight + chrono::Duration::minutes(15 * quarter)))
                .earliest()
        })
        .map_or_else(|| midnight.and_utc(), |start| start.to_utc())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(value: &str) -> DateTime<Utc> {
        DateTime::parse_from_rfc3339(value).unwrap().to_utc()
    }

    #[test]
    fn today_is_the_day_of_the_site_and_not_of_the_server() {
        let now = at("2026-12-22T16:00:00Z");
        let last = |zone| {
            let counted = days_until(today(now, zone), zone, 30).count([now.fixed_offset()]);
            assert_eq!(counted.len(), 30);
            counted.last().unwrap().clone()
        };
        assert_eq!(last(chrono_tz::Asia::Seoul).date, "2026-12-23");
        assert_eq!(last(chrono_tz::UTC).date, "2026-12-22");
        assert_eq!(last(chrono_tz::Asia::Seoul).count, 1);
    }

    #[test]
    fn a_day_may_start_after_midnight() {
        // Beirut moved its clocks forward at midnight on this day.
        let zone = chrono_tz::Asia::Beirut;
        let day = NaiveDate::from_ymd_opt(2026, 3, 29).unwrap();
        let range = days_until(day, zone, 1);
        assert_eq!(range.since(), at("2026-03-28T22:00:00Z"));
        assert_eq!(range.until(), at("2026-03-29T21:00:00Z"));
    }
}
