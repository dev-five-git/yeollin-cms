//! How long a site shows something, such as a banner.

use chrono::NaiveDate;
use serde::{Deserialize, Serialize};
use vespera::Schema;

use crate::{PluginError, PluginResult};

/// Whole days in the time zone of the site, both of them included.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Period {
    pub starts_on: NaiveDate,
    /// Nothing if it stays.
    pub ends_on: Option<NaiveDate>,
}

/// Where something is in its period.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Schema)]
#[serde(rename_all = "camelCase")]
pub enum Showing {
    /// Its first day is still to come.
    Planned,
    /// Visitors see it.
    Shown,
    /// Its last day is over, or someone has stopped it.
    Ended,
}

/// Why something does not show, whatever its days are.
#[derive(Clone, Debug, Serialize, Schema)]
pub struct Stopped {
    pub at: String,
    /// Username.
    pub by: String,
    /// Whether that was bringing it back from the trash, also if someone had stopped it
    /// before.
    pub restored: bool,
}

impl Period {
    /// The period with what someone sent: days such as `2026-11-09`, or an empty text to
    /// remove one. What is left out stays. Without a first day it starts today.
    pub fn change(
        before: Option<Self>,
        starts_on: Option<&str>,
        ends_on: Option<&str>,
        today: NaiveDate,
    ) -> PluginResult<Self> {
        let starts_on = match starts_on {
            Some(day) => read(day)?,
            None => before.map(|period| period.starts_on),
        };
        let period = Self {
            starts_on: starts_on.unwrap_or(today),
            ends_on: match ends_on {
                Some(day) => read(day)?,
                None => before.and_then(|period| period.ends_on),
            },
        };
        if period.ends_on.is_some_and(|last| last < period.starts_on) {
            return Err(PluginError::bad_request("endsOn must not be before startsOn")
                .with_code("END_TOO_EARLY"));
        }
        Ok(period)
    }

    pub fn is_over(&self, today: NaiveDate) -> bool {
        self.ends_on.is_some_and(|last| last < today)
    }

    /// Whoever stops something keeps its period, so that it can go on.
    pub fn showing(&self, stopped: bool, today: NaiveDate) -> Showing {
        if stopped || self.is_over(today) {
            Showing::Ended
        } else if self.starts_on > today {
            Showing::Planned
        } else {
            Showing::Shown
        }
    }
}

fn read(day: &str) -> PluginResult<Option<NaiveDate>> {
    match day.trim() {
        "" => Ok(None),
        day => day
            .parse()
            .map(Some)
            .map_err(|error| PluginError::bad_request(format!("`{day}` is no day: {error}"))),
    }
}

#[cfg(test)]
mod tests {
    use rstest::rstest;

    use super::*;

    const TODAY: &str = "2026-12-25";

    fn period((starts_on, ends_on): (&str, &str)) -> Period {
        Period {
            starts_on: starts_on.parse().unwrap(),
            ends_on: read(ends_on).unwrap(),
        }
    }

    #[rstest]
    #[case::from_today(None, None, None, Ok(("2026-12-25", "")))]
    #[case::emptied(Some(("2026-12-01", "2026-12-31")), Some(""), Some(" "), Ok(("2026-12-25", "")))]
    #[case::left_out(Some(("2026-12-01", "2026-12-31")), None, None, Ok(("2026-12-01", "2026-12-31")))]
    #[case::one_day(None, Some("2026-12-30"), Some("2026-12-30"), Ok(("2026-12-30", "2026-12-30")))]
    #[case::over_already(None, Some("2026-12-01"), Some("2026-12-02"), Ok(("2026-12-01", "2026-12-02")))]
    #[case::ends_first(None, Some("2026-12-30"), Some("2026-12-29"), Err("END_TOO_EARLY"))]
    #[case::ends_before_today(None, None, Some("2026-12-24"), Err("END_TOO_EARLY"))]
    #[case::moved_behind_its_end(
        Some(("2026-12-01", "2026-12-31")), Some("2027-01-01"), None, Err("END_TOO_EARLY")
    )]
    #[case::no_day(None, Some("soon"), None, Err("BAD_REQUEST"))]
    fn changes_a_period(
        #[case] before: Option<(&str, &str)>,
        #[case] starts_on: Option<&str>,
        #[case] ends_on: Option<&str>,
        #[case] expected: Result<(&str, &str), &str>,
    ) {
        let today = TODAY.parse().unwrap();
        let changed = Period::change(before.map(period), starts_on, ends_on, today);
        match expected {
            Ok(expected) => assert_eq!(changed.unwrap(), period(expected)),
            Err(code) => assert_eq!(changed.unwrap_err().code(), code),
        }
    }

    #[rstest]
    #[case::first_day(("2026-12-25", ""), false, Showing::Shown)]
    #[case::last_day(("2026-12-01", "2026-12-25"), false, Showing::Shown)]
    #[case::day_after(("2026-12-01", "2026-12-24"), false, Showing::Ended)]
    #[case::day_before(("2026-12-26", ""), false, Showing::Planned)]
    #[case::stopped(("2026-12-01", ""), true, Showing::Ended)]
    #[case::stopped_before_it_starts(("2026-12-26", ""), true, Showing::Ended)]
    fn tells_where_it_is(
        #[case] days: (&str, &str),
        #[case] stopped: bool,
        #[case] expected: Showing,
    ) {
        assert_eq!(period(days).showing(stopped, TODAY.parse().unwrap()), expected);
    }
}
