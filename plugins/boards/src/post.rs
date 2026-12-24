//! Posts of boards.
//!
//! Their texts are content, so that the languages of the site, the search, and the trash
//! treat them like pages. A table of this plugin has what only posts have.

use std::collections::HashMap;

use sea_orm::{
    sea_query::{Expr, SelectStatement, SimpleExpr},
    ActiveModelTrait, ColumnTrait, ConnectionTrait, DatabaseConnection, DatabaseTransaction,
    EntityTrait, IntoActiveModel, QueryFilter, QuerySelect, QueryTrait, Statement,
};
use serde::{Deserialize, Serialize};
use serde_json::{json, Map, Value};
use vespera::Schema;
use yeollin_plugin::{
    yeollin_core::{
        is_media_reference, ContentEdit, ContentSnapshot, Images, OwnContentState, RichText,
    },
    ContentFields, ContentRecord, ContentRepository, OwnContent, PluginError, PluginResult,
};

use crate::{
    attachments::of_post,
    board::Board,
    models::{attachments, posts},
    visibility::{state, Clock, PostStatus, VISIBLE},
};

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

    fn text(&self) -> Result<Value, serde_json::Error> {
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
    OwnContent::new::<PostFields>(COLLECTION, "Posts", "/boards", state).with_label_ko("게시판 글")
}

pub(crate) fn repository(db: DatabaseConnection, images: Images) -> ContentRepository<PostFields> {
    ContentRepository::new(db, COLLECTION).with_images(images)
}

/// What a post has besides its content.
pub(crate) struct Post {
    pub own: posts::Model,
    pub board: Board,
    pub files: Vec<attachments::Model>,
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
        let files = of_post(db, id).await?;
        Ok((Self { own, board, files }, record))
    }

    /// Whether visitors can see it with this status.
    pub fn is_seen(&self, status: PostStatus) -> bool {
        self.board.board.public && status == PostStatus::Published
    }

    /// The content for events, with what webhooks tell of it. Save the post afterwards.
    pub fn tell(&mut self, content: ContentSnapshot, seen: bool) -> ContentSnapshot {
        ContentSnapshot {
            own: Some(OwnContentState {
                seen_before: std::mem::replace(&mut self.own.seen, seen),
                seen,
                address: address(&self.board.board.slug, self.own.number),
            }),
            ..content
        }
    }

    pub async fn save(&self, db: &impl ConnectionTrait) -> PluginResult<()> {
        self.own.clone().into_active_model().reset_all().update(db).await?;
        Ok(())
    }
}

/// What the public API finds a post by.
pub(crate) fn address(board: &str, number: i32) -> Map<String, Value> {
    let parts = [("board", json!(board)), ("number", json!(number))];
    parts.into_iter().map(|(name, value)| (name.to_string(), value)).collect()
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

/// Selects the IDs of the entries of a board that all conditions apply to.
pub(crate) fn entry_ids(board: &str, only: Vec<SimpleExpr>) -> SelectStatement {
    let of_board = posts::Entity::find()
        .select_only()
        .column(posts::Column::EntryId)
        .filter(posts::Column::BoardId.eq(board));
    only.into_iter().fold(of_board, QueryFilter::filter).into_query()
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
    /// Those that visitors can see.
    pub seen: u64,
    /// By the ID of the category.
    pub categories: HashMap<String, u64>,
}

impl Counts {
    /// By the ID of the board. Those without a post are missing.
    pub async fn load(
        db: &impl ConnectionTrait,
        clock: &Clock,
    ) -> PluginResult<HashMap<String, Self>> {
        let sql = format!(
            "SELECT post.board_id, post.category_id, COUNT(*) AS posts,
                 SUM(COALESCE({VISIBLE}, FALSE)) AS seen
             FROM boards_posts post
             JOIN boards_boards board ON board.id = post.board_id
             JOIN content_entries entry ON entry.id = post.entry_id
             GROUP BY post.board_id, post.category_id"
        );
        let counted = Statement::from_sql_and_values(db.get_database_backend(), sql, clock.values());
        let mut boards: HashMap<String, Self> = HashMap::new();
        for row in db.query_all_raw(counted).await? {
            let number = |name: &str| row.try_get::<i64>("", name).map(i64::unsigned_abs);
            let counts = boards.entry(row.try_get("", "board_id")?).or_default();
            let posts = number("posts")?;
            counts.all += posts;
            counts.seen += number("seen")?;
            if let Some(category) = row.try_get::<Option<String>>("", "category_id")? {
                *counts.categories.entry(category).or_default() += posts;
            }
        }
        Ok(boards)
    }
}
