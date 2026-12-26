//! Who hears of new inquiries, and what people agree to when they send one.

use std::collections::BTreeMap;

use sea_orm::ConnectionTrait;
use serde::{Deserialize, Serialize};
use vespera::Schema;
use yeollin_plugin::{
    yeollin_core::{is_email, ContentLanguages, Period},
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

    /// Until someone writes another one. It has the period of that moment, so nobody agrees to
    /// one that is not true.
    pub(crate) fn first(locale: &str, period: Period) -> Self {
        let years = |months: u32| (months >= 12 && months.is_multiple_of(12)).then_some(months / 12);
        let (label, details) = if locale.starts_with("ko") {
            let kept = match period {
                Period::Endless => "삭제할 때까지".to_string(),
                Period::Months(months) => match years(months) {
                    Some(years) => format!("처리를 마친 날부터 {years}년"),
                    None => format!("처리를 마친 날부터 {months}개월"),
                },
            };
            (
                "개인정보 수집·이용에 동의합니다.",
                format!("수집 목적: 문의 확인과 답변\n수집 항목: 이름, 이메일, 문의 내용, 첨부 파일\n보유 기간: {kept}\n동의하지 않을 수 있으며, 동의하지 않으면 문의를 보낼 수 없습니다."),
            )
        } else {
            let (count, unit) = match period {
                Period::Endless => (0, ""),
                Period::Months(months) => match years(months) {
                    Some(years) => (years, "year"),
                    None => (months, "month"),
                },
            };
            let kept = match count {
                0 => "until we delete it".to_string(),
                1 => format!("for 1 {unit} from the day the inquiry is closed"),
                _ => format!("for {count} {unit}s from the day the inquiry is closed"),
            };
            (
                "I agree to the collection and use of my personal information.",
                format!("Purpose: to read and answer your inquiry\nData: name, email, inquiry, and attached files\nKept: {kept}\nYou may refuse, but then you cannot send an inquiry."),
            )
        };
        Self { label: label.to_string(), details }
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
    /// the default one, as nobody agrees to half of it. Until someone has written that, there
    /// is a first text in English as well.
    pub(crate) fn consent_in(
        &self,
        languages: &ContentLanguages,
        asked: Option<&str>,
        period: Period,
    ) -> Consent {
        let asked = asked.filter(|code| languages.shows(code));
        asked
            .into_iter()
            .chain([languages.default.as_str()])
            .find_map(|code| self.consents.get(code).filter(|own| own.is_written()))
            .cloned()
            .unwrap_or_else(|| Consent::first(asked.unwrap_or(&languages.default), period))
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
    // Without any text it has the first one, so others can be written before it. Those who only
    // change the addresses are not asked for the rest, such as after another language has become
    // the default one.
    let default = after.consents.get(&languages.default);
    let is_new = after.consents != before.consents;
    if is_new && default.is_some_and(|own| !own.is_written()) {
        return Err(refuse("CONSENT_MISSING", "The default language needs both texts of the consent"));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use rstest::rstest;
    use yeollin_plugin::yeollin_core::ContentLanguage;

    use super::*;
    use crate::state::BEGIN;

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
    #[case::nobody_wrote_one(&[], None, "개인정보 수집·이용에 동의합니다.")]
    #[case::nobody_wrote_one_in_english(&[], Some("en"), "I agree to the collection and use of my personal information.")]
    #[case::nobody_wrote_one_for_a_hidden_language(&[], Some("ja"), "개인정보 수집·이용에 동의합니다.")]
    #[case::only_the_default_is_written(&[KO], Some("en"), "동의")]
    fn people_agree_to_a_whole_text(
        #[case] written: &[(&str, &str, &str)],
        #[case] asked: Option<&str>,
        #[case] label: &str,
    ) {
        assert_eq!(settings(written).consent_in(&languages("ko"), asked, BEGIN).label, label);
    }

    #[rstest]
    #[case::at_first("ko", BEGIN, "보유 기간: 처리를 마친 날부터 3년\n")]
    #[case::months("ko", Period::Months(6), "보유 기간: 처리를 마친 날부터 6개월\n")]
    #[case::endless("ko", Period::Endless, "보유 기간: 삭제할 때까지\n")]
    #[case::english("en", BEGIN, "Kept: for 3 years from")]
    #[case::one_year("en", Period::Months(12), "Kept: for 1 year from")]
    #[case::one_month("en", Period::Months(1), "Kept: for 1 month from")]
    #[case::english_endless("en", Period::Endless, "Kept: until we delete it\n")]
    #[case::other_language("ja", BEGIN, "Kept: for 3 years from")]
    fn a_new_site_has_a_consent_with_the_true_period(
        #[case] default: &str,
        #[case] period: Period,
        #[case] kept: &str,
    ) {
        let first = InquirySettings::default().consent_in(&languages(default), None, period);
        assert!(first.is_written() && first.details.contains(kept), "{first:?}");
    }

    #[rstest]
    #[case::both(&[KO], &[("ko", " 새 동의 ", "내용")], Ok(1))]
    #[case::empty_language_is_none(&[KO], &[KO, ("en", " ", "")], Ok(1))]
    #[case::half_of_another(&[KO], &[KO, ("en", "Yes", "")], Ok(2))]
    #[case::default_without_details(&[KO], &[("ko", "동의", " ")], Err("CONSENT_MISSING"))]
    #[case::default_is_the_first_one(&[], &[("en", "Yes", "All")], Ok(1))]
    #[case::default_is_the_first_one_again(&[KO], &[("ko", "", " ")], Ok(0))]
    #[case::nothing_to_do_with_it(&[("ko", "동의", "")], &[("ko", "동의", "")], Ok(1))]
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
