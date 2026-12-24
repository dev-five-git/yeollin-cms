//! What the site of a customer reads, mounted at `/api/faq/public`. Nobody signs in for it,
//! so it only has public questions.

use std::collections::HashMap;

use axum::{extract::Query, Extension, Json};
use sea_orm::DatabaseConnection;
use serde::{Deserialize, Serialize};
use vespera::Schema;
use yeollin_plugin::{
    names,
    yeollin_core::{
        ContentLanguages, ContentQuery, Images, MissingTranslation, PublishedContent, RichText,
    },
    ContentStatus, PluginError, PluginResult,
};

use super::read_all;
use crate::{
    category::all_categories,
    question::{all_questions, repository},
};

#[derive(Debug, Deserialize, Schema)]
pub struct PublicFaqQuery {
    /// Language code. The default language when left out.
    pub locale: Option<String>,
}

#[derive(Debug, Serialize, Schema)]
pub struct PublicFaqResponse {
    /// In the order that administrators chose. One can be without a question.
    pub categories: Vec<PublicFaqCategory>,
    /// By category, in the order that administrators chose. Those without a category come
    /// last.
    pub questions: Vec<PublicFaqQuestion>,
}

#[derive(Debug, Serialize, Schema)]
pub struct PublicFaqCategory {
    pub id: String,
    /// In the default language if it has no name in the one asked for.
    pub name: String,
}

#[derive(Debug, Serialize, Schema)]
#[serde(rename_all = "camelCase")]
pub struct PublicFaqQuestion {
    pub id: String,
    /// Nothing without a category.
    pub category_id: Option<String>,
    pub question: String,
    pub answer: RichText,
    /// Language of the question and the answer.
    pub locale: String,
    /// False when the default language stands in for the one asked for.
    pub translated: bool,
}

/// List the categories and all public questions.
///
/// Questions without a translation are left out if the site leaves them empty.
#[vespera::route(get, tags = ["faq"])]
pub async fn public_faq(
    Extension(db): Extension<DatabaseConnection>,
    Extension(images): Extension<Images>,
    Query(query): Query<PublicFaqQuery>,
) -> Result<Json<PublicFaqResponse>, PluginError> {
    let languages = ContentLanguages::load(&db).await?;
    let categories = all_categories(&db).await?;
    let all = all_questions(&db, &categories).await?;
    let repository = repository(db, images);
    let published = ContentQuery {
        status: Some(ContentStatus::Published),
        ..ContentQuery::default()
    };
    let mut records = read_all(&repository, &all, published).await?;
    let records = all.iter().filter_map(|own| records.remove(&own.entry_id)).collect();
    let mut chosen: HashMap<_, _> =
        all.into_iter().map(|own| (own.entry_id, own.category_id)).collect();
    let locale = query.locale.as_deref();
    let shown = repository.shown_in(records, locale).await?;
    let needs_translation = languages.missing_translation == MissingTranslation::Empty;
    // Nobody outside learns of a language that is not public yet.
    let public = locale
        .filter(|code| languages.other(code).is_some_and(|language| language.public));
    Ok(Json(PublicFaqResponse {
        categories: categories
            .into_iter()
            .map(|category| {
                let names = names::read(&category.names)?;
                Ok(PublicFaqCategory {
                    name: names::shown_in(&names, &languages, public).to_string(),
                    id: category.id,
                })
            })
            .collect::<PluginResult<_>>()?,
        questions: shown
            .into_iter()
            .filter(|question| question.translated || !needs_translation)
            .map(|PublishedContent { record, locale, translated }| PublicFaqQuestion {
                category_id: chosen.remove(&record.id).flatten(),
                id: record.id,
                question: record.title,
                answer: record.fields.answer,
                locale,
                translated,
            })
            .collect(),
    }))
}
