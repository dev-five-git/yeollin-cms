//! What entries say in words, whatever collection they belong to.

use sea_orm::ConnectionTrait;

use crate::{language_change::load, ContentCollections, ContentError, ContentLanguages};

/// An entry in one language, without its formatting.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ContentText {
    pub entry_id: String,
    pub locale: String,
    pub title: String,
    /// Everything but the title.
    pub words: String,
}

/// Read these entries in every language that has been saved, the default one among
/// them. Leaves out what is not there, or belongs to no collection of the application.
pub async fn content_texts(
    db: &impl ConnectionTrait,
    collections: &ContentCollections,
    ids: &[String],
) -> Result<Vec<ContentText>, ContentError> {
    let default = ContentLanguages::load(db).await?.default;
    let mut texts = vec![];
    for (entry, translations) in load(db, ids).await? {
        let Some(shape) = collections.get(&entry.collection) else {
            continue;
        };
        let own = (default.clone(), entry.title, entry.fields);
        let others = translations.into_iter().map(|other| (other.locale, other.title, other.fields));
        for (locale, title, fields) in std::iter::once(own).chain(others) {
            texts.push(ContentText {
                entry_id: entry.id.clone(),
                locale,
                title,
                words: shape.words(&fields)?,
            });
        }
    }
    Ok(texts)
}
