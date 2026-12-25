//! What a question is.
//!
//! The question and its answer are content, so that the languages of the site, the search,
//! and the trash treat them like pages. It is on the site for as long as it is published.
//! A table of this plugin has the category and the order.

use std::{collections::HashMap, future::Future, pin::Pin};

use sea_orm::{
    ColumnTrait, ConnectionTrait, DatabaseConnection, DatabaseTransaction, EntityTrait, Order,
    QueryFilter, QueryOrder,
};
use serde::{Deserialize, Serialize};
use serde_json::Map;
use vespera::Schema;
use yeollin_plugin::{
    yeollin_core::{is_published, ContentEdit, ContentSnapshot, Images, OwnContentState, RichText},
    ContentError, ContentFields, ContentRecord, ContentRepository, ContentStatus, OwnContent,
    PluginError, PluginResult,
};

use crate::{
    models::{question_categories, questions},
    PLUGIN_NAME,
};

/// What a question has in one language besides itself, which is the title.
#[derive(Clone, Debug, Default, Serialize, Deserialize, Schema)]
#[serde(default)]
pub struct QuestionFields {
    pub answer: RichText,
}

impl ContentFields for QuestionFields {
    fn missing_text(&self) -> Vec<&'static str> {
        self.answer.is_empty().then_some("answer").into_iter().collect()
    }
}

pub(crate) fn content() -> OwnContent {
    OwnContent::new::<QuestionFields>(PLUGIN_NAME, "FAQ", "/faq", state)
}

pub(crate) fn repository(
    db: DatabaseConnection,
    images: Images,
) -> ContentRepository<QuestionFields> {
    ContentRepository::new(db, PLUGIN_NAME).with_images(images)
}

/// A question with its content. Tells who deleted it if it is gone.
pub(crate) async fn open(
    db: &DatabaseTransaction,
    repository: &ContentRepository<QuestionFields>,
    id: &str,
) -> PluginResult<(questions::Model, ContentRecord<QuestionFields>)> {
    let record = repository.get_in(db, id).await?;
    let own = questions::Entity::find_by_id(id)
        .one(db)
        .await?
        .ok_or_else(|| PluginError::not_found("Question not found"))?;
    Ok((own, record))
}

pub(crate) fn is_public(record: &ContentRecord<QuestionFields>) -> bool {
    record.status == ContentStatus::Published
}

/// The content for events, with what webhooks tell of it.
pub(crate) fn tell(content: ContentSnapshot, seen_before: bool, seen: bool) -> ContentSnapshot {
    ContentSnapshot {
        own: Some(OwnContentState {
            seen_before,
            seen,
            // Sites ask for all of them at once.
            address: Map::new(),
        }),
        ..content
    }
}

/// What webhooks need when the languages of the site change what a question says.
fn state<'a>(
    db: &'a DatabaseTransaction,
    id: &'a str,
) -> Pin<Box<dyn Future<Output = Result<Option<OwnContentState>, ContentError>> + Send + 'a>> {
    Box::pin(async move {
        let seen = is_published(db, id).await?;
        Ok(Some(OwnContentState {
            seen_before: seen,
            seen,
            address: Map::new(),
        }))
    })
}

/// Last edit of the category.
pub(crate) fn options_edit(own: &questions::Model) -> ContentEdit {
    ContentEdit {
        revision: own.options_edit,
        edited_at: own.options_edited_at.map(|time| time.to_rfc3339()),
        edited_by: own.options_edited_by.clone(),
    }
}

/// The questions of a category, or those without one, in their order.
pub(crate) async fn questions_in(
    db: &impl ConnectionTrait,
    category: Option<&str>,
) -> PluginResult<Vec<questions::Model>> {
    let belongs = match category {
        Some(id) => questions::Column::CategoryId.eq(id),
        None => questions::Column::CategoryId.is_null(),
    };
    Ok(questions::Entity::find()
        .filter(belongs)
        .order_by(questions::Column::Place, Order::Asc)
        .order_by(questions::Column::EntryId, Order::Asc)
        .all(db)
        .await?)
}

/// The place below every question of a category. New ones go there, so that they do not
/// push away what most people ask.
pub(crate) async fn bottom(db: &impl ConnectionTrait, category: Option<&str>) -> PluginResult<i32> {
    let last = questions_in(db, category).await?.last().map(|question| question.place);
    Ok(last.map_or(0, |place| place + 1))
}

/// In which place of its category a question is, counted from 1.
pub(crate) async fn place_of(
    db: &impl ConnectionTrait,
    own: &questions::Model,
) -> PluginResult<u64> {
    let all = questions_in(db, own.category_id.as_deref()).await?;
    let above = all.iter().take_while(|question| question.entry_id != own.entry_id).count();
    Ok(above as u64 + 1)
}

/// Every question in the order in which visitors see them.
pub(crate) async fn all_questions(
    db: &impl ConnectionTrait,
    categories: &[question_categories::Model],
) -> PluginResult<Vec<questions::Model>> {
    Ok(in_order(questions::Entity::find().all(db).await?, categories))
}

/// By category, and in it by place. Those without a category come last.
fn in_order(
    mut questions: Vec<questions::Model>,
    categories: &[question_categories::Model],
) -> Vec<questions::Model> {
    let places: HashMap<_, _> = categories.iter().map(|category| &category.id).zip(0..).collect();
    questions.sort_by_cached_key(|own| {
        let category = own.category_id.as_ref().and_then(|id| places.get(id)).copied();
        (category.unwrap_or(places.len()), own.place, own.entry_id.clone())
    });
    questions
}

#[cfg(test)]
mod tests {
    use rstest::rstest;

    use super::*;

    #[rstest]
    #[case::answered("무료입니다", &[])]
    #[case::blank(" ", &["answer"])]
    fn needs_an_answer_for_visitors(#[case] answer: &str, #[case] missing: &[&str]) {
        let fields = QuestionFields {
            answer: RichText::from_plain(answer),
        };
        assert!(fields.validate().is_ok(), "nobody sees it before it is public");
        assert_eq!(fields.missing_text(), missing);
    }

    #[test]
    fn follows_the_order_of_the_categories() {
        let category = |id: &str, place| question_categories::Model {
            id: id.to_string(),
            names: serde_json::json!({}),
            place,
        };
        let question = |id: &str, category: Option<&str>, place| questions::Model {
            entry_id: id.to_string(),
            category_id: category.map(str::to_string),
            place,
            options_edit: 0,
            options_edited_at: None,
            options_edited_by: None,
        };
        let questions = vec![
            question("none", None, -1),
            question("visit-2", Some("visit"), 5),
            question("member", Some("member"), 0),
            question("visit-1", Some("visit"), 2),
        ];
        let sorted = in_order(questions, &[category("visit", 0), category("member", 1)]);
        let ids: Vec<_> = sorted.iter().map(|own| own.entry_id.as_str()).collect();
        assert_eq!(ids, ["visit-1", "visit-2", "member", "none"]);
    }
}
