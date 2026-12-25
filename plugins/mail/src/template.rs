//! What the templates say.
//!
//! Until someone changes a template, it says what its plugin brings, and nothing of it is
//! stored. A site can so begin in any language. From then on its text is content, with the
//! languages of the site like everything else.

use std::{future::Future, pin::Pin};

use sea_orm::{
    ActiveModelTrait, ColumnTrait, ConnectionTrait, DatabaseConnection, DatabaseTransaction,
    EntityTrait, QueryFilter, Set,
};
use serde::{Deserialize, Serialize};
use vespera::Schema;
use yeollin_plugin::{
    yeollin_core::{
        ContentEdit, ContentLanguages, ContentTranslation, Images, LanguageState, LanguageStatus,
        OwnContentState, RichText,
    },
    ContentError, ContentFields, ContentRecord, ContentRepository, ContentStatus, FirstWords,
    MailTemplate, MailTemplates, NewContent, OwnContent, PluginError, PluginResult,
};

use crate::{models::templates, PLUGIN_NAME};

/// Whoever is behind the words that a plugin brings.
const NOBODY: &str = "system";
/// Stands in where nobody has written anything and no plugin has either.
const LAST_RESORT: &str = "en";

/// What a template has in one language besides its subject, which is the title.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize, Schema)]
#[serde(default)]
pub struct MailFields {
    pub body: RichText,
}

impl ContentFields for MailFields {
    fn missing_text(&self) -> Vec<&'static str> {
        self.body.is_empty().then_some("body").into_iter().collect()
    }
}

pub(crate) type Repository = ContentRepository<MailFields>;

pub(crate) fn content() -> OwnContent {
    OwnContent::new::<MailFields>(PLUGIN_NAME, "Mail templates", "/mail", state)
        .with_label_ko("메일 템플릿")
        .admin_only()
        .not_searched()
}

/// Sites never see them, so webhooks have nothing to tell.
fn state<'a>(
    _db: &'a DatabaseTransaction,
    _id: &'a str,
) -> Pin<Box<dyn Future<Output = Result<Option<OwnContentState>, ContentError>> + Send + 'a>> {
    Box::pin(async { Ok(None) })
}

pub(crate) fn repository(db: DatabaseConnection, images: Images) -> Repository {
    ContentRepository::new(db, PLUGIN_NAME).with_images(images)
}

pub(crate) fn find<'a>(templates: &'a MailTemplates, name: &str) -> PluginResult<&'a MailTemplate> {
    templates.get(name).ok_or_else(|| PluginError::not_found("Template not found"))
}

/// ID of the entry with the text. Nothing until someone has changed the template.
async fn entry_of(db: &impl ConnectionTrait, name: &str) -> PluginResult<Option<String>> {
    let found = templates::Entity::find().filter(templates::Column::Name.eq(name)).one(db).await?;
    Ok(found.map(|own| own.entry_id))
}

/// The entry with the text, which begins with what the plugin brings.
pub(crate) async fn entry_for(
    db: &DatabaseTransaction,
    repository: &Repository,
    template: &MailTemplate,
) -> PluginResult<String> {
    if let Some(id) = entry_of(db, template.name()).await? {
        return Ok(id);
    }
    let words = template.first_words(&ContentLanguages::load(db).await?.default);
    let (title, fields) = words.map(parts).unwrap_or_default();
    let input = NewContent { title, slug: template.name().to_string(), fields };
    let record = repository.create_in(db, NOBODY, input).await?;
    let own = templates::ActiveModel {
        entry_id: Set(record.id.clone()),
        name: Set(template.name().to_string()),
    };
    own.insert(db).await?;
    if words.is_some() {
        repository.transition_in(db, NOBODY, &record.id, ContentStatus::Published).await?;
    }
    Ok(record.id)
}

/// A subject and what else belongs to it.
pub(crate) fn parts(words: FirstWords) -> (String, MailFields) {
    (words.subject.to_string(), MailFields { body: RichText::from_html(words.body) })
}

/// A template in the default language, and how far the others are.
pub(crate) struct Current {
    pub title: String,
    pub fields: MailFields,
    pub languages: Vec<LanguageStatus>,
    /// Nothing until someone changes it.
    pub updated: Option<(String, String)>,
    pub content_edit: ContentEdit,
    pub source_revision: i32,
}

pub(crate) async fn current(
    db: &DatabaseConnection,
    repository: &Repository,
    template: &MailTemplate,
) -> PluginResult<Current> {
    let Some(id) = entry_of(db, template.name()).await? else {
        let codes = ContentLanguages::load(db).await?.codes();
        let (title, fields) = template.first_words(&codes[0]).map(parts).unwrap_or_default();
        let state = |locale: &str| match template.first_words(locale) {
            Some(_) => LanguageState::Complete,
            None => LanguageState::Missing,
        };
        return Ok(Current {
            title,
            fields,
            languages: codes
                .into_iter()
                .map(|locale| LanguageStatus { state: state(&locale), locale })
                .collect(),
            updated: None,
            content_edit: ContentEdit::default(),
            source_revision: 0,
        });
    };
    let mut record = repository.get(&id).await?;
    for language in record.languages.iter_mut().skip(1) {
        if language.state == LanguageState::Missing {
            language.state = translation(db, repository, template, &language.locale).await?.state;
        }
    }
    Ok(Current {
        title: record.title,
        fields: record.fields,
        languages: record.languages,
        updated: Some((record.updated_at, record.updated_by)),
        content_edit: record.content_edit,
        source_revision: record.source_revision,
    })
}

/// A template in one of the other languages. What the plugin brings counts as finished
/// until someone writes something else, like any translation that a person has finished.
pub(crate) async fn translation(
    db: &DatabaseConnection,
    repository: &Repository,
    template: &MailTemplate,
    locale: &str,
) -> PluginResult<ContentTranslation<MailFields>> {
    let languages = ContentLanguages::load(db).await?;
    if languages.other(locale).is_none() {
        return Err(ContentError::UnknownLanguage(locale.to_string()).into());
    }
    let mut own = ContentTranslation {
        locale: locale.to_string(),
        state: LanguageState::Missing,
        title: String::new(),
        fields: MailFields::default(),
        complete: false,
        source_revision: 0,
        media_changed_at: None,
        text_changed_at: None,
        updated_at: None,
        updated_by: None,
        revision: 0,
    };
    let mut source: Option<ContentRecord<MailFields>> = None;
    if let Some(id) = entry_of(db, template.name()).await? {
        own = repository.translation(&id, locale).await?;
        source = Some(repository.get(&id).await?);
    }
    if own.revision > 0 {
        return Ok(own);
    }
    if let Some(words) = template.first_words(locale) {
        (own.title, own.fields) = parts(words);
        own.complete = true;
        own.state = LanguageState::Complete;
        if let Some(source) = source.filter(|source| source.content_edit.revision > 0) {
            own.state = LanguageState::Outdated;
            own.text_changed_at = source.content_edit.edited_at;
        }
    }
    Ok(own)
}

/// What a mail says, and in which language.
pub(crate) struct Words {
    pub locale: String,
    pub subject: String,
    pub body: RichText,
}

/// The words for someone who reads this language. Those of the default language stand in
/// for what nobody has finished, whatever the site does with other content.
pub(crate) async fn words_for(
    repository: &Repository,
    db: &DatabaseConnection,
    template: &MailTemplate,
    wanted: Option<&str>,
) -> PluginResult<Words> {
    let words = |locale: &str, subject: String, fields: MailFields| Words {
        locale: locale.to_string(),
        subject,
        body: fields.body,
    };
    let languages = ContentLanguages::load(db).await?;
    if let Some(locale) = wanted.filter(|_| !template.is_in_default_language()) {
        if *locale != languages.default && languages.shows(locale) {
            let own = translation(db, repository, template, locale).await?;
            if own.complete {
                return Ok(words(locale, own.title, own.fields));
            }
        }
    }
    let own = current(db, repository, template).await?;
    if own.languages.first().is_some_and(|language| language.state == LanguageState::Complete) {
        return Ok(words(&languages.default, own.title, own.fields));
    }
    let first = template.first_words(LAST_RESORT).ok_or_else(PluginError::internal)?;
    let (subject, fields) = parts(first);
    Ok(words(LAST_RESORT, subject, fields))
}
