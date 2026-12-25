//! A board with everything that belongs to it.

use sea_orm::{
    ActiveModelTrait, ColumnTrait, ConnectionTrait, EntityTrait, IntoActiveModel, Order,
    PaginatorTrait, QueryFilter, QueryOrder,
};
use serde::{Deserialize, Serialize};
use yeollin_plugin::{
    yeollin_core::{numbered_slug, ContentLanguages},
    ContentError, PluginError, PluginResult,
};

use crate::{
    models::{boards, categories, old_slugs},
    names,
};

/// The trash keeps it like this for up to 30 days, so an upgrade may find what the
/// version before it has written. A new column needs a default here.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub(crate) struct Board {
    pub board: boards::Model,
    /// In the order in which people choose them.
    pub categories: Vec<categories::Model>,
    /// The latest first.
    pub old_slugs: Vec<old_slugs::Model>,
}

impl Board {
    /// Every board in the order of the menu.
    pub async fn all(db: &impl ConnectionTrait) -> PluginResult<Vec<Self>> {
        let boards = boards::Entity::find()
            .order_by(boards::Column::Position, Order::Asc)
            .order_by(boards::Column::CreatedAt, Order::Asc)
            .all(db)
            .await?;
        let mut categories = find_categories().all(db).await?;
        let mut old_slugs = find_old_slugs().all(db).await?;
        Ok(boards
            .into_iter()
            .map(|board| Self {
                categories: categories
                    .extract_if(.., |category| category.board_id == board.id)
                    .collect(),
                old_slugs: old_slugs.extract_if(.., |old| old.board_id == board.id).collect(),
                board,
            })
            .collect())
    }

    pub async fn find(db: &impl ConnectionTrait, id: &str) -> PluginResult<Self> {
        let board = boards::Entity::find_by_id(id)
            .one(db)
            .await?
            .ok_or_else(|| PluginError::not_found("Board not found"))?;
        Ok(Self {
            categories: find_categories()
                .filter(categories::Column::BoardId.eq(id))
                .all(db)
                .await?,
            old_slugs: find_old_slugs()
                .filter(old_slugs::Column::BoardId.eq(id))
                .all(db)
                .await?,
            board,
        })
    }

    pub async fn insert(&self, db: &impl ConnectionTrait) -> PluginResult<()> {
        self.board.clone().into_active_model().reset_all().insert(db).await?;
        self.insert_parts(db).await
    }

    /// Write everything as it is now.
    pub async fn update(&self, db: &impl ConnectionTrait) -> PluginResult<()> {
        self.board.clone().into_active_model().reset_all().update(db).await?;
        delete_parts(db, &self.board.id).await?;
        self.insert_parts(db).await
    }

    pub async fn delete(&self, db: &impl ConnectionTrait) -> PluginResult<()> {
        boards::Entity::delete_by_id(&self.board.id).exec(db).await?;
        delete_parts(db, &self.board.id).await
    }

    async fn insert_parts(&self, db: &impl ConnectionTrait) -> PluginResult<()> {
        for category in &self.categories {
            category.clone().into_active_model().reset_all().insert(db).await?;
        }
        for old in &self.old_slugs {
            old.clone().into_active_model().reset_all().insert(db).await?;
        }
        Ok(())
    }

    /// Give it and its categories a name in a language that has become the default one.
    pub fn follow(&mut self, before: &str, after: &str) -> PluginResult<()> {
        let categories = self.categories.iter_mut().map(|category| &mut category.names);
        for stored in std::iter::once(&mut self.board.names).chain(categories) {
            let mut names = names::read(stored)?;
            if names::take_over(&mut names, before, after) {
                *stored = serde_json::to_value(names).map_err(names::unreadable)?;
            }
        }
        Ok(())
    }

    /// The category that someone chose for a post. An empty ID is none.
    pub fn category(&self, id: String) -> PluginResult<Option<String>> {
        if id.is_empty() {
            return Ok(None);
        }
        if self.categories.iter().any(|category| category.id == id) {
            return Ok(Some(id));
        }
        Err(PluginError::bad_request("The board does not have this category")
            .with_code("UNKNOWN_CATEGORY"))
    }

    /// Give it another slug, which nobody else may have.
    pub async fn move_to(
        &mut self,
        db: &impl ConnectionTrait,
        slug: String,
        remember: bool,
        languages: &ContentLanguages,
    ) -> PluginResult<()> {
        if slug == self.board.slug {
            return Ok(());
        }
        ensure_slug_free(db, &slug, &self.board.id, languages).await?;
        self.old_slugs.retain(|old| old.slug != slug);
        let before = std::mem::replace(&mut self.board.slug, slug);
        if remember {
            let old = old_slugs::Model {
                slug: before,
                board_id: self.board.id.clone(),
                created_at: chrono::Utc::now().into(),
            };
            self.old_slugs.insert(0, old);
        }
        Ok(())
    }
}

fn find_categories() -> sea_orm::Select<categories::Entity> {
    categories::Entity::find().order_by(categories::Column::Position, Order::Asc)
}

fn find_old_slugs() -> sea_orm::Select<old_slugs::Entity> {
    old_slugs::Entity::find()
        .order_by(old_slugs::Column::CreatedAt, Order::Desc)
        .order_by(old_slugs::Column::Slug, Order::Asc)
}

async fn delete_parts(db: &impl ConnectionTrait, id: &str) -> PluginResult<()> {
    categories::Entity::delete_many()
        .filter(categories::Column::BoardId.eq(id))
        .exec(db)
        .await?;
    old_slugs::Entity::delete_many()
        .filter(old_slugs::Column::BoardId.eq(id))
        .exec(db)
        .await?;
    Ok(())
}

/// Fails like content does if another board than `id` has the slug, or had it.
pub(crate) async fn ensure_slug_free(
    db: &impl ConnectionTrait,
    slug: &str,
    id: &str,
    languages: &ContentLanguages,
) -> PluginResult<()> {
    let taken = boards::Entity::find()
        .filter(boards::Column::Slug.eq(slug))
        .filter(boards::Column::Id.ne(id))
        .count(db)
        .await?;
    if taken > 0 {
        return Err(ContentError::DuplicateSlug(slug.to_string()).into());
    }
    let Some(old) = old_slugs::Entity::find_by_id(slug)
        .one(db)
        .await?
        .filter(|old| old.board_id != id)
    else {
        return Ok(());
    };
    let owner = Board::find(db, &old.board_id).await?;
    Err(ContentError::OldSlug {
        slug: slug.to_string(),
        title: names::shown(&names::read(&owner.board.names)?, languages).to_string(),
    }
    .into())
}

/// Whether [`ensure_slug_free`] would let someone have it.
pub(crate) async fn is_slug_free(db: &impl ConnectionTrait, slug: &str) -> PluginResult<bool> {
    let now = boards::Entity::find().filter(boards::Column::Slug.eq(slug)).count(db).await?;
    let before = old_slugs::Entity::find_by_id(slug).count(db).await?;
    Ok(now + before == 0)
}

/// The slug with the first number that is free, such as `notice-2`.
pub(crate) async fn suggest_slug(db: &impl ConnectionTrait, slug: &str) -> PluginResult<String> {
    let mut number = 2;
    loop {
        let suggestion = numbered_slug(slug, number);
        if is_slug_free(db, &suggestion).await? {
            return Ok(suggestion);
        }
        number += 1;
    }
}

/// Behind every other board.
pub(crate) async fn last_position(db: &impl ConnectionTrait) -> PluginResult<i32> {
    let last = boards::Entity::find()
        .order_by(boards::Column::Position, Order::Desc)
        .one(db)
        .await?;
    Ok(last.map_or(0, |board| board.position + 1))
}
