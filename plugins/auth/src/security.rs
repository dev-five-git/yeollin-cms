//! Where administrators may sign in from, how many mistakes they may make, and
//! how long they may be away.
//!
//! Read from the database whenever it matters, so a change applies to the next
//! request, whether it comes from the admin or from a server command.

use std::{collections::HashSet, net::IpAddr, ops::RangeInclusive, time::Duration};

use sea_orm::ConnectionTrait;
use serde::{Deserialize, Serialize};
use vespera::Schema;
use yeollin_plugin::{CommandContext, IpRange, PluginError, SettingsError, SettingsStore};

use crate::{audit, throttle};

/// Where the settings are kept.
const PLUGIN_NAME: &str = "auth";
const FAILURES: RangeInclusive<u32> = 3..=10;
const LOCK_MINUTES: [u32; 4] = [5, 10, 30, 60];
const IDLE_MINUTES: [u32; 4] = [10, 20, 30, 60];
const MAX_ADDRESSES: usize = 100;
const MAX_NOTE_CHARS: usize = 100;

/// An address, or a range of them, that administrators may sign in from.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, Schema)]
#[serde(rename_all = "camelCase")]
pub struct AllowedAddress {
    /// Such as `203.0.113.24` or `203.0.113.0/24`.
    pub range: String,
    /// Whose it is.
    pub note: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, Schema)]
#[serde(rename_all = "camelCase")]
pub struct SecuritySettings {
    /// Whether only `allowedAddresses` may use the admin.
    pub limit_addresses: bool,
    pub allowed_addresses: Vec<AllowedAddress>,
    /// Wrong passwords or codes before signing in is locked, from 3 to 10.
    pub max_failures: u32,
    /// 5, 10, 30, or 60.
    pub lock_minutes: u32,
    /// Minutes without use before people are signed out: 10, 20, 30, or 60.
    pub idle_minutes: u32,
    /// Whether everyone needs two-step verification. People without it set it up
    /// the next time they sign in.
    // Settings that were saved before this existed do not have it.
    #[serde(default)]
    pub require_otp: bool,
}

impl Default for SecuritySettings {
    fn default() -> Self {
        Self {
            limit_addresses: false,
            allowed_addresses: vec![],
            max_failures: 5,
            lock_minutes: 5,
            idle_minutes: 30,
            require_otp: false,
        }
    }
}

impl SecuritySettings {
    pub async fn load(db: &impl ConnectionTrait) -> Result<Self, SettingsError> {
        SettingsStore::read_persisted(db, PLUGIN_NAME).await
    }

    pub async fn save(&self, db: &impl ConnectionTrait) -> Result<(), SettingsError> {
        SettingsStore::write_persisted(db, PLUGIN_NAME, self).await
    }

    pub fn allows(&self, address: IpAddr) -> bool {
        !self.limit_addresses
            || self
                .allowed_addresses
                .iter()
                .filter_map(|allowed| allowed.range.parse::<IpRange>().ok())
                .any(|range| range.contains(address))
    }

    /// Refuse to go on for an address that may not use the admin.
    pub fn admit(&self, address: IpAddr) -> Result<(), PluginError> {
        if self.allows(address) {
            return Ok(());
        }
        tracing::warn!(%address, "address is not allowed");
        Err(
            PluginError::forbidden("The admin cannot be used from this address")
                .with_code("ADDRESS_NOT_ALLOWED")
                .with_address(address),
        )
    }

    pub fn attempts(&self) -> throttle::Limit {
        throttle::Limit {
            failures: self.max_failures,
            minutes: self.lock_minutes,
        }
    }

    pub fn idle_timeout(&self) -> Duration {
        Duration::from_secs(u64::from(self.idle_minutes) * 60)
    }

    /// As they are stored, or why they cannot be.
    pub fn checked(mut self) -> Result<Self, PluginError> {
        if !FAILURES.contains(&self.max_failures) {
            return Err(PluginError::bad_request(format!(
                "maxFailures must be from {} to {}",
                FAILURES.start(),
                FAILURES.end()
            )));
        }
        for (name, minutes, choices) in [
            ("lockMinutes", self.lock_minutes, LOCK_MINUTES),
            ("idleMinutes", self.idle_minutes, IDLE_MINUTES),
        ] {
            if !choices.contains(&minutes) {
                return Err(PluginError::bad_request(format!(
                    "{name} must be one of {choices:?}"
                )));
            }
        }
        if self.limit_addresses && self.allowed_addresses.is_empty() {
            return Err(PluginError::bad_request("Allow at least one address")
                .with_code("NO_ALLOWED_ADDRESS"));
        }
        if self.allowed_addresses.len() > MAX_ADDRESSES {
            return Err(PluginError::bad_request(format!(
                "At most {MAX_ADDRESSES} addresses can be allowed"
            )));
        }
        let mut seen = HashSet::new();
        for allowed in &mut self.allowed_addresses {
            allowed.range = allowed.range.trim().to_string();
            allowed.note = allowed.note.trim().to_string();
            let range = allowed
                .range
                .parse::<IpRange>()
                .map_err(|error| PluginError::bad_request(error.to_string()))?;
            if !seen.insert(range) {
                return Err(PluginError::bad_request(format!(
                    "`{}` is in the list twice",
                    allowed.range
                )));
            }
            if allowed.note.chars().count() > MAX_NOTE_CHARS {
                return Err(PluginError::bad_request(format!(
                    "A note has at most {MAX_NOTE_CHARS} characters"
                )));
            }
        }
        Ok(self)
    }
}

/// Server command for when nobody can sign in from an address that is allowed.
///
/// Apart from `recover-admin`, so that a lost password does not open the admin to
/// every address.
pub async fn allow_every_address(context: CommandContext) -> anyhow::Result<()> {
    let mut transaction = context.events.begin().await?;
    let mut settings = SecuritySettings::load(transaction.connection()).await?;
    if !settings.limit_addresses {
        transaction.rollback().await?;
        println!("The admin can already be used from every address.");
        return Ok(());
    }
    settings.limit_addresses = false;
    settings.save(transaction.connection()).await?;
    transaction
        .emit(&audit::AddressLimitTurnedOff {
            allowed_addresses: settings.allowed_addresses.len(),
        })
        .await?;
    transaction.commit().await?;
    println!(
        "The admin can be used from every address again, without a restart.\n\
         The list of {} allowed addresses is kept. Turn the limit on again under access security.",
        settings.allowed_addresses.len()
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use rstest::rstest;

    use super::*;

    fn allowing(ranges: &[&str]) -> SecuritySettings {
        SecuritySettings {
            limit_addresses: true,
            allowed_addresses: ranges
                .iter()
                .map(|range| AllowedAddress {
                    range: range.to_string(),
                    note: String::new(),
                })
                .collect(),
            ..Default::default()
        }
    }

    #[rstest]
    #[case::in_the_list(allowing(&["198.51.100.17", "203.0.113.0/24"]), true)]
    #[case::not_in_it(allowing(&["198.51.100.17"]), false)]
    #[case::nothing_listed(allowing(&[]), false)]
    #[case::turned_off(SecuritySettings { limit_addresses: false, ..allowing(&["198.51.100.17"]) }, true)]
    #[case::from_the_start(SecuritySettings::default(), true)]
    fn only_listed_addresses_are_allowed(
        #[case] settings: SecuritySettings,
        #[case] allowed: bool,
    ) {
        assert_eq!(settings.allows("203.0.113.24".parse().unwrap()), allowed);
    }

    fn with(max_failures: u32, lock_minutes: u32, idle_minutes: u32) -> SecuritySettings {
        SecuritySettings {
            max_failures,
            lock_minutes,
            idle_minutes,
            ..Default::default()
        }
    }

    #[rstest]
    #[case::from_the_start(SecuritySettings::default(), true)]
    #[case::least(with(3, 5, 10), true)]
    #[case::most(with(10, 60, 60), true)]
    #[case::few_failures(with(2, 5, 30), false)]
    #[case::many_failures(with(11, 5, 30), false)]
    #[case::other_lock(with(5, 7, 30), false)]
    #[case::two_idle_hours(with(5, 5, 120), false)]
    #[case::spaces(allowing(&[" 203.0.113.0/24 "]), true)]
    #[case::no_address(allowing(&[]), false)]
    #[case::not_an_address(allowing(&["203.0.113.300"]), false)]
    #[case::twice(allowing(&["203.0.113.7", "203.0.113.7/32"]), false)]
    fn what_can_be_saved(#[case] settings: SecuritySettings, #[case] valid: bool) {
        assert_eq!(settings.checked().is_ok(), valid);
    }

    #[test]
    fn settings_from_before_an_upgrade_can_be_read() {
        let mut stored = serde_json::to_value(with(7, 10, 20)).unwrap();
        stored.as_object_mut().unwrap().remove("requireOtp").unwrap();
        assert_eq!(
            serde_json::from_value::<SecuritySettings>(stored).unwrap(),
            with(7, 10, 20)
        );
    }

    #[test]
    fn an_address_is_stored_without_spaces() {
        let settings = allowing(&[" 203.0.113.0/24 "]).checked().unwrap();
        assert_eq!(settings.allowed_addresses[0].range, "203.0.113.0/24");
    }
}
