//! How a site shows its popups. There is one answer for all of them.

use serde::{de, Deserialize, Deserializer, Serialize};
use vespera::Schema;

const AT_ONCE: [u32; 2] = [1, 3];
const MIN_SECONDS: u32 = 3;
const MAX_SECONDS: u32 = 30;

/// Sites read this together with the popups.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Schema)]
#[serde(rename_all = "camelCase")]
pub struct PopupsSettings {
    /// How many popups wide screens show at once, 1 or 3. Phones always show one
    pub at_once: u32,
    /// Whether the next popups come by themselves
    pub auto_advance: bool,
    /// Seconds until they do, from 3 to 30
    pub seconds: u32,
}

impl Default for PopupsSettings {
    fn default() -> Self {
        Self {
            at_once: 1,
            auto_advance: true,
            seconds: 5,
        }
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct RawPopupsSettings {
    at_once: u32,
    auto_advance: bool,
    seconds: u32,
}

impl<'de> Deserialize<'de> for PopupsSettings {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let RawPopupsSettings {
            at_once,
            auto_advance,
            seconds,
        } = RawPopupsSettings::deserialize(deserializer)?;
        if !AT_ONCE.contains(&at_once) {
            return Err(de::Error::custom("atOnce must be 1 or 3"));
        }
        if !(MIN_SECONDS..=MAX_SECONDS).contains(&seconds) {
            return Err(de::Error::custom(format!(
                "seconds must be between {MIN_SECONDS} and {MAX_SECONDS}"
            )));
        }
        Ok(Self {
            at_once,
            auto_advance,
            seconds,
        })
    }
}

#[cfg(test)]
mod tests {
    use rstest::rstest;
    use serde_json::json;

    use super::*;

    #[rstest]
    #[case::one(1, 5, true)]
    #[case::three(3, 30, true)]
    #[case::none(0, 5, false)]
    #[case::two(2, 5, false)]
    #[case::too_fast(1, 2, false)]
    #[case::too_slow(1, 31, false)]
    fn knows_what_a_site_can_show(
        #[case] at_once: u32,
        #[case] seconds: u32,
        #[case] expected: bool,
    ) {
        let value = json!({ "atOnce": at_once, "autoAdvance": false, "seconds": seconds });
        assert_eq!(serde_json::from_value::<PopupsSettings>(value).is_ok(), expected);
    }
}
