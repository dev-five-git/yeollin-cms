//! What everyone is asked before they download personal data as a file.

use serde::{Deserialize, Serialize};
use vespera::Schema;

use crate::PluginError;

const MAX_DETAIL_CHARS: usize = 200;

/// Why personal data leaves the CMS.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize, Schema)]
#[serde(rename_all = "camelCase")]
pub enum ExportReason {
    /// Answering and informing people
    Work,
    /// Reports and statistics within the organization
    Report,
    /// Someone asked for their own data
    PersonRequest,
    /// Handed in for an audit or inspection
    Audit,
    /// Needs `reasonDetail`
    Other,
}

impl ExportReason {
    /// The words that go with the reason, or `None` if there are none.
    pub fn detail(self, text: Option<&str>) -> Result<Option<String>, PluginError> {
        let text = text.unwrap_or_default().trim();
        if text.chars().count() > MAX_DETAIL_CHARS {
            return Err(PluginError::bad_request(format!(
                "The reason has at most {MAX_DETAIL_CHARS} characters"
            )));
        }
        if text.is_empty() && self == Self::Other {
            return Err(PluginError::bad_request("Write down the reason"));
        }
        Ok((!text.is_empty()).then(|| text.to_string()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn another_reason_needs_words() {
        let detail = |reason: ExportReason, text| reason.detail(text).ok();
        assert_eq!(detail(ExportReason::Other, Some("  ")), None);
        assert_eq!(detail(ExportReason::Work, None), Some(None));
        let given = Some(Some("11월 축제".to_string()));
        assert_eq!(detail(ExportReason::Other, Some(" 11월 축제 ")), given);
        let long = "가".repeat(MAX_DETAIL_CHARS + 1);
        assert_eq!(detail(ExportReason::Work, Some(&long)), None);
    }
}
