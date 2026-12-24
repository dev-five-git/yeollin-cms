//! Where the site shows banners. Sites ask for a position by its slug.

use std::collections::HashMap;

use sea_orm::{
    ActiveModelTrait, ColumnTrait, ConnectionTrait, DbErr, EntityTrait, Order, PaginatorTrait,
    QueryFilter, QueryOrder, QuerySelect, Set,
};
use yeollin_plugin::{
    yeollin_core::{items_in_trash, random_id},
    PluginError, PluginResult,
};

use crate::{
    models::{banners, positions},
    trash::{kind, read_own},
};

/// Positions that a new site has.
pub(crate) async fn make_first(db: &impl ConnectionTrait) -> Result<(), DbErr> {
    if positions::Entity::find().count(db).await? > 0 {
        return Ok(());
    }
    positions::ActiveModel {
        id: Set(random_id()),
        slug: Set("main-top".to_string()),
        name: Set("메인 상단".to_string()),
        place: Set(0),
    }
    .insert(db)
    .await?;
    Ok(())
}

/// In the order of the tabs.
pub(crate) async fn all_positions(
    db: &impl ConnectionTrait,
) -> PluginResult<Vec<positions::Model>> {
    Ok(positions::Entity::find()
        .order_by(positions::Column::Place, Order::Asc)
        .order_by(positions::Column::Id, Order::Asc)
        .all(db)
        .await?)
}

pub(crate) async fn find_position(
    db: &impl ConnectionTrait,
    id: &str,
) -> PluginResult<positions::Model> {
    positions::Entity::find_by_id(id)
        .one(db)
        .await?
        .ok_or_else(|| PluginError::not_found("Position not found").with_code("UNKNOWN_POSITION"))
}

/// The banners of a position in the order in which visitors see them.
pub(crate) async fn banners_in(
    db: &impl ConnectionTrait,
    position: &str,
) -> PluginResult<Vec<banners::Model>> {
    Ok(banners::Entity::find()
        .filter(banners::Column::PositionId.eq(position))
        .order_by(banners::Column::Place, Order::Asc)
        .order_by(banners::Column::EntryId, Order::Asc)
        .all(db)
        .await?)
}

/// The place above every banner of a position.
pub(crate) async fn top(db: &impl ConnectionTrait, position: &str) -> PluginResult<i32> {
    let first = banners_in(db, position).await?.first().map(|banner| banner.place);
    Ok(first.map_or(0, |place| place - 1))
}

/// The place below every banner of a position.
pub(crate) async fn bottom(db: &impl ConnectionTrait, position: &str) -> PluginResult<i32> {
    let last = banners_in(db, position).await?.last().map(|banner| banner.place);
    Ok(last.map_or(0, |place| place + 1))
}

/// How many banners there are, by the ID of the position.
#[derive(Debug, Default)]
pub(crate) struct Counts {
    pub banners: HashMap<String, u64>,
    /// Those in the trash, which would have no place to go back to.
    pub in_trash: HashMap<String, u64>,
}

impl Counts {
    pub async fn load(db: &impl ConnectionTrait) -> PluginResult<Self> {
        let counted: Vec<(String, i64)> = banners::Entity::find()
            .select_only()
            .column(banners::Column::PositionId)
            .column_as(banners::Column::EntryId.count(), "banners")
            .group_by(banners::Column::PositionId)
            .into_tuple()
            .all(db)
            .await?;
        let mut in_trash = HashMap::new();
        for item in items_in_trash(db, &kind()).await? {
            *in_trash.entry(read_own(&item)?.position_id).or_default() += 1;
        }
        Ok(Self {
            banners: counted
                .into_iter()
                .map(|(position, count)| (position, count.unsigned_abs()))
                .collect(),
            in_trash,
        })
    }
}

/// Where something goes that moves one place up or down. Nothing if it cannot.
pub(crate) fn neighbor(place: usize, up: bool, count: usize) -> Option<usize> {
    let to = if up { place.checked_sub(1)? } else { place + 1 };
    (to < count).then_some(to)
}

#[cfg(test)]
mod tests {
    use rstest::rstest;

    use super::neighbor;

    #[rstest]
    #[case(0, true, None)]
    #[case(1, true, Some(0))]
    #[case(1, false, Some(2))]
    #[case(2, false, None)]
    fn moves_by_one(#[case] place: usize, #[case] up: bool, #[case] expected: Option<usize>) {
        assert_eq!(neighbor(place, up, 3), expected);
    }
}
