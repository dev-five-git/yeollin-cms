//! What a version of a policy is.
//!
//! Its text is content while people write it, wait for its day, and while it is in force, so
//! that the languages of the site, the search, and the trash treat it like a page. Then it
//! is only kept for the record. A table of this plugin has the number and the days.

use std::{future::Future, pin::Pin};

use chrono::NaiveDate;
use sea_orm::{DatabaseConnection, DatabaseTransaction, EntityTrait};
use serde::{Deserialize, Serialize};
use serde_json::Map;
use vespera::Schema;
use yeollin_plugin::{
    names::unreadable,
    yeollin_core::{
        ContentEdit, ContentSnapshot, Images, LanguageState, LanguageStatus, OwnContentState, RichText,
    },
    ContentError, ContentFields, ContentRecord, ContentRepository, OwnContent, PluginError,
    PluginResult,
};

use crate::{
    models::{kinds, versions},
    PLUGIN_NAME,
};

/// What core calls the entries that are only kept for the record.
const PAST: &str = "policies.copy";

/// What a version says in one language. Its title only tells administrators what it is.
#[derive(Clone, Debug, Default, Serialize, Deserialize, Schema)]
#[serde(default)]
pub struct PolicyFields {
    pub body: RichText,
}

impl ContentFields for PolicyFields {
    fn has_title() -> bool {
        false
    }

    fn missing_text(&self) -> Vec<&'static str> {
        self.body.is_empty().then_some("body").into_iter().collect()
    }
}

pub(crate) type Record = ContentRecord<PolicyFields>;

pub(crate) fn content() -> OwnContent {
    OwnContent::new::<PolicyFields>(PLUGIN_NAME, "Policies", "/policies", state)
        .with_label_ko("약관·방침")
        .admin_only()
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Schema)]
#[serde(rename_all = "camelCase")]
pub enum PolicyStatus {
    /// Someone is writing it, and it has no day yet.
    Draft,
    /// The site can tell from which day on it counts.
    Planned,
    InForce,
    /// Another version has taken its place.
    Past,
}

/// Goes by what has happened and not by the clock, so that another time zone does not
/// open a version that was in force already.
pub(crate) fn status_of(own: &versions::Model) -> PolicyStatus {
    match (own.started_at, own.ended_on, own.effective_on) {
        (Some(_), Some(_), _) => PolicyStatus::Past,
        (Some(_), None, _) => PolicyStatus::InForce,
        (None, _, Some(_)) => PolicyStatus::Planned,
        (None, _, None) => PolicyStatus::Draft,
    }
}

/// Whether sites get it.
pub(crate) fn is_public(own: &versions::Model) -> bool {
    status_of(own) != PolicyStatus::Draft
}

pub(crate) fn refuse_started(own: &versions::Model) -> PluginResult<()> {
    if own.started_at.is_some() {
        return Err(in_force("A version cannot change once it has taken effect"));
    }
    Ok(())
}

pub(crate) fn in_force(message: &str) -> PluginError {
    PluginError::conflict(message).with_code("IN_FORCE")
}

/// What lists for administrators call a version.
pub(crate) fn title(kind: &str, number: i32) -> String {
    format!("{kind} v{number}")
}

/// Where the texts are.
pub(crate) struct Texts {
    pub live: ContentRepository<PolicyFields>,
    past: ContentRepository<PolicyFields>,
}

impl Texts {
    pub fn new(db: DatabaseConnection, images: Images) -> Self {
        Self {
            live: ContentRepository::new(db.clone(), PLUGIN_NAME).with_images(images),
            past: ContentRepository::of_copies(db, PAST).with_images(images),
        }
    }

    pub fn of(&self, own: &versions::Model) -> &ContentRepository<PolicyFields> {
        match status_of(own) {
            PolicyStatus::Past => &self.past,
            _ => &self.live,
        }
    }

    /// A version with its text. Tells who deleted it if it is gone.
    pub async fn open(
        &self,
        db: &DatabaseTransaction,
        id: &str,
    ) -> PluginResult<(versions::Model, Record)> {
        let Some(own) = versions::Entity::find_by_id(id).one(db).await? else {
            self.live.get_in(db, id).await?;
            return Err(PluginError::not_found("Version not found"));
        };
        let record = self.of(&own).get_in(db, id).await?;
        Ok((own, record))
    }
}

/// The languages in which sites have a version: those that someone has finished, and that
/// are not older than the default one.
pub(crate) fn finished_in(languages: &[LanguageStatus]) -> Vec<String> {
    let finished = languages.iter().filter(|language| language.state == LanguageState::Complete);
    finished.map(|language| language.locale.clone()).collect()
}

/// The same for a version that has ended. What its text says about that is worth nothing
/// once the site has another default language, which takes the place of the one before in
/// every entry, however old its text was.
pub(crate) fn kept_in(own: &versions::Model) -> PluginResult<Vec<String>> {
    match &own.shown_in {
        Some(stored) => serde_json::from_value(stored.clone()).map_err(unreadable),
        None => Ok(vec![]),
    }
}

/// How far each language is, for administrators.
pub(crate) fn languages_of(
    own: &versions::Model,
    mut languages: Vec<LanguageStatus>,
) -> PluginResult<Vec<LanguageStatus>> {
    if status_of(own) == PolicyStatus::Past {
        let shown = kept_in(own)?;
        // Any text of the default language counts as finished, also one that was an old
        // translation when the version ended.
        if let Some(default) = languages.first_mut() {
            if default.state == LanguageState::Complete && !shown.contains(&default.locale) {
                default.state = LanguageState::Outdated;
            }
        }
    }
    Ok(languages)
}

/// The content for events, with what webhooks tell of it.
pub(crate) fn tell(
    content: ContentSnapshot,
    kind: &kinds::Model,
    own: &versions::Model,
    [seen_before, seen]: [bool; 2],
) -> ContentSnapshot {
    ContentSnapshot {
        own: Some(told(kind, own, [seen_before, seen])),
        ..content
    }
}

fn told(
    kind: &kinds::Model,
    own: &versions::Model,
    [seen_before, seen]: [bool; 2],
) -> OwnContentState {
    let address = [("slug", kind.slug.as_str().into()), ("version", own.number.into())];
    OwnContentState {
        seen_before,
        seen,
        address: address.map(|(name, value)| (name.to_string(), value)).into_iter().collect::<Map<_, _>>(),
    }
}

/// What webhooks need when the languages of the site change what a version says.
fn state<'a>(
    db: &'a DatabaseTransaction,
    id: &'a str,
) -> Pin<Box<dyn Future<Output = Result<Option<OwnContentState>, ContentError>> + Send + 'a>> {
    Box::pin(async move {
        let Some(own) = versions::Entity::find_by_id(id).one(db).await? else {
            return Ok(None);
        };
        let kind = kinds::Entity::find_by_id(&own.kind_id).one(db).await?;
        let seen = is_public(&own);
        Ok(kind.map(|kind| told(&kind, &own, [seen, seen])))
    })
}

/// Last edit of the day.
pub(crate) fn options_edit(own: &versions::Model) -> ContentEdit {
    ContentEdit {
        revision: own.options_edit,
        edited_at: own.options_edited_at.map(|time| time.to_rfc3339()),
        edited_by: own.options_edited_by.clone(),
    }
}

/// A day such as `2026-11-15`. Nothing if it is empty.
pub(crate) fn day(text: &str) -> PluginResult<Option<NaiveDate>> {
    if text.is_empty() {
        return Ok(None);
    }
    let day = text
        .parse()
        .map_err(|_| PluginError::bad_request("`effectiveOn` must be a day such as 2026-11-15"))?;
    Ok(Some(day))
}

#[cfg(test)]
mod tests {
    use rstest::rstest;

    use super::*;
    use crate::kind::Versions;

    fn version(number: i32, days: [Option<&str>; 2], started: bool) -> versions::Model {
        let [effective_on, ended_on] = days.map(|day| day.map(|day| day.parse().unwrap()));
        versions::Model {
            entry_id: number.to_string(),
            kind_id: "terms".to_string(),
            number,
            effective_on,
            started_at: started.then(|| chrono::Utc::now().into()),
            ended_on,
            shown_in: None,
            options_edit: 0,
            options_edited_at: None,
            options_edited_by: None,
        }
    }

    #[rstest]
    #[case::being_written([None, None], false, PolicyStatus::Draft)]
    #[case::waiting([Some("2020-01-01"), None], false, PolicyStatus::Planned)]
    #[case::in_force_in_another_zone([Some("2999-01-01"), None], true, PolicyStatus::InForce)]
    #[case::replaced([Some("2020-01-01"), Some("2021-01-01")], true, PolicyStatus::Past)]
    fn goes_by_what_has_happened(
        #[case] days: [Option<&str>; 2],
        #[case] started: bool,
        #[case] expected: PolicyStatus,
    ) {
        assert_eq!(status_of(&version(1, days, started)), expected);
    }

    #[test]
    fn numbers_leave_no_gap() {
        let past = version(1, [Some("2020-01-01"), Some("2020-12-31")], true);
        let in_force = version(2, [Some("2021-01-01"), None], true);
        let next = version(3, [None, None], false);
        assert_eq!(Versions::default().next_number(), 1);
        let versions: Versions = [next, in_force, past].into_iter().collect();
        assert_eq!(versions.next_number(), 3);
        let started: Vec<_> = versions.started().map(|own| own.number).collect();
        assert_eq!(started, [2, 1]);
    }

    #[rstest]
    #[case("2026-11-15", true)]
    #[case("", true)]
    #[case("15.11.2026", false)]
    fn reads_days(#[case] text: &str, #[case] is_day: bool) {
        assert_eq!(day(text).is_ok(), is_day);
    }
}
