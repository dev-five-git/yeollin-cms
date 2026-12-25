//! Templates of mails, mounted at `/api/mail`. Only administrators have to do with mails.

pub mod messages;
pub mod settings;
pub mod test;

use std::collections::BTreeMap;

use axum::{extract::Path, Extension, Json};
use sea_orm::DatabaseConnection;
use serde::{Deserialize, Serialize};
use vespera::Schema;
use yeollin_plugin::{
    yeollin_core::{
        ContentEdit, ContentTranslation, Images, LanguageState, LanguageStatus, RichText,
        TranslationInput,
    },
    Authorize, ContentBase, ContentError, ContentPatch, ContentStatus, CurrentUser, EventBus,
    MailTemplate, MailTemplates, PluginError, PluginResult, Seal, WidgetText,
};

use crate::{
    audit::TemplateChanged,
    server::{needs_password, saved},
    template::{current, entry_for, find, parts, repository, translation, Current, MailFields},
    words::{check_needed, with_keys, Mistake},
};

/// Something that a template can have, written as `{{key}}`.
#[derive(Clone, Debug, Serialize, Schema)]
pub struct MailValueResponse {
    pub key: String,
    /// What people read and write between the braces instead of the key. Any of the names
    /// is understood when a text is saved.
    pub name: WidgetText,
    pub example: WidgetText,
    /// Whether the body cannot be saved without it.
    pub needed: bool,
}

#[derive(Clone, Debug, Serialize, Schema)]
pub struct FirstWordsResponse {
    pub title: String,
    pub body: RichText,
}

#[derive(Clone, Debug, Serialize, Schema)]
#[serde(rename_all = "camelCase")]
pub struct MailTemplateResponse {
    /// As the plugin that sends it calls it, such as `forms-received`.
    pub id: String,
    pub name: WidgetText,
    /// Who gets it and when.
    pub note: WidgetText,
    /// Whether it is sent in the default language to everyone.
    pub in_default_language: bool,
    pub values: Vec<MailValueResponse>,
    /// What it said before anyone changed it, by language.
    pub first_words: BTreeMap<String, FirstWordsResponse>,
    /// The subject in the default language. Empty until someone writes it, if no plugin
    /// has words in that language. The English ones are sent until then.
    pub title: String,
    /// In the default language.
    pub fields: MailFields,
    /// The default language first, then the others of the site.
    pub languages: Vec<LanguageStatus>,
    /// Nothing until someone changes it.
    pub updated_at: Option<String>,
    pub updated_by: Option<String>,
    /// Last edit in the default language.
    pub content_edit: ContentEdit,
    /// State of what translations are made from.
    pub source_revision: i32,
}

impl MailTemplateResponse {
    fn new(template: &MailTemplate, own: Current) -> Self {
        let first_words = ["en", "ko"].into_iter().filter_map(|locale| {
            let words = template.first_words(locale)?;
            let (title, MailFields { body }) = parts(words);
            Some((locale.to_string(), FirstWordsResponse { title, body }))
        });
        let (updated_at, updated_by) = own.updated.unzip();
        Self {
            id: template.name().to_string(),
            name: template.title().clone(),
            note: template.note().clone(),
            in_default_language: template.is_in_default_language(),
            values: template
                .values()
                .iter()
                .map(|value| MailValueResponse {
                    key: value.key().to_string(),
                    name: value.name().clone(),
                    example: value.example().clone(),
                    needed: value.is_needed(),
                })
                .collect(),
            first_words: first_words.collect(),
            title: own.title,
            fields: own.fields,
            languages: own.languages,
            updated_at,
            updated_by,
            content_edit: own.content_edit,
            source_revision: own.source_revision,
        }
    }
}

#[derive(Clone, Debug, Serialize, Schema)]
#[serde(rename_all = "camelCase")]
pub struct ListMailTemplatesResponse {
    /// Those of the plugins in the application.
    pub templates: Vec<MailTemplateResponse>,
    /// Whether there is a server. Mails fail without one.
    pub is_set_up: bool,
    /// Whether someone has to enter the password of the server again, as nobody can read it
    /// anymore. Mails fail until then.
    pub needs_password: bool,
}

/// Revisions that were on screen. A part left out is not checked.
#[derive(Clone, Copy, Debug, Default, Deserialize, Schema)]
#[serde(default)]
pub struct MailTemplateBase {
    pub content: Option<i32>,
}

/// What is left out stays as it is.
#[derive(Debug, Deserialize, Schema)]
#[serde(rename_all = "camelCase")]
pub struct UpdateMailTemplateRequest {
    /// The subject in the default language.
    pub title: Option<String>,
    /// In the default language.
    pub fields: Option<MailFields>,
    /// Saving fails with `EDIT_CONFLICT` if it has a newer revision.
    pub base: Option<MailTemplateBase>,
}

#[derive(Clone, Debug, Serialize, Schema)]
#[serde(rename_all = "camelCase")]
pub struct MailTranslationResponse {
    pub locale: String,
    pub state: LanguageState,
    /// The subject.
    pub title: String,
    pub fields: MailFields,
    /// Declared complete by a person. Only then is it sent.
    pub complete: bool,
    /// State of the default language now. Send it back when saving.
    pub source_revision: i32,
    /// Set while the default language is newer.
    pub text_changed_at: Option<String>,
    pub updated_at: Option<String>,
    pub updated_by: Option<String>,
    /// Zero until someone writes the translation. Send it back when saving.
    pub revision: i32,
}

impl From<ContentTranslation<MailFields>> for MailTranslationResponse {
    fn from(translation: ContentTranslation<MailFields>) -> Self {
        Self {
            locale: translation.locale,
            state: translation.state,
            title: translation.title,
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
pub struct SaveMailTranslationRequest {
    /// The subject.
    pub title: String,
    pub fields: MailFields,
    /// Needs a subject and a body with every value that is needed.
    pub complete: bool,
    /// `sourceRevision` of the translation that was on screen.
    pub source_revision: Option<i32>,
    /// `revision` of the translation that was on screen.
    pub revision: Option<i32>,
}

fn refused(mistake: Mistake) -> PluginError {
    match mistake {
        Mistake::Unknown(names) => PluginError::bad_request(format!(
            "The template has no value called {}",
            names.join(", ")
        ))
        .with_code("UNKNOWN_VALUE"),
        Mistake::Missing(keys) => PluginError::bad_request(format!(
            "The body needs {{{{{}}}}}",
            keys.join("}}, {{")
        ))
        .with_code("VALUE_NEEDED"),
    }
}

/// A subject and a body with keys instead of the names that people write.
pub(crate) fn checked(
    template: &MailTemplate,
    title: &str,
    fields: &MailFields,
    whole: bool,
) -> PluginResult<(String, MailFields)> {
    let title = with_keys(title, template.values()).map_err(refused)?;
    let body = with_keys(fields.body.as_html(), template.values()).map_err(refused)?;
    if whole {
        let blank = [("title", title.trim().is_empty()), ("body", fields.body.is_empty())];
        let missing: Vec<_> =
            blank.into_iter().filter(|(_, blank)| *blank).map(|(part, _)| part.to_string()).collect();
        if !missing.is_empty() {
            return Err(ContentError::Incomplete(missing).into());
        }
        check_needed(&body, template.values()).map_err(refused)?;
    }
    Ok((title, MailFields { body: RichText::from_html(&body) }))
}

/// List the kinds of mail that the plugins send, with what they say.
#[vespera::route(get, tags = ["mail"])]
pub async fn list_mail_templates(
    Extension(db): Extension<DatabaseConnection>,
    Extension(images): Extension<Images>,
    Extension(all): Extension<MailTemplates>,
    Extension(seal): Extension<Seal>,
    Extension(user): Extension<CurrentUser>,
) -> Result<Json<ListMailTemplatesResponse>, PluginError> {
    user.require_role("admin")?;
    let repository = repository(db.clone(), images);
    let mut templates = vec![];
    for template in all.iter() {
        let own = current(&db, &repository, template).await?;
        templates.push(MailTemplateResponse::new(template, own));
    }
    let server = saved(&db, &seal).await?;
    Ok(Json(ListMailTemplatesResponse {
        templates,
        is_set_up: server.is_some(),
        needs_password: server.as_ref().is_some_and(needs_password),
    }))
}

/// Read a template.
#[vespera::route(get, path = "/{id}", tags = ["mail"])]
pub async fn get_mail_template(
    Extension(db): Extension<DatabaseConnection>,
    Extension(images): Extension<Images>,
    Extension(all): Extension<MailTemplates>,
    Extension(user): Extension<CurrentUser>,
    Path(id): Path<String>,
) -> Result<Json<MailTemplateResponse>, PluginError> {
    user.require_role("admin")?;
    let template = find(&all, &id)?;
    let own = current(&db, &repository(db.clone(), images), template).await?;
    Ok(Json(MailTemplateResponse::new(template, own)))
}

/// Change what a kind of mail says in the default language, from the next one on.
#[vespera::route(put, path = "/{id}", tags = ["mail"])]
pub async fn update_mail_template(
    Extension(db): Extension<DatabaseConnection>,
    Extension(events): Extension<EventBus>,
    Extension(images): Extension<Images>,
    Extension(all): Extension<MailTemplates>,
    Extension(user): Extension<CurrentUser>,
    Path(id): Path<String>,
    Json(request): Json<UpdateMailTemplateRequest>,
) -> Result<Json<MailTemplateResponse>, PluginError> {
    user.require_role("admin")?;
    let template = find(&all, &id)?;
    let actor = user.sub;
    let repository = repository(db.clone(), images);
    let before = current(&db, &repository, template).await?;
    let title = request.title.unwrap_or_else(|| before.title.clone());
    let fields = request.fields.unwrap_or_else(|| before.fields.clone());
    let (title, fields) = checked(template, &title, &fields, true)?;
    if (&title, &fields) == (&before.title, &before.fields) {
        return Ok(Json(MailTemplateResponse::new(template, before)));
    }
    let mut transaction = events.begin().await?;
    let connection = transaction.connection();
    let entry = entry_for(connection, &repository, template).await?;
    let patch = ContentPatch {
        title: Some(title),
        slug: None,
        remember_old_slug: false,
        old_slugs: None,
        fields: Some(fields),
        fields_to_save: Default::default(),
        base: ContentBase {
            content: request.base.unwrap_or_default().content,
            slug: None,
            media: None,
        },
    };
    let record = repository.update_in(connection, &actor, &entry, patch).await?.record;
    if record.status != ContentStatus::Published {
        // The first words in this language.
        let status = ContentStatus::Published;
        repository.transition_in(connection, &actor, &entry, status).await?;
    }
    let locale = record.languages.first().map(|own| own.locale.clone()).unwrap_or_default();
    let title = template.title().clone();
    transaction.emit(&TemplateChanged { actor, template: id, title, locale }).await?;
    transaction.commit().await?;
    let own = current(&db, &repository, template).await?;
    Ok(Json(MailTemplateResponse::new(template, own)))
}

/// Read a template in one of the other languages.
#[vespera::route(get, path = "/{id}/translations/{locale}", tags = ["mail"])]
pub async fn get_mail_translation(
    Extension(db): Extension<DatabaseConnection>,
    Extension(images): Extension<Images>,
    Extension(all): Extension<MailTemplates>,
    Extension(user): Extension<CurrentUser>,
    Path((id, locale)): Path<(String, String)>,
) -> Result<Json<MailTranslationResponse>, PluginError> {
    user.require_role("admin")?;
    let template = find(&all, &id)?;
    let own = translation(&db, &repository(db.clone(), images), template, &locale).await?;
    Ok(Json(own.into()))
}

/// Write a template in one of the other languages.
#[vespera::route(put, path = "/{id}/translations/{locale}", tags = ["mail"])]
pub async fn save_mail_translation(
    Extension(db): Extension<DatabaseConnection>,
    Extension(events): Extension<EventBus>,
    Extension(images): Extension<Images>,
    Extension(all): Extension<MailTemplates>,
    Extension(user): Extension<CurrentUser>,
    Path((id, locale)): Path<(String, String)>,
    Json(request): Json<SaveMailTranslationRequest>,
) -> Result<Json<MailTranslationResponse>, PluginError> {
    user.require_role("admin")?;
    let template = find(&all, &id)?;
    let actor = user.sub;
    let (title, fields) = checked(template, &request.title, &request.fields, request.complete)?;
    let input = TranslationInput {
        title,
        fields,
        complete: request.complete,
        source_revision: request.source_revision,
        revision: request.revision,
    };
    let repository = repository(db, images);
    let mut transaction = events.begin().await?;
    let db = transaction.connection();
    let entry = entry_for(db, &repository, template).await?;
    let (saved, _) = repository.save_translation_in(db, &actor, &entry, &locale, input).await?;
    let title = template.title().clone();
    transaction.emit(&TemplateChanged { actor, template: id, title, locale }).await?;
    transaction.commit().await?;
    Ok(Json(saved.into()))
}
