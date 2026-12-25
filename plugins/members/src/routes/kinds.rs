//! Kinds of members, such as people and organizations. Sites know them by their slugs.

use std::collections::{BTreeSet, HashMap};

use axum::{Extension, Json};
use sea_orm::{
    ColumnTrait, ConnectionTrait, DatabaseConnection, EntityTrait, QueryFilter, QueryOrder,
    QuerySelect, Set,
};
use serde::{Deserialize, Serialize};
use serde_json::json;
use vespera::Schema;
use yeollin_plugin::{
    moved, yeollin_core::random_id, Authorize, CurrentUser, EventBus, PluginError, PluginResult,
    SettingChange,
};

use crate::{
    audit::{KindCreated, KindDeleted, KindRevised, MemberKindChanged},
    models::{accounts, kinds},
    rules::{self, Problem},
};

const MOST_KINDS: usize = 50;
/// As many as a page of the list has.
const MOST_AT_ONCE: usize = 100;

#[derive(Debug, Serialize, Schema)]
#[serde(rename_all = "camelCase")]
pub struct MemberKindSetting {
    pub id: String,
    /// Nobody can change it, because sites know the kind by it.
    pub slug: String,
    /// Only administrators see it.
    pub name: String,
    /// New members are of this one.
    pub is_default: bool,
    /// People who are members now.
    pub members: u64,
    /// Whether someone is of it, also of those who have left and are not erased yet. It cannot
    /// be deleted then.
    pub in_use: bool,
}

#[derive(Debug, Serialize, Schema)]
#[serde(rename_all = "camelCase")]
pub struct MemberKindsResponse {
    pub kinds: Vec<MemberKindSetting>,
}

#[derive(Clone, Debug, Default, Deserialize, Schema)]
#[serde(rename_all = "camelCase")]
pub struct MemberKindInput {
    /// Nothing for a new one.
    pub id: Option<String>,
    /// Only for a new one: small letters, digits, and hyphens.
    pub slug: Option<String>,
    /// One that is there already keeps its name when this is left out, also if someone else has
    /// changed it in the meantime.
    pub name: Option<String>,
    /// The default stays as it is if no kind has this.
    pub is_default: Option<bool>,
}

#[derive(Debug, Deserialize, Schema)]
#[serde(rename_all = "camelCase")]
pub struct SaveMemberKindsRequest {
    /// New kinds, and those that change. Others stay as they are.
    pub kinds: Vec<MemberKindInput>,
    /// Whether `kinds` are in the order that they should have. Those that are not there come
    /// after them. Otherwise the order stays, and new kinds are the last.
    pub ordered: Option<bool>,
    /// IDs.
    pub deleted: Option<Vec<String>>,
}

#[derive(Debug, Deserialize, Schema)]
#[serde(rename_all = "camelCase")]
pub struct ChangeMemberKindRequest {
    /// IDs of 1 to 100 members.
    pub ids: Vec<String>,
    pub kind_id: String,
}

#[derive(Debug, Serialize, Schema)]
#[serde(rename_all = "camelCase")]
pub struct ChangeMemberKindResponse {
    pub changed: usize,
    /// Those who have left, or were of that kind already.
    pub skipped: usize,
}

pub(super) async fn all_kinds(db: &impl ConnectionTrait) -> PluginResult<Vec<kinds::Model>> {
    Ok(kinds::Entity::find()
        .order_by_asc(kinds::Column::Place)
        .order_by_asc(kinds::Column::Id)
        .all(db)
        .await?)
}

/// How many people are of each kind.
async fn counts(
    db: &impl ConnectionTrait,
    only_members: bool,
) -> PluginResult<HashMap<String, i64>> {
    let mut people = accounts::Entity::find()
        .select_only()
        .column(accounts::Column::KindId)
        .column_as(accounts::Column::Id.count(), "people")
        .group_by(accounts::Column::KindId);
    if only_members {
        people = people.filter(accounts::Column::LeftAt.is_null());
    }
    Ok(people.into_tuple::<(String, i64)>().all(db).await?.into_iter().collect())
}

async fn shown(db: &impl ConnectionTrait) -> PluginResult<MemberKindsResponse> {
    let (members, people) = (counts(db, true).await?, counts(db, false).await?);
    let kinds = all_kinds(db).await?.into_iter().map(|own| MemberKindSetting {
        members: members.get(&own.id).copied().unwrap_or_default().unsigned_abs(),
        in_use: people.contains_key(&own.id),
        id: own.id,
        slug: own.slug,
        name: own.name,
        is_default: own.is_default,
    });
    Ok(MemberKindsResponse { kinds: kinds.collect() })
}

fn unknown() -> PluginError {
    PluginError::not_found("Kind not found").with_code("UNKNOWN_KIND")
}

/// What a request makes that adds this kind. One request can add several, and with another
/// slug it is another kind.
fn addition(slug: Option<&str>) -> String {
    let slug = rules::slug(slug.unwrap_or_default()).unwrap_or_default();
    format!("members/kinds/{slug}")
}

/// The whole list as it will be, or everything that is wrong with it by its place in the
/// request, such as `kinds.1.name`.
fn arranged(
    before: Vec<kinds::Model>,
    inputs: Vec<MemberKindInput>,
    ordered: bool,
) -> PluginResult<Vec<kinds::Model>> {
    let mut problems: Vec<(String, Problem)> = vec![];
    let mut after: Vec<kinds::Model> = vec![];
    let chosen = inputs.iter().filter(|own| own.is_default == Some(true)).count();
    for (index, input) in inputs.into_iter().enumerate() {
        let mut note = |field: &str, problem| problems.push((format!("kinds.{index}.{field}"), problem));
        let (id, slug, old_name) = match input.id {
            Some(id) => {
                let own = before.iter().find(|own| own.id == id).ok_or_else(unknown)?;
                (id, own.slug.clone(), Some(own.name.clone()))
            }
            None => {
                let slug = rules::slug(&input.slug.unwrap_or_default());
                let slug = slug.map_err(|problem| note("slug", problem)).unwrap_or_default();
                (random_id(), slug, None)
            }
        };
        let name = rules::name(&input.name.or(old_name).unwrap_or_default());
        let name = name.map_err(|problem| note("name", problem)).unwrap_or_default();
        if after.iter().any(|other| other.id == id) {
            return Err(PluginError::bad_request("A kind is in the list twice"));
        }
        after.push(kinds::Model {
            id,
            slug,
            name,
            place: 0,
            is_default: input.is_default == Some(true),
        });
    }
    let listed: BTreeSet<_> = after.iter().map(|own| own.id.clone()).collect();
    let places: HashMap<_, _> = before.iter().map(|own| (own.id.clone(), own.place)).collect();
    for own in before {
        let was_default = own.is_default && chosen == 0;
        if !listed.contains(&own.id) {
            after.push(kinds::Model { is_default: was_default, ..own });
        } else if let Some(same) = after.iter_mut().find(|same| was_default && same.id == own.id) {
            same.is_default = true;
        }
    }
    // Of two that are the same, the one that comes later in the request is wrong, or the only
    // one that is in it.
    for (index, own) in after.iter().enumerate().take(listed.len()) {
        let others = || after[..index].iter().chain(&after[listed.len()..]);
        let name = own.name.to_lowercase();
        if !name.is_empty() && others().any(|other| other.name.to_lowercase() == name) {
            problems.push((format!("kinds.{index}.name"), Problem::Taken));
        }
        if !own.slug.is_empty() && others().any(|other| other.slug == own.slug) {
            problems.push((format!("kinds.{index}.slug"), Problem::Taken));
        }
    }
    if !problems.is_empty() {
        let all = problems.iter().map(|(field, problem)| (field.as_str(), problem.name()));
        return Err(PluginError::invalid_fields(all));
    }
    if after.iter().filter(|own| own.is_default).count() != 1 {
        return Err(PluginError::bad_request("New members need exactly one kind")
            .with_code("NO_DEFAULT"));
    }
    if after.len() > MOST_KINDS {
        return Err(PluginError::bad_request(format!("There can be {MOST_KINDS} kinds"))
            .with_code("TOO_MANY_KINDS"));
    }
    if !ordered {
        after.sort_by_key(|own| places.get(&own.id).copied().unwrap_or(i32::MAX));
    }
    for (place, own) in (0..).zip(&mut after) {
        own.place = place;
    }
    Ok(after)
}

/// List the kinds with how many people are of each.
#[vespera::route(get, tags = ["members"])]
pub async fn list_member_kinds(
    Extension(db): Extension<DatabaseConnection>,
    Extension(current): Extension<CurrentUser>,
) -> Result<Json<MemberKindsResponse>, PluginError> {
    current.require_role("admin")?;
    Ok(Json(shown(&db).await?))
}

/// Save everything at once: new kinds, other names, the order, and which one is the default.
///
/// What the request leaves out stays, so that nobody undoes what someone else has changed.
#[vespera::route(put, tags = ["members"])]
pub async fn save_member_kinds(
    Extension(events): Extension<EventBus>,
    Extension(current): Extension<CurrentUser>,
    Json(request): Json<SaveMemberKindsRequest>,
) -> Result<Json<MemberKindsResponse>, PluginError> {
    current.require_role("admin")?;
    let deleted: BTreeSet<String> = request.deleted.unwrap_or_default().into_iter().collect();
    let mut transaction = events.begin().await?;
    let db = transaction.connection();
    let all = all_kinds(db).await?;
    let people = counts(db, false).await?;
    if deleted.iter().any(|id| people.contains_key(id)) {
        return Err(PluginError::conflict("There are members of this kind").with_code("KIND_IN_USE"));
    }
    let (gone, before): (Vec<_>, Vec<_>) =
        all.into_iter().partition(|own| deleted.contains(&own.id));
    let mut inputs = request.kinds;
    for input in inputs.iter_mut().filter(|input| input.id.is_none()) {
        // Only the answer got lost when the same request added it.
        let made = transaction.made_before(&addition(input.slug.as_deref()), &current.sub).await?;
        if let Some(made) = made.filter(|made| before.iter().any(|own| own.id == made.record_id)) {
            input.id = Some(made.record_id);
        }
    }
    let after = arranged(before.clone(), inputs, request.ordered.unwrap_or_default())?;

    kinds::Entity::delete_many().filter(kinds::Column::Id.is_in(&deleted)).exec(db).await?;
    let old = |id: &str| before.iter().find(|own| own.id == id);
    // Two kinds may have swapped their names, which the database allows only one at a time.
    for own in after.iter().filter(|own| old(&own.id).is_some_and(|old| old.name != own.name)) {
        kinds::Entity::update_many()
            .set(kinds::ActiveModel { name: Set(own.id.clone()), ..Default::default() })
            .filter(kinds::Column::Id.eq(&own.id))
            .exec(db)
            .await?;
    }
    for own in &after {
        let stored = kinds::ActiveModel {
            id: Set(own.id.clone()),
            slug: Set(own.slug.clone()),
            name: Set(own.name.clone()),
            place: Set(own.place),
            is_default: Set(own.is_default),
        };
        match old(&own.id) {
            Some(old) if old == own => {}
            Some(_) => {
                kinds::Entity::update_many()
                    .set(stored)
                    .filter(kinds::Column::Id.eq(&own.id))
                    .exec(db)
                    .await?;
            }
            None => {
                kinds::Entity::insert(stored).exec_without_returning(db).await?;
                transaction.made(&addition(Some(&own.slug)), &current.sub, &own.id).await?;
            }
        }
    }

    for own in gone {
        let event = KindDeleted { actor: current.sub.clone(), id: own.id, name: own.name };
        transaction.emit(&event).await?;
    }
    for (place, own) in after.iter().enumerate() {
        let (actor, id, name) = (current.sub.clone(), own.id.clone(), own.name.clone());
        let Some(old) = old(&own.id) else {
            transaction.emit(&KindCreated { actor, id, name, slug: own.slug.clone() }).await?;
            continue;
        };
        let mut changes = vec![];
        if old.name != own.name {
            changes.push(SettingChange {
                key: "name".to_string(),
                before: json!(old.name),
                after: json!(own.name),
            });
        }
        if old.is_default != own.is_default {
            changes.push(SettingChange {
                key: "isDefault".to_string(),
                before: json!(old.is_default),
                after: json!(own.is_default),
            });
        }
        // A new kind or a deleted one shifts others, which nobody moved.
        let was = before.iter().filter(|other| other.place < old.place).count();
        let is = after[..place].iter().filter(|other| before.iter().any(|old| old.id == other.id));
        let is = is.count();
        if was != is {
            changes.extend(moved(was, is));
        }
        if !changes.is_empty() {
            transaction.emit(&KindRevised { actor, id, name, changes }).await?;
        }
    }
    let response = shown(transaction.connection()).await?;
    transaction.commit().await?;
    Ok(Json(response))
}

/// Make members of another kind. The activity log has it for each of them.
#[vespera::route(post, path = "/members", tags = ["members"])]
pub async fn change_member_kind(
    Extension(events): Extension<EventBus>,
    Extension(current): Extension<CurrentUser>,
    Json(request): Json<ChangeMemberKindRequest>,
) -> Result<Json<ChangeMemberKindResponse>, PluginError> {
    current.require_staff()?;
    let ids: BTreeSet<String> = request.ids.into_iter().collect();
    if ids.is_empty() || ids.len() > MOST_AT_ONCE {
        return Err(PluginError::bad_request(format!(
            "ids must have 1 to {MOST_AT_ONCE} members"
        )));
    }
    let mut transaction = events.begin().await?;
    let db = transaction.connection();
    let kinds = all_kinds(db).await?;
    let name = |id: &str| kinds.iter().find(|kind| kind.id == id).map(|kind| kind.name.clone());
    let after = name(&request.kind_id).ok_or_else(unknown)?;
    let others = accounts::Entity::find()
        .filter(accounts::Column::Id.is_in(&ids))
        .filter(accounts::Column::LeftAt.is_null())
        .filter(accounts::Column::KindId.ne(&request.kind_id))
        .all(db)
        .await?;
    accounts::Entity::update_many()
        .set(accounts::ActiveModel { kind_id: Set(request.kind_id), ..Default::default() })
        .filter(accounts::Column::Id.is_in(others.iter().map(|member| member.id.as_str())))
        .exec(db)
        .await?;
    for member in &others {
        transaction
            .emit(&MemberKindChanged {
                actor: current.sub.clone(),
                member_id: member.id.clone(),
                changes: vec![SettingChange {
                    key: "kind".to_string(),
                    before: json!(name(&member.kind_id)),
                    after: json!(after),
                }],
            })
            .await?;
    }
    transaction.commit().await?;
    Ok(Json(ChangeMemberKindResponse { changed: others.len(), skipped: ids.len() - others.len() }))
}

#[cfg(test)]
mod tests {
    use rstest::rstest;
    use sea_orm::Database;
    use yeollin_plugin::yeollin_core::{migrate_core, requested_as};

    use super::*;

    fn before() -> Vec<kinds::Model> {
        let own = |id: &str, name: &str, place| kinds::Model {
            id: id.to_string(),
            slug: format!("slug-{id}"),
            name: name.to_string(),
            place,
            is_default: place == 0,
        };
        vec![own("a", "일반", 0), own("b", "기관", 1)]
    }

    fn old(id: &str, name: &str, is_default: Option<bool>) -> MemberKindInput {
        MemberKindInput {
            id: Some(id.to_string()),
            name: Some(name.to_string()),
            is_default,
            slug: None,
        }
    }

    fn new(slug: &str, name: &str) -> MemberKindInput {
        MemberKindInput {
            slug: Some(slug.to_string()),
            name: Some(name.to_string()),
            ..Default::default()
        }
    }

    #[rstest]
    #[case::nothing_new(vec![], &[("일반", "slug-a", true), ("기관", "slug-b", false)])]
    #[case::another_order(vec![old("b", "기관", None), old("a", "일반", None)], &[("기관", "slug-b", false), ("일반", "slug-a", true)])]
    #[case::swapped_names(vec![old("a", "기관", None), old("b", "일반", None)], &[("기관", "slug-a", true), ("일반", "slug-b", false)])]
    #[case::another_default(vec![old("b", "기관", Some(true))], &[("기관", "slug-b", true), ("일반", "slug-a", false)])]
    #[case::a_new_one_before_one_that_someone_else_added(vec![old("a", "일반", Some(true)), new("teacher", "교원")], &[("일반", "slug-a", true), ("교원", "teacher", false), ("기관", "slug-b", false)])]
    fn lists_are_put_together(
        #[case] inputs: Vec<MemberKindInput>,
        #[case] expected: &[(&str, &str, bool)],
    ) {
        let after = arranged(before(), inputs, true).unwrap();
        let own: Vec<_> =
            after.iter().map(|own| (own.name.as_str(), own.slug.as_str(), own.is_default)).collect();
        assert_eq!(own, expected);
        assert!(after.iter().zip(0..).all(|(own, place)| own.place == place));
    }

    #[rstest]
    #[case::the_same_name(vec![new("other", " 기관 ")])]
    #[case::the_same_slug(vec![new("slug-a", "교원")])]
    #[case::no_name(vec![old("a", " ", None)])]
    #[case::a_wrong_slug(vec![new("Teacher", "교원")])]
    #[case::two_defaults(vec![old("a", "일반", Some(true)), old("b", "기관", Some(true))])]
    #[case::someone_deleted_it(vec![old("c", "교원", None)])]
    #[case::twice(vec![old("a", "일반", None), old("a", "기타", None)])]
    fn lists_that_cannot_be(#[case] inputs: Vec<MemberKindInput>) {
        assert!(arranged(before(), inputs, true).is_err());
    }

    #[rstest]
    #[case::as_many_as_there_can_be(MOST_KINDS - 2, true)]
    #[case::one_more(MOST_KINDS - 1, false)]
    fn there_can_be_so_many(#[case] added: usize, #[case] expected: bool) {
        let inputs = (0..added).map(|own| new(&format!("kind-{own}"), &format!("유형 {own}")));
        assert_eq!(arranged(before(), inputs.collect(), false).is_ok(), expected);
    }

    #[test]
    fn what_someone_else_has_changed_stays() {
        let same = |id: &str| MemberKindInput { id: Some(id.to_string()), ..Default::default() };
        let after = arranged(before(), vec![new("teacher", "교원"), same("b"), same("a")], false);
        let after = after.unwrap();
        let names: Vec<_> = after.iter().map(|own| own.name.as_str()).collect();
        assert_eq!(names, ["일반", "기관", "교원"]);
        assert!(after[0].is_default);
    }

    async fn save(events: &EventBus, inputs: Vec<MemberKindInput>) -> Vec<(String, String, bool)> {
        let role = Some("admin".to_string());
        let current = CurrentUser { sub: "kim".to_string(), role, data: None };
        let request = SaveMemberKindsRequest { kinds: inputs, ordered: Some(true), deleted: None };
        let answer = save_member_kinds(Extension(events.clone()), Extension(current), Json(request));
        let number = "0b6f0b1e-7d0c-4f8e-9d5a-2f1c8a7b6e5d".to_string();
        let kinds = requested_as(number, answer).await.unwrap().0.kinds;
        kinds.into_iter().map(|own| (own.name, own.slug, own.is_default)).collect()
    }

    #[tokio::test]
    async fn a_request_that_comes_again_adds_no_other_kind() {
        let db = Database::connect("sqlite::memory:").await.unwrap();
        migrate_core(&db).await.unwrap();
        vespertide::vespertide_migration!(&db).await.unwrap();
        kinds::Entity::delete_many().exec(&db).await.unwrap();
        let there = before().into_iter().map(kinds::ActiveModel::from);
        kinds::Entity::insert_many(there).exec_without_returning(&db).await.unwrap();
        let events = EventBus::new(db, []).unwrap();
        save(&events, vec![old("a", "일반", None), new("teacher", "교원")]).await;
        let chosen = MemberKindInput { is_default: Some(true), ..new("teacher", "선생님") };
        let after = save(&events, vec![chosen, old("a", "일반", None), new("tutor", "강사")]).await;
        let expected = [
            ("선생님", "teacher", true),
            ("일반", "slug-a", false),
            ("강사", "tutor", false),
            ("기관", "slug-b", false),
        ];
        let expected = expected.map(|(name, slug, chosen)| (name.to_string(), slug.to_string(), chosen));
        assert_eq!(after, expected);
    }
}
