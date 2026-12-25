//! Kinds of policies, and which of their versions counts.

use sea_orm::{
    ActiveModelTrait, ColumnTrait, ConnectionTrait, DbErr, EntityTrait, Order, QueryFilter,
    QueryOrder, Set,
};
use serde_json::json;
use yeollin_plugin::{
    names::{read, shown},
    yeollin_core::{random_id, ContentLanguages},
    ContentError, PluginError, PluginResult,
};

use crate::models::{kinds, versions};

/// What a new site has.
pub(crate) async fn make_first(db: &impl ConnectionTrait) -> Result<(), DbErr> {
    let first = [
        ("terms", json!({ "en": "Terms of service", "ko": "이용약관" })),
        ("privacy", json!({ "en": "Privacy policy", "ko": "개인정보처리방침" })),
    ];
    for (place, (slug, names)) in (0..).zip(first) {
        kinds::ActiveModel {
            id: Set(random_id()),
            slug: Set(slug.to_string()),
            names: Set(names),
            place: Set(place),
        }
        .insert(db)
        .await?;
    }
    Ok(())
}

/// In the order of the list.
pub(crate) async fn all_kinds(db: &impl ConnectionTrait) -> PluginResult<Vec<kinds::Model>> {
    Ok(kinds::Entity::find()
        .order_by(kinds::Column::Place, Order::Asc)
        .order_by(kinds::Column::Id, Order::Asc)
        .all(db)
        .await?)
}

pub(crate) async fn find_kind(db: &impl ConnectionTrait, id: &str) -> PluginResult<kinds::Model> {
    kinds::Entity::find_by_id(id)
        .one(db)
        .await?
        .ok_or_else(|| PluginError::not_found("Policy not found").with_code("UNKNOWN_KIND"))
}

pub(crate) async fn kind_named(
    db: &impl ConnectionTrait,
    slug: &str,
) -> PluginResult<Option<kinds::Model>> {
    Ok(kinds::Entity::find().filter(kinds::Column::Slug.eq(slug)).one(db).await?)
}

/// Refuse a slug that another kind has.
pub(crate) async fn ensure_slug_free(
    db: &impl ConnectionTrait,
    slug: &str,
    id: &str,
) -> PluginResult<()> {
    match kind_named(db, slug).await? {
        Some(other) if other.id != id => Err(ContentError::DuplicateSlug(slug.to_string()).into()),
        _ => Ok(()),
    }
}

/// Behind every other kind.
pub(crate) async fn last_place(db: &impl ConnectionTrait) -> PluginResult<i32> {
    Ok(all_kinds(db).await?.last().map_or(0, |kind| kind.place + 1))
}

/// What administrators call it.
pub(crate) fn called(kind: &kinds::Model, languages: &ContentLanguages) -> PluginResult<String> {
    Ok(shown(&read(&kind.names)?, languages).to_string())
}

/// The versions of a kind.
#[derive(Clone, Debug, Default)]
pub(crate) struct Versions {
    /// The one that people are writing, or that waits for its day. There is one at most.
    pub next: Option<versions::Model>,
    pub in_force: Option<versions::Model>,
    /// The latest first.
    pub past: Vec<versions::Model>,
}

impl Versions {
    pub async fn load(db: &impl ConnectionTrait, kind: &str) -> PluginResult<Self> {
        let all = versions::Entity::find()
            .filter(versions::Column::KindId.eq(kind))
            .order_by(versions::Column::Number, Order::Desc)
            .all(db)
            .await?;
        Ok(all.into_iter().collect())
    }

    /// Those that nobody can change anymore, the latest first.
    pub fn started(&self) -> impl Iterator<Item = &versions::Model> {
        self.in_force.iter().chain(&self.past)
    }

    /// Of a new version. One that was deleted before its day leaves no gap.
    pub fn next_number(&self) -> i32 {
        self.started().next().map_or(1, |latest| latest.number + 1)
    }
}

impl FromIterator<versions::Model> for Versions {
    fn from_iter<I: IntoIterator<Item = versions::Model>>(all: I) -> Self {
        let mut versions = Self::default();
        for own in all {
            if own.started_at.is_none() {
                versions.next = Some(own);
            } else if own.ended_on.is_none() {
                versions.in_force = Some(own);
            } else {
                versions.past.push(own);
            }
        }
        versions
    }
}
