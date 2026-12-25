//! Who hears of new inquiries, and what people agree to when they send one.

use std::collections::BTreeMap;

use sea_orm::ConnectionTrait;
use serde::{Deserialize, Serialize};
use vespera::Schema;
use yeollin_plugin::{
    yeollin_core::{is_email, ContentLanguages},
    PluginError, PluginResult, SettingsChange, SettingsStore,
};

use crate::PLUGIN_NAME;

const MAX_ADDRESSES: usize = 10;
const MAX_ADDRESS_CHARS: usize = 254;
const MAX_LABEL_CHARS: usize = 200;
const MAX_DETAILS_CHARS: usize = 5_000;

/// What visitors have to agree to.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize, Schema)]
#[serde(rename_all = "camelCase", default)]
pub struct Consent {
    /// Next to the box that they tick
    pub label: String,
    /// Why the data is collected, which, for how long, and that people can refuse
    pub details: String,
}

impl Consent {
    fn is_written(&self) -> bool {
        !self.label.is_empty() && !self.details.is_empty()
    }

    /// Until someone writes another one. With the period that inquiries have at first.
    fn first(locale: &str) -> Self {
        let (label, details) = if locale.starts_with("ko") {
            (
                "개인정보 수집·이용에 동의합니다.",
                "수집 목적: 문의 확인과 답변\n수집 항목: 이름, 이메일, 문의 내용, 첨부 파일\n보유 기간: 처리를 마친 날부터 3년\n동의하지 않을 수 있으며, 동의하지 않으면 문의를 보낼 수 없습니다.",
            )
        } else {
            (
                "I agree to the collection and use of my personal information.",
                "Purpose: to read and answer your inquiry\nData: name, email, inquiry, and attached files\nKept for: 3 years from the day the inquiry is closed\nYou may refuse, but then you cannot send an inquiry.",
            )
        };
        Self { label: label.to_string(), details: details.to_string() }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize, Schema)]
#[serde(rename_all = "camelCase", default)]
pub struct InquirySettings {
    /// Addresses that hear of every new inquiry by mail, at most 10
    pub notify: Vec<String>,
    /// What people agree to, by the code of the language
    pub consents: BTreeMap<String, Consent>,
}

impl InquirySettings {
    pub(crate) async fn read(db: &impl ConnectionTrait) -> PluginResult<Self> {
        Ok(SettingsStore::read_persisted(db, PLUGIN_NAME).await?)
    }

    /// What visitors see in this language. A language that lacks a part has the whole text of
    /// the default one, as nobody agrees to half of it.
    pub(crate) fn consent_in(&self, languages: &ContentLanguages, asked: Option<&str>) -> Consent {
        let asked = asked.filter(|code| languages.shows(code));
        asked
            .into_iter()
            .chain([languages.default.as_str()])
            .find_map(|code| self.consents.get(code).filter(|own| own.is_written()))
            .cloned()
            .unwrap_or_else(|| Consent::first(&languages.default))
    }
}

fn refuse(code: &'static str, message: &str) -> PluginError {
    PluginError::bad_request(message).with_code(code)
}

fn addresses(all: &[String]) -> PluginResult<Vec<String>> {
    let mut found: Vec<String> = vec![];
    for address in all.iter().map(|address| address.trim()).filter(|address| !address.is_empty()) {
        if !is_email(address) || address.chars().count() > MAX_ADDRESS_CHARS {
            return Err(refuse("INVALID_ADDRESS", "`notify` must have email addresses only"));
        }
        if !found.iter().any(|known| known.eq_ignore_ascii_case(address)) {
            found.push(address.to_string());
        }
    }
    if found.len() > MAX_ADDRESSES {
        return Err(refuse("TOO_MANY_ADDRESSES", "`notify` has at most 10 addresses"));
    }
    Ok(found)
}

pub(crate) async fn check(change: SettingsChange<'_, InquirySettings>) -> Result<(), PluginError> {
    let SettingsChange { transaction, before, after, .. } = change;
    let languages = ContentLanguages::load(transaction.connection()).await?;
    tidy(before, after, &languages)
}

fn tidy(
    before: &InquirySettings,
    after: &mut InquirySettings,
    languages: &ContentLanguages,
) -> PluginResult<()> {
    after.notify = addresses(&after.notify)?;
    for own in after.consents.values_mut() {
        own.label = own.label.trim().to_string();
        own.details = own.details.trim().to_string();
        if own.label.chars().count() > MAX_LABEL_CHARS
            || own.details.chars().count() > MAX_DETAILS_CHARS
        {
            return Err(refuse("CONSENT_TOO_LONG", "What people agree to is too long"));
        }
    }
    after.consents.retain(|_, own| *own != Consent::default());
    // Those who only change the addresses are not asked for it, such as after another language
    // has become the default one.
    let default = after.consents.get(&languages.default);
    let is_new = after.consents != before.consents;
    if is_new && !default.is_some_and(Consent::is_written) {
        return Err(refuse("CONSENT_MISSING", "The default language needs both texts of the consent"));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use rstest::rstest;
    use yeollin_plugin::yeollin_core::ContentLanguage;

    use super::*;

    fn consent(label: &str, details: &str) -> Consent {
        Consent { label: label.to_string(), details: details.to_string() }
    }

    fn settings(consents: &[(&str, &str, &str)]) -> InquirySettings {
        let own = consents.iter().map(|(code, label, details)| (code.to_string(), consent(label, details)));
        InquirySettings { consents: own.collect(), ..Default::default() }
    }

    fn languages(default: &str) -> ContentLanguages {
        let language = |code: &str, public| ContentLanguage { code: code.to_string(), public };
        ContentLanguages {
            default: default.to_string(),
            others: vec![language("en", true), language("ja", false)],
            ..Default::default()
        }
    }

    const KO: (&str, &str, &str) = ("ko", "동의", "내용");

    #[rstest]
    #[case::own_language(&[KO, ("en", "Yes", "All")], Some("en"), "Yes")]
    #[case::half_written(&[KO, ("en", "Yes", "")], Some("en"), "동의")]
    #[case::not_public_yet(&[KO, ("ja", "はい", "全部")], Some("ja"), "동의")]
    #[case::unknown(&[KO], Some("fr"), "동의")]
    #[case::nobody_asks(&[KO], None, "동의")]
    #[case::nobody_wrote_one(&[], Some("en"), "개인정보 수집·이용에 동의합니다.")]
    fn people_agree_to_a_whole_text(
        #[case] written: &[(&str, &str, &str)],
        #[case] asked: Option<&str>,
        #[case] label: &str,
    ) {
        assert_eq!(settings(written).consent_in(&languages("ko"), asked).label, label);
    }

    #[test]
    fn a_site_in_english_begins_in_english() {
        let first = InquirySettings::default().consent_in(&languages("en"), None);
        assert!(first.label.starts_with("I agree") && first.is_written());
    }

    #[rstest]
    #[case::both(&[KO], &[("ko", " 새 동의 ", "내용")], Ok(1))]
    #[case::empty_language_is_none(&[KO], &[KO, ("en", " ", "")], Ok(1))]
    #[case::half_of_another(&[KO], &[KO, ("en", "Yes", "")], Ok(2))]
    #[case::default_without_details(&[KO], &[("ko", "동의", " ")], Err("CONSENT_MISSING"))]
    #[case::default_is_gone(&[KO], &[("en", "Yes", "All")], Err("CONSENT_MISSING"))]
    #[case::nothing_to_do_with_it(&[("en", "Yes", "All")], &[("en", "Yes", "All")], Ok(1))]
    fn the_default_language_needs_both_texts(
        #[case] before: &[(&str, &str, &str)],
        #[case] after: &[(&str, &str, &str)],
        #[case] expected: Result<usize, &str>,
    ) {
        let mut after = settings(after);
        let result = tidy(&settings(before), &mut after, &languages("ko"));
        match expected {
            Ok(count) => {
                result.unwrap();
                assert_eq!(after.consents.len(), count);
            }
            Err(code) => assert!(format!("{:?}", result.unwrap_err()).contains(code)),
        }
    }

    #[rstest]
    #[case::tidied(&[" a@example.com ", "", "A@example.com", "b@example.com"], Ok(2))]
    #[case::broken(&["culture@"], Err("INVALID_ADDRESS"))]
    #[case::too_many(&["a@e.kr", "b@e.kr", "c@e.kr", "d@e.kr", "e@e.kr", "f@e.kr", "g@e.kr", "h@e.kr", "i@e.kr", "j@e.kr", "k@e.kr"], Err("TOO_MANY_ADDRESSES"))]
    fn addresses_are_checked(#[case] all: &[&str], #[case] expected: Result<usize, &str>) {
        let all: Vec<String> = all.iter().map(ToString::to_string).collect();
        match (addresses(&all), expected) {
            (Ok(found), Ok(count)) => assert_eq!(found.len(), count),
            (Err(error), Err(code)) => assert!(format!("{error:?}").contains(code)),
            (found, _) => panic!("{found:?}"),
        }
    }
}
