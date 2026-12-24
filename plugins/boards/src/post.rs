//! Posts of boards.
//!
//! Their texts are content, so that the languages of the site, the search, and the trash
//! treat them like pages. A table of this plugin has what only posts have.

use std::collections::HashMap;

use sea_orm::{
    sea_query::{Expr, SelectStatement, SimpleExpr},
    ColumnTrait, ConnectionTrait, DatabaseConnection, DatabaseTransaction, EntityTrait,
    QueryFilter, QuerySelect, QueryTrait, Statement,
};
use serde::{Deserialize, Serialize};
use serde_json::json;
use vespera::Schema;
use yeollin_plugin::{
    yeollin_core::{
        is_media_reference, ContentEdit, ContentSnapshot, Images, OwnContentState, RichText,
    },
    ContentFields, ContentRecord, ContentRepository, ContentStatus, OwnContent, PluginError,
    PluginResult,
};

use crate::{board::Board, models::posts};

const COLLECTION: &str = "posts";
const MAX_ALT_LETTERS: usize = 240;

/// What a post says in one language.
#[derive(Clone, Debug, Default, Serialize, Deserialize, Schema)]
#[serde(rename_all = "camelCase")]
pub struct PostFields {
    pub body: RichText,
    /// Shared by every language.
    pub hero_image: Option<String>,
    /// Describes the image to people who cannot see it.
    #[serde(default)]
    pub hero_alt: String,
}

impl ContentFields for PostFields {
    fn validate(&self) -> Result<(), String> {
        if self.hero_alt.chars().count() > MAX_ALT_LETTERS {
            return Err(format!("heroAlt must be at most {MAX_ALT_LETTERS} characters"));
        }
        if self.hero_image.as_deref().is_some_and(|image| !is_media_reference(image)) {
            return Err("heroImage must be a canonical media reference".to_string());
        }
        Ok(())
    }

    fn missing_text(&self) -> Vec<&'static str> {
        self.body.is_empty().then_some("body").into_iter().collect()
    }

    fn missing_media_text(&self) -> Vec<&'static str> {
        let missing = self.hero_image.is_some() && self.hero_alt.trim().is_empty();
        missing.then_some("heroAlt").into_iter().collect()
    }

    fn text(&self) -> Result<serde_json::Value, serde_json::Error> {
        Ok(json!([self.body]))
    }

    fn media(&self) -> Option<&str> {
        self.hero_image.as_deref()
    }

    fn share_media(&mut self, source: &Self) {
        self.hero_image.clone_from(&source.hero_image);
    }

    fn clear_media_text(&mut self) {
        self.hero_alt.clear();
    }
}

pub(crate) fn content() -> OwnContent {
    OwnContent::new::<PostFields>(COLLECTION, "Posts", "/boards").with_label_ko("게시판 글")
}

pub(crate) fn repository(db: DatabaseConnection, images: Images) -> ContentRepository<PostFields> {
    ContentRepository::new(db, COLLECTION).with_images(images)
}

/// What a post has besides its content.
pub(crate) struct Post {
    pub own: posts::Model,
    pub board: Board,
}

impl Post {
    /// A post with its content. Tells who deleted it if it is gone.
    pub async fn open(
        db: &DatabaseTransaction,
        repository: &ContentRepository<PostFields>,
        id: &str,
    ) -> PluginResult<(Self, ContentRecord<PostFields>)> {
        let record = repository.get_in(db, id).await?;
        let own = find(db, id).await?;
        let board = Board::find(db, &own.board_id).await?;
        Ok((Self { own, board }, record))
    }

    /// Whether visitors can see it with this status.
    pub fn seen(&self, status: ContentStatus) -> bool {
        self.board.board.public && status == ContentStatus::Published
    }

    /// The content for events, with what webhooks tell of it.
    pub fn told(&self, content: ContentSnapshot, seen_before: bool, seen: bool) -> ContentSnapshot {
        let address = [
            ("board".to_string(), json!(self.board.board.slug)),
            ("number".to_string(), json!(self.own.number)),
        ];
        ContentSnapshot {
            own: Some(OwnContentState {
                seen_before,
                seen,
                address: address.into_iter().collect(),
            }),
            ..content
        }
    }
}

/// Last edit of what every language shares, apart from the image.
pub(crate) fn options_edit(own: &posts::Model) -> ContentEdit {
    ContentEdit {
        revision: own.options_edit,
        edited_at: own.options_edited_at.map(|time| time.to_rfc3339()),
        edited_by: own.options_edited_by.clone(),
    }
}

pub(crate) async fn find(db: &impl ConnectionTrait, id: &str) -> PluginResult<posts::Model> {
    posts::Entity::find()
        .filter(posts::Column::EntryId.eq(id))
        .one(db)
        .await?
        .ok_or_else(|| PluginError::not_found("Post not found"))
}

/// Selects the IDs of the entries of a board, or only some of them.
pub(crate) fn entry_ids(board: &str, only: Option<SimpleExpr>) -> SelectStatement {
    let mut found = posts::Entity::find()
        .select_only()
        .column(posts::Column::EntryId)
        .filter(posts::Column::BoardId.eq(board));
    if let Some(only) = only {
        found = found.filter(only);
    }
    found.into_query()
}

/// Posts that had one of the categories have none from now on.
pub(crate) async fn forget_categories(
    db: &impl ConnectionTrait,
    board: &str,
    categories: Vec<String>,
) -> PluginResult<()> {
    posts::Entity::update_many()
        .col_expr(posts::Column::CategoryId, Expr::value(Option::<String>::None))
        .filter(posts::Column::BoardId.eq(board))
        .filter(posts::Column::CategoryId.is_in(categories))
        .exec(db)
        .await?;
    Ok(())
}

/// How many posts a board has.
#[derive(Clone, Debug, Default)]
pub(crate) struct Counts {
    pub all: u64,
    pub published: u64,
    /// By the ID of the category.
    pub categories: HashMap<String, u64>,
}

impl Counts {
    /// By the ID of the board. Those without a post are missing.
    pub async fn load(db: &impl ConnectionTrait) -> PluginResult<HashMap<String, Self>> {
        let sql = "SELECT post.board_id, post.category_id, entry.status, COUNT(*) AS posts
             FROM boards_posts post
             JOIN content_entries entry ON entry.id = post.entry_id
             GROUP BY post.board_id, post.category_id, entry.status";
        let mut boards: HashMap<String, Self> = HashMap::new();
        let rows = db
            .query_all_raw(Statement::from_string(db.get_database_backend(), sql))
            .await?;
        for row in rows {
            let counts = boards.entry(row.try_get("", "board_id")?).or_default();
            let posts = row.try_get::<i64>("", "posts")?.unsigned_abs();
            counts.all += posts;
            if row.try_get::<String>("", "status")? == ContentStatus::Published.as_str() {
                counts.published += posts;
            }
            if let Some(category) = row.try_get::<Option<String>>("", "category_id")? {
                *counts.categories.entry(category).or_default() += posts;
            }
        }
        Ok(boards)
    }
}
