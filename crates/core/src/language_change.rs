//! Changing the languages of a site that has content already.
//!
//! An entry holds the default language itself, and the others are translations of it.
//! Another default language therefore moves the texts of every entry, in the
//! transaction that saves the setting, so that either all of them move or none.

use std::collections::{BTreeMap, HashMap};

use sea_orm::{
    ActiveModelTrait, ColumnTrait, ConnectionTrait, EntityTrait, IntoActiveModel, QueryFilter,
    QueryOrder, QuerySelect,
};
use serde::Serialize;
use vespera::Schema;

use crate::{
    content::source_revision,
    content_copies::copied_collection,
    content_trash::{count_content_in_trash, entries_in_trash},
    models::{content_entries, content_translations},
    ContentCollections, ContentError, ContentLanguages, ContentLanguagesChanged, ContentShape,
    ContentSnapshot, ContentStatus, EventTransaction, LanguageState, MissingTranslation, Trash,
};

/// Databases limit how many values one statement may name.
const CHUNK: usize = 500;

type Entry = (content_entries::Model, Vec<content_translations::Model>);

/// How much of the content there is in one language.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Schema)]
#[serde(rename_all = "camelCase")]
pub struct LanguageProgress {
    pub code: String,
    pub collections: Vec<CollectionProgress>,
    /// Entries with anything written in the language.
    pub written: u64,
    /// Published entries whose translation shows as soon as the language is public.
    pub published: u64,
    /// Entries that keep the language from becoming the default one, because it is
    /// missing, unfinished, or older than the default language.
    pub incomplete: u64,
    /// How many more of them wait in the trash.
    pub incomplete_in_trash: u64,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Schema)]
#[serde(rename_all = "camelCase")]
pub struct CollectionProgress {
    pub name: String,
    pub label: String,
    pub label_ko: Option<String>,
    /// Entries that are finished in the language, also if the default one is newer.
    pub complete: u64,
    /// Entries that keep the language from becoming the default one.
    pub incomplete: u64,
    pub total: u64,
}

/// Every language of the site, and those it had before that something is written in.
pub async fn language_progress(
    db: &impl ConnectionTrait,
    collections: &ContentCollections,
    trash: Trash,
) -> Result<Vec<LanguageProgress>, ContentError> {
    let languages = ContentLanguages::load(db).await?;
    let mut codes = languages.codes();
    let known: Vec<String> = content_translations::Entity::find()
        .select_only()
        .column(content_translations::Column::Locale)
        .distinct()
        .order_by_asc(content_translations::Column::Locale)
        .into_tuple()
        .all(db)
        .await?;
    codes.extend(known.into_iter().filter(|code| !languages.codes().contains(code)));

    let empty: Vec<_> = collections
        .iter()
        .map(|shape| CollectionProgress {
            name: shape.name.to_string(),
            label: shape.label.to_string(),
            label_ko: shape.label_ko.map(str::to_string),
            complete: 0,
            incomplete: 0,
            total: 0,
        })
        .collect();
    let mut progress: Vec<_> = codes
        .into_iter()
        .map(|code| LanguageProgress {
            code,
            collections: empty.clone(),
            ..Default::default()
        })
        .collect();

    for ids in entry_ids(db).await?.chunks(CHUNK) {
        for (entry, translations) in load(db, ids).await? {
            let mut shapes = collections.iter().enumerate();
            let Some((place, shape)) = shapes.find(|(_, shape)| shape.name == entry.collection)
            else {
                continue;
            };
            let published = entry.status == ContentStatus::Published.as_str();
            for language in &mut progress {
                let text = Text::of(shape, &entry, &translations, &language.code, &languages)?;
                let incomplete = u64::from(!text.complete || text.outdated);
                let counted = &mut language.collections[place];
                counted.total += 1;
                counted.incomplete += incomplete;
                counted.complete += u64::from(text.complete);
                language.written += u64::from(text.written);
                language.published += u64::from(published && text.complete);
                language.incomplete += incomplete;
            }
        }
    }
    if trash == Trash::Kept {
        for (locale, entry, translations) in entries_in_trash(db).await? {
            let Some(shape) = collections.get(&entry.collection) else {
                continue;
            };
            let then = ContentLanguages {
                default: locale,
                ..languages.clone()
            };
            for language in &mut progress {
                let text = Text::of(shape, &entry, &translations, &language.code, &then)?;
                language.incomplete_in_trash += u64::from(!text.complete || text.outdated);
            }
        }
    }
    Ok(progress)
}

/// What an entry has in one language.
struct Text {
    complete: bool,
    outdated: bool,
    written: bool,
}

impl Text {
    fn of(
        shape: &ContentShape,
        entry: &content_entries::Model,
        translations: &[content_translations::Model],
        code: &str,
        languages: &ContentLanguages,
    ) -> Result<Self, ContentError> {
        if code == languages.default {
            return Ok(Self {
                complete: shape.state(&entry.title, &entry.fields)? == LanguageState::Complete,
                outdated: false,
                written: !shape.is_blank(&entry.title, &entry.fields)?,
            });
        }
        let Some(translation) = translations.iter().find(|other| other.locale == code) else {
            return Ok(Self {
                complete: false,
                outdated: false,
                written: false,
            });
        };
        Ok(Self {
            complete: translation.complete,
            outdated: source_revision(entry) > translation.source_revision,
            written: !shape.is_blank(&translation.title, &translation.fields)?,
        })
    }
}

/// Make the content fit other languages, before they are saved in the same
/// transaction.
///
/// Fails with [`ContentError::DefaultLanguageIncomplete`] if entries lack a finished
/// text in the new default language. Tells every published entry that looks different
/// from now on.
pub async fn change_languages(
    transaction: &mut EventTransaction,
    collections: &ContentCollections,
    trash: Trash,
    before: &ContentLanguages,
    after: &ContentLanguages,
) -> Result<(), ContentError> {
    if before == after {
        return Ok(());
    }
    let moves = before.default != after.default;
    if moves {
        refuse_incomplete(transaction, collections, trash, &after.default).await?;
    }

    for ids in entry_ids(transaction.connection()).await?.chunks(CHUNK) {
        for (mut entry, mut translations) in load(transaction.connection(), ids).await? {
            if let Some(copied) = copied_collection(&entry.collection) {
                // Nobody sees a copy, and it need not be finished in any language.
                if let Some(shape) = collections.get(copied).filter(|_| moves) {
                    relocate(shape, &mut entry, &mut translations, &before.default, &after.default)?;
                    store(transaction, &entry, &translations).await?;
                }
                continue;
            }
            let Some(shape) = collections.get(&entry.collection) else {
                continue;
            };
            let shown = shown_languages(&translations, before, after, before);
            if moves {
                relocate(shape, &mut entry, &mut translations, &before.default, &after.default)?;
                store(transaction, &entry, &translations).await?;
            }
            let published = entry.status == ContentStatus::Published.as_str();
            let differs = shown != shown_languages(&translations, before, after, after);
            // Whoever keeps a copy of the default language needs all of them if it moved.
            if moves || (published && differs) {
                let own = match shape.own {
                    Some(state) => state(transaction.connection(), &entry.id).await?,
                    None => None,
                };
                let mut content = ContentSnapshot::try_from(entry)?;
                content.own = own;
                content.fields = collections.shown(shape, &content.fields)?;
                transaction.emit(&ContentLanguagesChanged { content }).await?;
            }
        }
    }
    Ok(())
}

async fn refuse_incomplete(
    transaction: &EventTransaction,
    collections: &ContentCollections,
    trash: Trash,
    code: &str,
) -> Result<(), ContentError> {
    let progress = language_progress(transaction.connection(), collections, trash).await?;
    let (entries, in_trash) = match progress.iter().find(|language| language.code == code) {
        Some(language) => (language.incomplete, language.incomplete_in_trash),
        // Nothing has ever been written in it.
        None => {
            let everything = &progress[0];
            let entries = everything.collections.iter().map(|collection| collection.total).sum();
            let in_trash = match trash {
                Trash::Kept => count_content_in_trash(transaction.connection()).await?,
                Trash::Skipped => 0,
            };
            (entries, in_trash)
        }
    };
    if entries + in_trash > 0 {
        return Err(ContentError::DefaultLanguageIncomplete { entries, in_trash });
    }
    Ok(())
}

/// Which text the public API answers with, for every language that someone may ask
/// for and for nobody's choice.
fn shown_languages<'a>(
    translations: &[content_translations::Model],
    before: &'a ContentLanguages,
    after: &'a ContentLanguages,
    now: &'a ContentLanguages,
) -> BTreeMap<Option<&'a str>, Option<&'a str>> {
    let codes = [before, after].into_iter().flat_map(|languages| {
        std::iter::once(languages.default.as_str())
            .chain(languages.others.iter().map(|language| language.code.as_str()))
    });
    let mut shown: BTreeMap<_, _> = codes
        .map(|code| {
            let own = code == now.default
                || now.other(code).is_some_and(|language| language.public)
                    && translations.iter().any(|other| other.locale == code && other.complete);
            let text = match (own, now.missing_translation) {
                (true, _) => Some(code),
                (false, MissingTranslation::DefaultLanguage) => Some(now.default.as_str()),
                (false, MissingTranslation::Empty) => None,
            };
            (Some(code), text)
        })
        .collect();
    shown.insert(None, Some(now.default.as_str()));
    shown
}

/// Let two languages of an entry change places.
///
/// The one that was the default becomes a translation that is up to date. Those into
/// other languages stay as new or old as they were.
pub(crate) fn relocate(
    shape: &ContentShape,
    entry: &mut content_entries::Model,
    translations: &mut Vec<content_translations::Model>,
    from: &str,
    to: &str,
) -> Result<(), ContentError> {
    let next = translations
        .iter()
        .position(|translation| translation.locale == to)
        .map(|place| translations.remove(place));
    translations.retain(|translation| translation.locale != from);

    // Another number than either had, so that nobody saves over what has moved.
    let edit = entry.content_edit.max(next.as_ref().map_or(0, |next| next.content_edit)) + 1;
    if !shape.is_blank(&entry.title, &entry.fields)? {
        translations.push(content_translations::Model {
            entry_id: entry.id.clone(),
            locale: from.to_string(),
            title: entry.title.clone(),
            fields: entry.fields.clone(),
            complete: shape.state(&entry.title, &entry.fields)? == LanguageState::Complete,
            source_revision: source_revision(entry),
            updated_by: entry
                .content_edited_by
                .clone()
                .or_else(|| entry.updated_by.clone())
                .unwrap_or_else(|| entry.author.clone()),
            updated_at: entry.content_edited_at.unwrap_or(entry.updated_at),
            content_edit: edit,
        });
    }
    entry.fields = shape.shared(&entry.fields, next.as_ref().map(|next| &next.fields))?;
    entry.content_edit = edit;
    match next {
        Some(next) => {
            entry.title = next.title;
            entry.content_edited_at = Some(next.updated_at);
            entry.content_edited_by = Some(next.updated_by);
        }
        None if shape.has_title => entry.title.clear(),
        None => {}
    }
    Ok(())
}

async fn store(
    transaction: &EventTransaction,
    entry: &content_entries::Model,
    translations: &[content_translations::Model],
) -> Result<(), ContentError> {
    let db = transaction.connection();
    entry.clone().into_active_model().reset_all().update(db).await?;
    content_translations::Entity::delete_many()
        .filter(content_translations::Column::EntryId.eq(&entry.id))
        .exec(db)
        .await?;
    for translation in translations {
        translation.clone().into_active_model().reset_all().insert(db).await?;
    }
    Ok(())
}

async fn entry_ids(db: &impl ConnectionTrait) -> Result<Vec<String>, ContentError> {
    Ok(content_entries::Entity::find()
        .select_only()
        .column(content_entries::Column::Id)
        .order_by_asc(content_entries::Column::CreatedAt)
        .order_by_asc(content_entries::Column::Id)
        .into_tuple()
        .all(db)
        .await?)
}

pub(crate) async fn load(db: &impl ConnectionTrait, ids: &[String]) -> Result<Vec<Entry>, ContentError> {
    let entries = content_entries::Entity::find()
        .filter(content_entries::Column::Id.is_in(ids))
        .all(db)
        .await?;
    let mut translations: HashMap<String, Vec<_>> = HashMap::new();
    for translation in content_translations::Entity::find()
        .filter(content_translations::Column::EntryId.is_in(ids))
        .order_by_asc(content_translations::Column::Locale)
        .all(db)
        .await?
    {
        translations.entry(translation.entry_id.clone()).or_default().push(translation);
    }
    Ok(entries
        .into_iter()
        .map(|entry| {
            let own = translations.remove(&entry.id).unwrap_or_default();
            (entry, own)
        })
        .collect())
}
