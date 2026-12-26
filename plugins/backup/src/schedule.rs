//! When the server makes a backup by itself, and when old ones go.

use std::collections::BTreeSet;

use chrono::{DateTime, Days, NaiveDate, NaiveTime, Utc};
use site::Clock;
use yeollin_plugin::yeollin_core::{Backup, BackupKind};

use crate::settings::BackupSettings;

/// Personal data goes at three.
const AT: NaiveTime = match NaiveTime::from_hms_opt(4, 0, 0) {
    Some(time) => time,
    None => panic!("that is a time"),
};
/// Backups still have what has been erased since, so none of them stays for long.
const MAX_DAYS: u64 = 30;

/// When the latest automatic backup was due.
pub(crate) fn latest_due(clock: &Clock) -> DateTime<Utc> {
    let today = clock.when(clock.today().and_time(AT));
    if today <= clock.now {
        return today;
    }
    let yesterday = clock.today().pred_opt().unwrap_or(clock.today());
    clock.when(yesterday.and_time(AT))
}

/// The day of the next one.
pub(crate) fn next_day(clock: &Clock) -> NaiveDate {
    if clock.when(clock.today().and_time(AT)) > clock.now {
        clock.today()
    } else {
        after(clock.today(), 1)
    }
}

/// The last day of what was there before a restore, or of what people should know about it.
pub(crate) fn last_day(clock: &Clock, restored_at: DateTime<Utc>) -> NaiveDate {
    after(clock.day_of(restored_at), MAX_DAYS)
}

/// Whoever was made at this moment or before is too old.
pub(crate) fn too_old(now: DateTime<Utc>) -> DateTime<Utc> {
    now.checked_sub_days(Days::new(MAX_DAYS)).unwrap_or(DateTime::<Utc>::MIN_UTC)
}

fn after(day: NaiveDate, days: u64) -> NaiveDate {
    day.checked_add_days(Days::new(days)).unwrap_or(NaiveDate::MAX)
}

/// What becomes of a backup.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Fate {
    too_old_on: NaiveDate,
    /// How many more automatic ones take its place. Nothing if their number does not matter.
    left: Option<u32>,
    /// It stays until there is a newer one that works, however old it is.
    is_last: bool,
}

impl Fate {
    /// The day on which it goes, as far as anyone can tell. Nothing if it has to wait for a
    /// newer one that works. `next` is the day of the next automatic backup.
    pub(crate) fn day(&self, next: NaiveDate) -> Option<NaiveDate> {
        if self.is_last && self.too_old_on < next {
            return None;
        }
        let full = self.left.map(|left| after(next, u64::from(left.max(1)) - 1));
        Some(full.map_or(self.too_old_on, |day| day.min(self.too_old_on)).max(next))
    }

    /// Whether it goes tonight. `has_new` tells whether an automatic backup has just worked.
    pub(crate) fn is_over(&self, today: NaiveDate, has_new: bool) -> bool {
        (has_new && self.left == Some(0)) || (!self.is_last && self.too_old_on <= today)
    }
}

/// One for each of `backups`, which begin with the latest.
pub(crate) fn fates(
    backups: &[Backup],
    damaged: &BTreeSet<String>,
    settings: BackupSettings,
    clock: &Clock,
) -> Vec<Fate> {
    let (mut newer, mut has_whole) = (0, false);
    let mut fates = vec![];
    for backup in backups {
        let is_whole = !damaged.contains(&backup.id);
        // A damaged one is of no use, so it does not count.
        let counts = settings.automatic && is_whole && backup.kind == BackupKind::Automatic;
        fates.push(Fate {
            too_old_on: after(clock.day_of(backup.made_at), MAX_DAYS),
            left: counts.then(|| settings.keep.saturating_sub(newer)),
            is_last: settings.automatic && is_whole && !has_whole,
        });
        newer += u32::from(counts);
        has_whole |= is_whole;
    }
    fates
}

#[cfg(test)]
mod tests {
    use rstest::rstest;
    use yeollin_plugin::yeollin_core::BackupFile;

    use super::*;

    fn clock(now: &str) -> Clock {
        Clock::new(now.parse().unwrap(), "Asia/Seoul".parse().unwrap())
    }

    fn day(text: &str) -> NaiveDate {
        text.parse().unwrap()
    }

    /// Such as `auto 10-26`.
    fn backup(text: &str) -> Backup {
        let (kind, made) = text.split_once(' ').unwrap();
        let (kind, time) = match kind {
            "auto" => (BackupKind::Automatic, "04:00"),
            "manual" => (BackupKind::Manual, "15:40"),
            _ => (BackupKind::BeforeRestore, "11:20"),
        };
        let database =
            BackupFile { path: String::new(), size: 0, sha256: String::new() };
        Backup {
            format: 1,
            id: text.to_string(),
            kind,
            made_at: format!("2026-{made}T{time}:00+09:00").parse().unwrap(),
            server: String::new(),
            versions: Default::default(),
            plugins: vec![],
            probe: String::new(),
            database,
            files: vec![],
        }
    }

    #[rstest]
    #[case::before_it("2026-10-26T03:59:00+09:00", "2026-10-25T04:00:00+09:00", "2026-10-26")]
    #[case::at_that_moment("2026-10-26T04:00:00+09:00", "2026-10-26T04:00:00+09:00", "2026-10-27")]
    #[case::in_the_evening("2026-10-26T23:00:00+09:00", "2026-10-26T04:00:00+09:00", "2026-10-27")]
    fn one_is_due_every_night(#[case] now: &str, #[case] due: &str, #[case] next: &str) {
        let clock = clock(now);
        assert_eq!(latest_due(&clock), due.parse::<DateTime<Utc>>().unwrap());
        assert_eq!(next_day(&clock), day(next));
    }

    const AUTOMATIC: BackupSettings = BackupSettings { automatic: true, keep: 14 };
    const OFF: BackupSettings = BackupSettings { automatic: false, keep: 14 };

    #[rstest]
    #[case::as_drawn(
        AUTOMATIC, "10-26", "",
        &["auto 10-26", "manual 10-25", "auto 10-25", "before 10-24"],
        &["11-09", "11-24", "11-08", "11-23"],
    )]
    #[case::the_days_count_first(
        BackupSettings { automatic: true, keep: 30 }, "10-26", "",
        &["auto 10-26", "auto 10-20"], &["11-25", "11-19"],
    )]
    #[case::fewer_from_now_on(
        BackupSettings { automatic: true, keep: 1 }, "10-26", "",
        &["auto 10-26", "auto 10-25", "auto 10-24"], &["10-27", "10-27", "10-27"],
    )]
    #[case::damaged_ones_do_not_count(
        BackupSettings { automatic: true, keep: 1 }, "10-26", "auto 10-26",
        &["auto 10-26", "auto 10-25"], &["11-25", "10-27"],
    )]
    #[case::the_last_one_waits(
        AUTOMATIC, "11-28", "", &["auto 10-26", "auto 10-25"], &["", "11-29"],
    )]
    #[case::the_last_one_that_works(
        AUTOMATIC, "11-28", "auto 10-26", &["auto 10-26", "manual 10-25"], &["11-29", ""],
    )]
    #[case::nothing_waits_if_nobody_makes_any(
        OFF, "10-28", "", &["auto 10-26", "manual 10-25"], &["11-25", "11-24"],
    )]
    fn everyone_can_see_when_one_goes(
        #[case] settings: BackupSettings,
        #[case] today: &str,
        #[case] damaged: &str,
        #[case] backups: &[&str],
        #[case] expected: &[&str],
    ) {
        let clock = clock(&format!("2026-{today}T12:00:00+09:00"));
        let backups: Vec<_> = backups.iter().map(|text| backup(text)).collect();
        let damaged = BTreeSet::from([damaged.to_string()]);
        let days: Vec<_> = fates(&backups, &damaged, settings, &clock)
            .iter()
            .map(|fate| fate.day(next_day(&clock)))
            .map(|day| day.map(|day| day.format("%m-%d").to_string()).unwrap_or_default())
            .collect();
        assert_eq!(days, expected);
    }

    #[rstest]
    #[case::one_too_many(AUTOMATIC, "11-09", true, &["auto 10-26"])]
    #[case::only_if_the_new_one_works(AUTOMATIC, "11-09", false, &[])]
    #[case::too_old(OFF, "11-25", false, &["auto 10-26"])]
    #[case::not_yet(OFF, "11-24", false, &[])]
    fn what_is_over_goes_at_night(
        #[case] settings: BackupSettings,
        #[case] today: &str,
        #[case] has_new: bool,
        #[case] expected: &[&str],
    ) {
        let mut backups: Vec<_> = (0..14)
            .map(|ago| day("2026-11-09") - Days::new(ago))
            .map(|day| backup(&format!("auto {}", day.format("%m-%d"))))
            .collect();
        backups.push(backup("auto 10-26"));
        let clock = clock(&format!("2026-{today}T04:01:00+09:00"));
        let fates = fates(&backups, &BTreeSet::new(), settings, &clock);
        let over: Vec<_> = backups
            .iter()
            .zip(fates)
            .filter(|(_, fate)| fate.is_over(clock.today(), has_new))
            .map(|(backup, _)| backup.id.as_str())
            .collect();
        assert_eq!(over, expected);
    }
}
