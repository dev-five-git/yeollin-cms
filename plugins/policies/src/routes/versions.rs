//! Versions of policies, mounted at `/api/policies/versions`.

use axum::{
    extract::{Path, Query},
    Extension, Json,
};
use chrono::NaiveDate;
use sea_orm::{
    ActiveModelTrait, DatabaseConnection, DatabaseTransaction, IntoActiveModel, ModelTrait,
    TransactionTrait,
};
use serde::{Deserialize, Serialize};
use serde_json::json;
use site::Clock;
use vespera::Schema;
use yeollin_plugin::{
    yeollin_core::{
        copy_translations, random_id, ContentCreated, ContentDeleted, ContentLanguages,
        ContentSeenChanged, ContentTranslation, ContentUpdated, Images, LanguageState,
        TranslationInput,
    },
    Authorize, ContentBase, ContentError, ContentPatch, ContentStatus, CurrentUser, EditConflict,
    EventBus, NewContent, PluginError, PluginResult, SettingChange, Trash,
};

use crate::{
    audit::VersionDated,
    kind::{called, find_kind, Versions},
    models::{kinds, versions},
    policy::{
        day, in_force, is_public, kept_in, options_edit, refuse_started, status_of, tell, title,
        PolicyFields, PolicyStatus, Record, Texts,
    },
    response::{PolicyVersionResponse, PolicyVersionSummary},
    start::{catch_up, start},
    trash::own_part,
};

const PAGE_SIZE: u64 = 20;
const MAX_PAGE_SIZE: u64 = 100;

#[derive(Debug, Deserialize, Schema)]
#[serde(rename_all = "camelCase")]
pub struct ListPolicyVersionsQuery {
    /// ID of the kind.
    pub kind: String,
    /// Only versions before the one with this number.
    pub before: Option<i32>,
    pub page: Option<u64>,
    /// 20 when left out, at most 100.
    pub page_size: Option<u64>,
}

#[derive(Debug, Serialize, Schema)]
#[serde(rename_all = "camelCase")]
pub struct ListPolicyVersionsResponse {
    /// Those that have taken effect, the latest first.
    pub versions: Vec<PolicyVersionSummary>,
    pub total: u64,
    pub page: u64,
    pub page_size: u64,
}

#[derive(Debug, Deserialize, Schema)]
#[serde(rename_all = "camelCase")]
pub struct CreatePolicyVersionRequest {
    pub kind_id: String,
    /// ID of another version of the kind to begin with, in every language. The one in force
    /// when left out.
    pub from: Option<String>,
    /// In the default language. What the version to begin with says when left out.
    pub fields: Option<PolicyFields>,
    /// First day in force, such as `2026-11-15`. Without one, sites do not get it.
    pub effective_on: Option<String>,
}

/// Revisions that were on screen. A part left out is not checked.
#[derive(Clone, Copy, Debug, Default, Deserialize, Schema)]
#[serde(default)]
pub struct PolicyVersionBase {
    pub content: Option<i32>,
    pub options: Option<i32>,
}

/// What is left out stays as it is.
#[derive(Debug, Deserialize, Schema)]
#[serde(rename_all = "camelCase")]
pub struct UpdatePolicyVersionRequest {
    /// In the default language.
    pub fields: Option<PolicyFields>,
    /// First day in force. Empty to take it off the site again. On a day that has come
    /// already it takes effect at once, and nobody can change it anymore.
    pub effective_on: Option<String>,
    /// Saving fails with `EDIT_CONFLICT` if a part that it changes has a newer revision.
    pub base: Option<PolicyVersionBase>,
}

#[derive(Debug, Serialize, Schema)]
#[serde(rename_all = "camelCase")]
pub struct DeletePolicyVersionResponse {
    pub deleted_id: String,
}

#[derive(Clone, Debug, Serialize, Schema)]
#[serde(rename_all = "camelCase")]
pub struct PolicyTranslationResponse {
    pub locale: String,
    pub state: LanguageState,
    pub fields: PolicyFields,
    /// Declared complete by a person. Sites get it as long as the default language is not
    /// newer.
    pub complete: bool,
    /// Whether nobody can change it, because it was on the site while the version was in
    /// force.
    pub locked: bool,
    /// State of the default language now. Send it back when saving.
    pub source_revision: i32,
    /// Set while the default language is newer.
    pub text_changed_at: Option<String>,
    pub updated_at: Option<String>,
    pub updated_by: Option<String>,
    /// Zero until someone writes the translation. Send it back when saving.
    pub revision: i32,
}

impl PolicyTranslationResponse {
    fn new(
        own: &versions::Model,
        translation: ContentTranslation<PolicyFields>,
        site: &ContentLanguages,
    ) -> Self {
        Self {
            locked: is_locked(own, site, &translation.locale, translation.state),
            locale: translation.locale,
            state: translation.state,
            fields: translation.fields,
            complete: translation.complete,
            source_revision: translation.source_revision,
            text_changed_at: translation.text_changed_at,
            updated_at: translation.updated_at,
            updated_by: translation.updated_by,
            revision: translation.revision,
        }
    }
}

#[derive(Debug, Deserialize, Schema)]
#[serde(rename_all = "camelCase")]
pub struct SavePolicyTranslationRequest {
    pub fields: PolicyFields,
    /// Needs a text.
    pub complete: bool,
    /// `sourceRevision` of the translation that was on screen.
    pub source_revision: Option<i32>,
    /// `revision` of the translation that was on screen.
    pub revision: Option<i32>,
}

/// Visitors have read a finished translation of a version in force. One that nobody has
/// finished, that is older than the default language, or whose language is not public yet
/// was never on the site.
fn is_locked(
    own: &versions::Model,
    site: &ContentLanguages,
    locale: &str,
    state: LanguageState,
) -> bool {
    match status_of(own) {
        PolicyStatus::Draft | PolicyStatus::Planned => false,
        PolicyStatus::InForce => state == LanguageState::Complete && site.shows(locale),
        PolicyStatus::Past => true,
    }
}

/// List the versions of a kind that have taken effect.
#[vespera::route(get, tags = ["policies"])]
pub async fn list_policy_versions(
    Extension(db): Extension<DatabaseConnection>,
    Extension(events): Extension<EventBus>,
    Extension(images): Extension<Images>,
    Extension(current): Extension<CurrentUser>,
    Query(query): Query<ListPolicyVersionsQuery>,
) -> Result<Json<ListPolicyVersionsResponse>, PluginError> {
    current.require_role("admin")?;
    catch_up(&db, &events, images).await?;
    let page = query.page.unwrap_or(1).max(1);
    let page_size = query.page_size.unwrap_or(PAGE_SIZE).clamp(1, MAX_PAGE_SIZE);
    let texts = Texts::new(db.clone(), images);
    let transaction = db.begin().await?;
    find_kind(&transaction, &query.kind).await?;
    let all = Versions::load(&transaction, &query.kind).await?;
    let is_before = |own: &&versions::Model| query.before.is_none_or(|number| own.number < number);
    let found: Vec<_> = all.started().filter(is_before).collect();
    let skipped = usize::try_from((page - 1).saturating_mul(page_size)).unwrap_or(usize::MAX);
    let mut versions = vec![];
    for own in found.iter().skip(skipped).take(page_size as usize) {
        versions.push(PolicyVersionSummary::load(&transaction, &texts, own).await?);
    }
    Ok(Json(ListPolicyVersionsResponse {
        versions,
        total: found.len() as u64,
        page,
        page_size,
    }))
}

/// Start another version of a kind, with every language of the one in force or of an
/// earlier one.
#[vespera::route(post, tags = ["policies"])]
pub async fn create_policy_version(
    Extension(db): Extension<DatabaseConnection>,
    Extension(events): Extension<EventBus>,
    Extension(images): Extension<Images>,
    Extension(current): Extension<CurrentUser>,
    Json(request): Json<CreatePolicyVersionRequest>,
) -> Result<Json<PolicyVersionResponse>, PluginError> {
    current.require_role("admin")?;
    catch_up(&db, &events, images).await?;
    let actor = current.sub;
    let first_day = day(request.effective_on.as_deref().unwrap_or_default())?;
    let texts = Texts::new(db, images);
    let mut transaction = events.begin().await?;
    transaction.expect_new("policies/versions", &actor).await?;
    let db = transaction.connection();
    let clock = Clock::read(db).await?;
    let kind = find_kind(db, &request.kind_id).await?;
    let all = Versions::load(db, &kind.id).await?;
    if let Some(next) = &all.next {
        return Err(PluginError::conflict("There is a version already that is not in force yet")
            .with_code("VERSION_EXISTS")
            .with_used_by(next.entry_id.clone()));
    }
    let number = all.next_number();
    let site = ContentLanguages::load(db).await?;
    let name = title(&called(&kind, &site)?, number);
    let from = match &request.from {
        Some(id) => {
            let known = all.started().find(|own| own.entry_id == *id);
            Some(known.ok_or_else(|| PluginError::not_found("Version not found"))?)
        }
        None => all.in_force.as_ref(),
    };
    let last = match from {
        Some(own) => Some((own, texts.of(own).get_in(db, &own.entry_id).await?)),
        None => None,
    };
    let input = NewContent {
        title: name,
        // Nobody sees it. Sites ask for the slug of the kind.
        slug: random_id(),
        fields: last.as_ref().map(|(_, last)| last.fields.clone()).unwrap_or_default(),
    };
    let mut record = texts.live.create_in(db, &actor, input).await?;
    if let Some((own, last)) = &last {
        // Of an earlier one, only what sites had counts as finished.
        let finished = match status_of(own) {
            PolicyStatus::Past => Some(kept_in(own)?),
            _ => None,
        };
        copy_translations(db, &last.id, &record.id, finished.as_deref()).await?;
    }
    record = match request.fields {
        // Translations are older from now on if it says something else.
        Some(fields) => write(db, &texts, &actor, &record.id, fields, None).await?,
        None => texts.live.get_in(db, &record.id).await?,
    };
    let mut own = versions::Model {
        entry_id: record.id.clone(),
        kind_id: kind.id.clone(),
        number,
        effective_on: None,
        started_at: None,
        ended_on: None,
        shown_in: None,
        options_edit: 0,
        options_edited_at: None,
        options_edited_by: None,
    };
    own.clone().into_active_model().reset_all().insert(db).await?;
    let created = tell(texts.live.snapshot(&record)?, &kind, &own, [false, false]);
    let changes = match first_day {
        Some(_) => set_day(db, &texts, &clock, &actor, (&mut own, &mut record), first_day).await?,
        None => vec![],
    };
    transaction.made("policies/versions", &actor, &record.id).await?;
    transaction.emit(&ContentCreated { actor: actor.clone(), content: created }).await?;
    if !changes.is_empty() {
        let content = tell(texts.live.snapshot(&record)?, &kind, &own, [false, true]);
        let (id, name) = (record.id.clone(), record.title.clone());
        transaction.emit(&VersionDated { actor, id, name, changes }).await?;
        transaction.emit(&ContentSeenChanged { content }).await?;
    }
    transaction.commit().await?;
    Ok(Json(PolicyVersionResponse::new(own, record, &site)?))
}

/// Write the text in the default language.
async fn write(
    db: &DatabaseTransaction,
    texts: &Texts,
    actor: &str,
    id: &str,
    fields: PolicyFields,
    base: Option<i32>,
) -> Result<Record, ContentError> {
    let patch = ContentPatch {
        title: None,
        slug: None,
        remember_old_slug: false,
        old_slugs: None,
        fields: Some(fields),
        fields_to_save: Default::default(),
        base: ContentBase {
            content: base,
            slug: None,
            media: None,
        },
    };
    Ok(texts.live.update_in(db, actor, id, patch).await?.record)
}

/// Let a version that is not in force yet take effect on another day, or on none. Tells
/// what has changed, for the activity log.
async fn set_day(
    db: &DatabaseTransaction,
    texts: &Texts,
    clock: &Clock,
    actor: &str,
    (own, record): (&mut versions::Model, &mut Record),
    first_day: Option<NaiveDate>,
) -> PluginResult<Vec<SettingChange>> {
    if own.effective_on == first_day {
        return Ok(vec![]);
    }
    if let Some(first_day) = first_day {
        let last = Versions::load(db, &own.kind_id).await?.in_force;
        if last.and_then(|last| last.effective_on).is_some_and(|last| last >= first_day) {
            return Err(PluginError::bad_request(
                "A version takes effect after the one that is in force",
            )
            .with_code("NOT_AFTER_CURRENT"));
        }
    }
    let status = match first_day {
        Some(_) => ContentStatus::Published,
        None => ContentStatus::Draft,
    };
    (*record, _) = texts.live.transition_in(db, actor, &own.entry_id, status).await?;
    let part = |day: Option<NaiveDate>| json!({ "effectiveOn": day.map(|day| day.to_string()) });
    let changes = SettingChange::all(&part(own.effective_on), &part(first_day));
    own.effective_on = first_day;
    own.options_edit += 1;
    own.options_edited_at = Some(clock.now.into());
    own.options_edited_by = Some(actor.to_string());
    own.clone().into_active_model().reset_all().update(db).await?;
    if first_day.is_some_and(|day| day <= clock.today()) {
        start(db, texts, clock, own).await?;
    }
    Ok(changes)
}

/// Read a version, whether it is in force or not.
#[vespera::route(get, path = "/{id}", tags = ["policies"])]
pub async fn get_policy_version(
    Extension(db): Extension<DatabaseConnection>,
    Extension(events): Extension<EventBus>,
    Extension(images): Extension<Images>,
    Extension(current): Extension<CurrentUser>,
    Path(id): Path<String>,
) -> Result<Json<PolicyVersionResponse>, PluginError> {
    current.require_role("admin")?;
    catch_up(&db, &events, images).await?;
    let texts = Texts::new(db.clone(), images);
    let transaction = db.begin().await?;
    let (own, record) = texts.open(&transaction, &id).await?;
    let site = ContentLanguages::load(&transaction).await?;
    Ok(Json(PolicyVersionResponse::new(own, record, &site)?))
}

/// Change the text or the day of a version that is not in force yet.
#[vespera::route(put, path = "/{id}", tags = ["policies"])]
pub async fn update_policy_version(
    Extension(db): Extension<DatabaseConnection>,
    Extension(events): Extension<EventBus>,
    Extension(images): Extension<Images>,
    Extension(current): Extension<CurrentUser>,
    Path(id): Path<String>,
    Json(request): Json<UpdatePolicyVersionRequest>,
) -> Result<Json<PolicyVersionResponse>, PluginError> {
    current.require_role("admin")?;
    catch_up(&db, &events, images).await?;
    let actor = current.sub;
    let texts = Texts::new(db, images);
    let mut transaction = events.begin().await?;
    let db = transaction.connection();
    let clock = Clock::read(db).await?;
    let site = ContentLanguages::load(db).await?;
    let (mut own, mut record) = texts.open(db, &id).await?;
    refuse_started(&own)?;
    let kind = find_kind(db, &own.kind_id).await?;
    let first_day = match &request.effective_on {
        Some(text) => day(text)?,
        None => own.effective_on,
    };
    let (was, is) = (own.effective_on.is_some(), first_day.is_some());
    let base = request.base.unwrap_or_default();
    let mut unseen = vec![];
    if first_day != own.effective_on && base.options.is_some_and(|seen| seen != own.options_edit) {
        unseen.push(EditConflict {
            part: "options".to_string(),
            edit: options_edit(&own),
        });
    }

    let mut changes = vec![];
    if !is && unseen.is_empty() {
        // First of all, as nobody has to finish a version that sites do not get.
        changes =
            set_day(db, &texts, &clock, &actor, (&mut own, &mut record), first_day).await?;
    }
    let mut edited = None;
    if let Some(fields) = request.fields {
        match write(db, &texts, &actor, &id, fields, base.content).await {
            Ok(written) => record = written,
            Err(ContentError::Conflict(others)) => {
                unseen.extend(others.into_iter().map(EditConflict::from));
            }
            Err(error) => return Err(error.into()),
        }
        let seen = was && is;
        edited = Some(tell(texts.live.snapshot(&record)?, &kind, &own, [seen, seen]));
    }
    if !unseen.is_empty() {
        return Err(PluginError::edit_conflict(unseen));
    }
    if is {
        changes =
            set_day(db, &texts, &clock, &actor, (&mut own, &mut record), first_day).await?;
    }

    // Webhooks hear once of a version that has another text and another day.
    let told = was && is && edited.is_some();
    if let Some(content) = edited {
        transaction.emit(&ContentUpdated { actor: actor.clone(), content }).await?;
    }
    if !changes.is_empty() {
        let name = record.title.clone();
        transaction.emit(&VersionDated { actor, id, name, changes }).await?;
        if !told {
            let content = tell(texts.live.snapshot(&record)?, &kind, &own, [was, is]);
            transaction.emit(&ContentSeenChanged { content }).await?;
        }
    }
    transaction.commit().await?;
    Ok(Json(PolicyVersionResponse::new(own, record, &site)?))
}

/// Delete a version that is not in force yet. It can come back from the trash without its
/// day.
#[vespera::route(delete, path = "/{id}", tags = ["policies"])]
pub async fn delete_policy_version(
    Extension(db): Extension<DatabaseConnection>,
    Extension(events): Extension<EventBus>,
    Extension(images): Extension<Images>,
    Extension(trash): Extension<Trash>,
    Extension(current): Extension<CurrentUser>,
    Path(id): Path<String>,
) -> Result<Json<DeletePolicyVersionResponse>, PluginError> {
    current.require_role("admin")?;
    catch_up(&db, &events, images).await?;
    let texts = Texts::new(db, images);
    let mut transaction = events.begin().await?;
    let db = transaction.connection();
    let (own, _) = texts.open(db, &id).await?;
    refuse_started(&own)?;
    let kind = find_kind(db, &own.kind_id).await?;
    let kept = own_part(&own)?;
    let record = texts.live.delete_in(db, trash, &current.sub, &id, kept).await?;
    let content = tell(texts.live.snapshot(&record)?, &kind, &own, [is_public(&own), false]);
    own.delete(db).await?;
    transaction.emit(&ContentDeleted { actor: current.sub, content }).await?;
    transaction.commit().await?;
    Ok(Json(DeletePolicyVersionResponse { deleted_id: id }))
}

/// What webhooks need of a version that sites had, and that is deleted with its kind. The
/// activity log only has the kind.
pub(crate) fn gone(
    texts: &Texts,
    kind: &kinds::Model,
    own: &versions::Model,
    record: &Record,
) -> PluginResult<Option<ContentSeenChanged>> {
    if !is_public(own) {
        return Ok(None);
    }
    let content = tell(texts.live.snapshot(record)?, kind, own, [true, false]);
    Ok(Some(ContentSeenChanged { content }))
}

/// Read a version in one of the other languages.
#[vespera::route(get, path = "/{id}/translations/{locale}", tags = ["policies"])]
pub async fn get_policy_translation(
    Extension(db): Extension<DatabaseConnection>,
    Extension(events): Extension<EventBus>,
    Extension(images): Extension<Images>,
    Extension(current): Extension<CurrentUser>,
    Path((id, locale)): Path<(String, String)>,
) -> Result<Json<PolicyTranslationResponse>, PluginError> {
    current.require_role("admin")?;
    catch_up(&db, &events, images).await?;
    let texts = Texts::new(db.clone(), images);
    let transaction = db.begin().await?;
    let (own, _) = texts.open(&transaction, &id).await?;
    transaction.commit().await?;
    let translation = texts.of(&own).translation(&id, &locale).await?;
    let site = ContentLanguages::load(&db).await?;
    Ok(Json(PolicyTranslationResponse::new(&own, translation, &site)))
}

/// Write a version in one of the other languages. Once the version is in force, only
/// languages that sites have not got yet can change.
#[vespera::route(put, path = "/{id}/translations/{locale}", tags = ["policies"])]
pub async fn save_policy_translation(
    Extension(db): Extension<DatabaseConnection>,
    Extension(events): Extension<EventBus>,
    Extension(images): Extension<Images>,
    Extension(current): Extension<CurrentUser>,
    Path((id, locale)): Path<(String, String)>,
    Json(request): Json<SavePolicyTranslationRequest>,
) -> Result<Json<PolicyTranslationResponse>, PluginError> {
    current.require_role("admin")?;
    catch_up(&db, &events, images).await?;
    let texts = Texts::new(db, images);
    let mut transaction = events.begin().await?;
    let db = transaction.connection();
    let (own, record) = texts.open(db, &id).await?;
    let before = record.languages.iter().find(|language| language.locale == locale);
    let before = before.map_or(LanguageState::Missing, |language| language.state);
    let site = ContentLanguages::load(db).await?;
    if is_locked(&own, &site, &locale, before) {
        return Err(in_force("Visitors have read this translation while it was in force"));
    }
    let kind = find_kind(db, &own.kind_id).await?;
    let input = TranslationInput {
        title: record.title,
        fields: request.fields,
        complete: request.complete,
        source_revision: request.source_revision,
        revision: request.revision,
    };
    let (translation, mut saved) =
        texts.live.save_translation_in(db, &current.sub, &id, &locale, input).await?;
    let shows = [before, translation.state].contains(&LanguageState::Complete);
    saved.published = saved
        .published
        .filter(|_| shows)
        .map(|content| tell(content, &kind, &own, [true, true]));
    transaction.emit(&saved).await?;
    transaction.commit().await?;
    Ok(Json(PolicyTranslationResponse::new(&own, translation, &site)))
}
