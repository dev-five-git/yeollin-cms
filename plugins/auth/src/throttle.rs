//! In-process throttling of failed sign-in attempts.
//!
//! Bounds online password guessing. Argon2 already makes each attempt costly,
//! but nothing otherwise limits how many an attacker may make.
//!
//! State is per-process and lost on restart, which is adequate for the
//! single-binary deployment model. A multi-instance deployment would need a
//! shared store.

use std::collections::HashMap;
use std::sync::{LazyLock, Mutex};
use std::time::{Duration, Instant};

/// How many failures a key may have, and for how long they count.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Limit {
    /// Failures before the key is refused.
    pub failures: u32,
    /// Minutes since the last failure until the key can try again.
    pub minutes: u32,
}

impl Limit {
    /// For the setup key, before there are settings.
    pub const SETUP: Self = Self {
        failures: 5,
        minutes: 5,
    };

    fn window(self) -> Duration {
        Duration::from_secs(u64::from(self.minutes) * 60)
    }
}

#[derive(Debug, Clone, Copy)]
struct Attempts {
    count: u32,
    /// When they are forgotten. Every failure starts the time again, so a lock
    /// lasts as long as people are told.
    until: Instant,
}

static FAILURES: LazyLock<Mutex<HashMap<String, Attempts>>> =
    LazyLock::new(|| Mutex::new(HashMap::new()));

/// Key a throttle bucket by account *and* source, so one attacker cannot lock
/// every user out and one account cannot be attacked from many addresses freely.
pub fn key(username: &str, source: &str) -> String {
    format!("{}|{}", username.trim().to_lowercase(), source)
}

fn with_state<R>(f: impl FnOnce(&mut HashMap<String, Attempts>) -> R) -> R {
    // A poisoned lock must not disable throttling, so recover the guard.
    let mut guard = FAILURES
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    f(&mut guard)
}

fn remaining_at(state: &HashMap<String, Attempts>, key: &str, limit: Limit, now: Instant) -> u32 {
    let count = state
        .get(key)
        .filter(|attempts| attempts.until > now)
        .map_or(0, |attempts| attempts.count);
    limit.failures.saturating_sub(count)
}

fn record_failure_at(state: &mut HashMap<String, Attempts>, key: &str, limit: Limit, now: Instant) {
    // Opportunistic pruning keeps the map bounded without a background task.
    state.retain(|_, attempts| attempts.until > now);

    let until = now + limit.window();
    let entry = state
        .entry(key.to_string())
        .or_insert(Attempts { count: 0, until });
    entry.count = entry.count.saturating_add(1);
    entry.until = until;
}

fn take_at(
    state: &mut HashMap<String, Attempts>,
    key: &str,
    limit: Limit,
    now: Instant,
) -> Option<u32> {
    if remaining_at(state, key, limit, now) == 0 {
        return None;
    }
    record_failure_at(state, key, limit, now);
    Some(remaining_at(state, key, limit, now))
}

/// Spend one attempt before checking it, and return how many are left.
///
/// Counting only after a check lets parallel requests all pass the limit first,
/// which a six-digit code cannot afford. Returns `None` once the key is locked;
/// [`clear`] gives the attempts back after a success.
pub fn take(key: &str, limit: Limit) -> Option<u32> {
    let now = Instant::now();
    with_state(|state| take_at(state, key, limit, now))
}

/// Whether the key has exhausted its allowance
pub fn is_locked(key: &str, limit: Limit) -> bool {
    remaining(key, limit) == 0
}

/// Failures the key can still afford before it is refused
pub fn remaining(key: &str, limit: Limit) -> u32 {
    let now = Instant::now();
    with_state(|state| remaining_at(state, key, limit, now))
}

/// Count one failed attempt against the key
pub fn record_failure(key: &str, limit: Limit) {
    let now = Instant::now();
    with_state(|state| record_failure_at(state, key, limit, now));
}

/// Forget a key's failures after a successful sign-in
pub fn clear(key: &str) {
    with_state(|state| state.remove(key));
}

#[cfg(test)]
mod tests {
    use rstest::rstest;

    use super::*;

    const LIMIT: Limit = Limit {
        failures: 3,
        minutes: 10,
    };
    const MINUTE: Duration = Duration::from_secs(60);

    /// Fail this many times, a minute apart.
    fn failed(times: u32, start: Instant) -> HashMap<String, Attempts> {
        let mut state = HashMap::new();
        for minute in 0..times {
            record_failure_at(&mut state, "k", LIMIT, start + MINUTE * minute);
        }
        state
    }

    #[rstest]
    #[case::none(0, 0, 3)]
    #[case::below_the_limit(2, 1, 1)]
    #[case::at_the_limit(3, 2, 0)]
    #[case::until_the_last_one_is_over(3, 11, 0)]
    #[case::after_the_whole_time(3, 12, 3)]
    fn attempts_are_left_or_come_back(
        #[case] failures: u32,
        #[case] minutes_later: u32,
        #[case] left: u32,
    ) {
        let start = Instant::now();
        let state = failed(failures, start);
        let now = start + MINUTE * minutes_later;
        assert_eq!(remaining_at(&state, "k", LIMIT, now), left);
        assert_eq!(remaining_at(&state, "bystander", LIMIT, now), 3);
    }

    #[test]
    fn a_stricter_limit_applies_to_failures_from_before() {
        let start = Instant::now();
        let state = failed(3, start);
        let more = Limit {
            failures: 5,
            ..LIMIT
        };
        assert_eq!(remaining_at(&state, "k", more, start + MINUTE * 2), 2);
        let state = failed(5, start);
        assert_eq!(remaining_at(&state, "k", LIMIT, start + MINUTE * 4), 0);
    }

    #[test]
    fn a_short_lock_does_not_end_a_long_one() {
        let start = Instant::now();
        let mut state = failed(3, start);
        let later = start + MINUTE * 8;
        record_failure_at(&mut state, "setup", Limit::SETUP, later);
        assert_eq!(remaining_at(&state, "k", LIMIT, later), 0);
        record_failure_at(&mut state, "setup", Limit::SETUP, start + MINUTE * 12);
        assert!(
            !state.contains_key("k"),
            "it is over and takes no more room"
        );
    }

    #[test]
    fn key_separates_account_from_source() {
        assert_eq!(key("Admin", "10.0.0.1"), key("  admin ", "10.0.0.1"));
        assert_ne!(key("admin", "10.0.0.1"), key("admin", "10.0.0.2"));
    }

    #[test]
    fn taking_attempts_counts_down_and_then_refuses() {
        let mut state = HashMap::new();
        let now = Instant::now();

        let left: Vec<_> = (0..=LIMIT.failures)
            .map(|_| take_at(&mut state, "k", LIMIT, now))
            .collect();

        assert_eq!(left, [Some(2), Some(1), Some(0), None]);
        assert_eq!(
            take_at(&mut state, "k", LIMIT, now + LIMIT.window()),
            Some(2)
        );
    }
}
