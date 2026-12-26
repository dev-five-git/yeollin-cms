//! What members agree to, and when they are asked again.
//!
//! Policies belong to the plugin of that name, which does not know of members. Here is what
//! people are asked about each, and what they said. Every answer is a row of its own, so
//! that nobody has to guess later what someone agreed to and when.

use std::collections::{HashMap, HashSet};

use chrono::Utc;
use policies::{policy_outlines, VersionOutline};
use sea_orm::{
    sea_query::{OnConflict, Query},
    ActiveModelTrait, ActiveValue::NotSet, ColumnTrait, ConnectionTrait, DatabaseConnection,
    EntityTrait, IntoActiveModel, PaginatorTrait, QueryFilter, QueryOrder, QuerySelect, Set,
    TransactionTrait,
};
use serde::{Deserialize, Serialize};
use vespera::Schema;
use yeollin_plugin::{
    names::Names,
    yeollin_core::{Images, Previous},
    EventBus, JobContext, PluginResult,
};

use crate::{
    models::{accounts, consents, documents, quiet_versions},
    rules::Problem,
};

/// What people are asked about a kind of policy.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Schema)]
#[serde(rename_all = "camelCase")]
pub enum Asks {
    /// They only have to know of it, such as a privacy policy.
    Nothing,
    /// Nobody is a member without agreeing.
    Required,
    /// They can refuse, and take it back later.
    Optional,
}

impl Asks {
    pub(crate) const fn name(self) -> &'static str {
        match self {
            Self::Nothing => "nothing",
            Self::Required => "required",
            Self::Optional => "optional",
        }
    }

    fn named(name: &str) -> Self {
        match name {
            "required" => Self::Required,
            "optional" => Self::Optional,
            _ => Self::Nothing,
        }
    }

    /// Before an administrator says something else.
    fn at_first(slug: &str) -> Self {
        if slug == "terms" {
            Self::Required
        } else {
            Self::Nothing
        }
    }
}

const AGREED: &str = "agreed";
const REFUSED: &str = "refused";
const WITHDRAWN: &str = "withdrawn";

/// A kind of policy, as members have to do with it.
#[derive(Clone, Debug)]
pub(crate) struct Document {
    pub kind_id: String,
    pub slug: String,
    pub names: Names,
    pub asks: Asks,
    /// The version that has not taken effect yet.
    pub next: Option<VersionOutline>,
    /// Those that have, the one in force first.
    pub started: Vec<VersionOutline>,
    /// Whoever agreed to this version, or to a later one, does not have to again.
    pub enough: i32,
}

impl Document {
    /// Nothing before a version is in force. Nobody is asked then.
    pub(crate) fn current(&self) -> Option<&VersionOutline> {
        self.started.first()
    }
}

/// The version that everyone has to have agreed to: the latest that asks again. The first
/// one always does. Versions come with the latest first.
fn enough(versions: &[VersionOutline], quiet: &HashSet<String>) -> i32 {
    let asks = versions.iter().find(|own| !quiet.contains(&own.id));
    asks.or(versions.last()).map_or(0, |own| own.number)
}

/// Every kind of policy, in the order of their list.
pub(crate) async fn all_documents(
    db: &DatabaseConnection,
    events: &EventBus,
    images: Images,
) -> PluginResult<Vec<Document>> {
    let asks: HashMap<String, Asks> = documents::Entity::find()
        .all(db)
        .await?
        .into_iter()
        .map(|own| (own.kind_id, Asks::named(&own.asks)))
        .collect();
    let quiet = quiet_versions::Entity::find().all(db).await?;
    let quiet: HashSet<String> = quiet.into_iter().map(|own| own.version_id).collect();
    let policies = policy_outlines(db, events, images).await?;
    Ok(policies
        .into_iter()
        .map(|policy| Document {
            asks: asks
                .get(&policy.kind_id)
                .copied()
                .unwrap_or_else(|| Asks::at_first(&policy.slug)),
            enough: enough(&policy.started, &quiet),
            next: policy.next,
            started: policy.started,
            kind_id: policy.kind_id,
            slug: policy.slug,
            names: policy.names,
        })
        .collect())
}

/// What someone says about a document.
#[derive(Clone, Debug, Deserialize, Schema)]
#[serde(rename_all = "camelCase")]
pub struct Answer {
    /// Slug of the policy.
    pub slug: String,
    /// The version that the person saw.
    pub version: i32,
    pub agreed: bool,
}

/// The last thing that someone said about each kind, and the latest version agreed to.
#[derive(Clone, Debug, Default)]
pub(crate) struct Said {
    latest: HashMap<String, consents::Model>,
    agreed_to: HashMap<String, i32>,
}

impl Said {
    pub(crate) async fn by(db: &impl ConnectionTrait, member_id: &str) -> PluginResult<Self> {
        let mut said = Self::default();
        let rows = consents::Entity::find()
            .filter(consents::Column::MemberId.eq(member_id))
            .order_by_asc(consents::Column::Id)
            .all(db)
            .await?;
        for row in rows {
            if row.decision == AGREED {
                let best = said.agreed_to.entry(row.kind_id.clone()).or_default();
                *best = row.number.max(*best);
            }
            said.latest.insert(row.kind_id.clone(), row);
        }
        Ok(said)
    }

    pub(crate) fn about(&self, document: &Document) -> Option<&consents::Model> {
        self.latest.get(&document.kind_id)
    }

    /// Whether the person has to agree before going on.
    pub(crate) fn lacks(&self, document: &Document) -> bool {
        document.asks == Asks::Required
            && document.current().is_some()
            && self.agreed_to.get(&document.kind_id).is_none_or(|own| *own < document.enough)
    }
}

/// A row that will be stored.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Decision {
    kind_id: String,
    version_id: String,
    number: i32,
    decision: &'static str,
}

/// What to store of the answers. Refuses them all if someone answered about a version that
/// is not in force, or joins without agreeing to what is required.
///
/// Members can always take back what they agreed to freely, also while they are asked for
/// something else.
pub(crate) fn decide(
    documents: &[Document],
    said: &Said,
    answers: &[Answer],
    joins: bool,
) -> Result<Vec<Decision>, Problem> {
    let mut decisions = vec![];
    for answer in answers {
        let document = documents
            .iter()
            .find(|own| own.slug == answer.slug && own.asks != Asks::Nothing)
            .ok_or(Problem::Outdated)?;
        let current = document
            .current()
            .filter(|current| current.number == answer.version)
            .ok_or(Problem::Outdated)?;
        let agreed_before = said.about(document).is_some_and(|own| own.decision == AGREED);
        let decision = match (answer.agreed, document.asks) {
            (true, _) => AGREED,
            (false, Asks::Required) => return Err(Problem::Missing),
            (false, _) if agreed_before => WITHDRAWN,
            (false, _) => REFUSED,
        };
        decisions.push(Decision {
            kind_id: document.kind_id.clone(),
            version_id: current.id.clone(),
            number: current.number,
            decision,
        });
    }
    let agrees = |document: &Document| {
        decisions.iter().any(|own| own.kind_id == document.kind_id && own.decision == AGREED)
    };
    if joins && documents.iter().any(|document| said.lacks(document) && !agrees(document)) {
        return Err(Problem::Missing);
    }
    Ok(decisions)
}

pub(crate) async fn store(
    db: &impl ConnectionTrait,
    member_id: &str,
    decisions: Vec<Decision>,
) -> PluginResult<()> {
    let now = Utc::now().fixed_offset();
    for own in decisions {
        consents::Entity::insert(consents::ActiveModel {
            member_id: Set(member_id.to_string()),
            kind_id: Set(own.kind_id),
            version_id: Set(own.version_id),
            number: Set(own.number),
            decision: Set(own.decision.to_string()),
            decided_at: Set(now),
            ..Default::default()
        })
        .exec_without_returning(db)
        .await?;
    }
    Ok(())
}

/// A backup brings back consent that members have withdrawn since. Whoever agreed again after that
/// has it already. What people have agreed to since stays behind, as they can do that again.
pub(crate) async fn carry_over(context: JobContext, previous: Previous) -> anyhow::Result<()> {
    let said = consents::Entity::find()
        .filter(consents::Column::DecidedAt.gte(previous.since))
        .order_by_asc(consents::Column::Id)
        .all(&previous.db)
        .await?;
    let mut latest = HashMap::new();
    for row in said {
        latest.insert((row.member_id.clone(), row.kind_id.clone()), row);
    }
    let mut withdrawn: Vec<_> =
        latest.into_values().filter(|row| row.decision == WITHDRAWN).collect();
    withdrawn.sort_by_key(|row| row.id);
    let transaction = context.db.begin().await?;
    for row in withdrawn {
        let is_member = accounts::Entity::find_by_id(&row.member_id).count(&transaction).await? > 0;
        let own = consents::Entity::find()
            .filter(consents::Column::MemberId.eq(&row.member_id))
            .filter(consents::Column::KindId.eq(&row.kind_id))
            .order_by_desc(consents::Column::Id)
            .one(&transaction)
            .await?;
        // The server may have begun with this before.
        let is_there = own.is_some_and(|own| {
            own.decision == WITHDRAWN && own.decided_at == row.decided_at
        });
        if is_member && !is_there {
            let mut row = row.into_active_model().reset_all();
            row.id = NotSet;
            consents::Entity::insert(row).exec_without_returning(&transaction).await?;
        }
    }
    Ok(transaction.commit().await?)
}

/// How many are members now.
pub(crate) async fn count_members(db: &impl ConnectionTrait) -> PluginResult<u64> {
    Ok(accounts::Entity::find().filter(accounts::Column::LeftAt.is_null()).count(db).await?)
}

/// How many members have agreed to this kind of policy, whichever version it was.
pub(crate) async fn count_agreed(
    db: &impl ConnectionTrait,
    kind_id: &str,
) -> PluginResult<u64> {
    let members = Query::select()
        .column(accounts::Column::Id)
        .from(accounts::Entity)
        .and_where(accounts::Column::LeftAt.is_null())
        .to_owned();
    Ok(consents::Entity::find()
        .select_only()
        .column(consents::Column::MemberId)
        .distinct()
        .filter(consents::Column::KindId.eq(kind_id))
        .filter(consents::Column::Decision.eq(AGREED))
        .filter(consents::Column::MemberId.in_subquery(members))
        .count(db)
        .await?)
}

/// Whether anyone has answered about this kind. Nobody can change what is asked then: it
/// would no longer be what people said yes or no to.
pub(crate) async fn is_answered(db: &impl ConnectionTrait, kind_id: &str) -> PluginResult<bool> {
    let own = consents::Column::KindId.eq(kind_id);
    Ok(consents::Entity::find().filter(own).one(db).await?.is_some())
}

pub(crate) async fn set_asks(
    db: &impl ConnectionTrait,
    kind_id: &str,
    asks: Asks,
) -> PluginResult<()> {
    let mut again = OnConflict::column(documents::Column::KindId);
    again.update_column(documents::Column::Asks);
    documents::Entity::insert(documents::ActiveModel {
        kind_id: Set(kind_id.to_string()),
        asks: Set(asks.name().to_string()),
    })
    .on_conflict(again)
    .exec_without_returning(db)
    .await?;
    Ok(())
}

pub(crate) async fn asks_again(
    db: &impl ConnectionTrait,
    version_id: &str,
) -> PluginResult<bool> {
    Ok(quiet_versions::Entity::find_by_id(version_id).one(db).await?.is_none())
}

pub(crate) async fn set_asks_again(
    db: &impl ConnectionTrait,
    version_id: &str,
    again: bool,
) -> PluginResult<()> {
    if again {
        quiet_versions::Entity::delete_by_id(version_id).exec(db).await?;
        return Ok(());
    }
    let mut same = OnConflict::column(quiet_versions::Column::VersionId);
    same.do_nothing();
    quiet_versions::Entity::insert(quiet_versions::ActiveModel {
        version_id: Set(version_id.to_string()),
    })
    .on_conflict(same)
    .exec_without_returning(db)
    .await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use rstest::rstest;

    use super::*;

    fn versions(numbers: &[i32]) -> Vec<VersionOutline> {
        let own = |number: &i32| VersionOutline { id: format!("v{number}"), number: *number };
        numbers.iter().map(own).collect()
    }

    #[rstest]
    #[case::nothing_in_force(&[], &[], 0)]
    #[case::the_first(&[1], &[], 1)]
    #[case::the_first_always_asks(&[1], &["v1"], 1)]
    #[case::asks_again(&[3, 2, 1], &[], 3)]
    #[case::only_a_typo(&[3, 2, 1], &["v3"], 2)]
    #[case::only_typos(&[3, 2, 1], &["v3", "v2"], 1)]
    #[case::one_that_was_deleted(&[3, 2, 1], &["old-v3"], 3)]
    fn the_version_that_is_enough(
        #[case] numbers: &[i32],
        #[case] quiet: &[&str],
        #[case] expected: i32,
    ) {
        let quiet = quiet.iter().map(ToString::to_string).collect();
        assert_eq!(enough(&versions(numbers), &quiet), expected);
    }

    fn document(slug: &str, asks: Asks, number: i32) -> Document {
        Document {
            kind_id: format!("kind-{slug}"),
            slug: slug.to_string(),
            names: Names::new(),
            asks,
            next: None,
            started: versions(&[number]),
            enough: number,
        }
    }

    fn said(rows: &[(&str, i32, &str)]) -> Said {
        let mut said = Said::default();
        for (slug, number, decision) in rows {
            let kind_id = format!("kind-{slug}");
            if *decision == AGREED {
                said.agreed_to.insert(kind_id.clone(), *number);
            }
            said.latest.insert(kind_id.clone(), consents::Model {
                id: 1,
                member_id: "one".to_string(),
                kind_id,
                version_id: format!("v{number}"),
                number: *number,
                decision: decision.to_string(),
                decided_at: Utc::now().into(),
            });
        }
        said
    }

    #[rstest]
    #[case::the_terms(&[], &[("terms", 2, true)], Ok(vec![("terms", AGREED)]))]
    #[case::with_the_news(&[], &[("terms", 2, true), ("news", 1, true)], Ok(vec![("terms", AGREED), ("news", AGREED)]))]
    #[case::without_the_news(&[], &[("terms", 2, true), ("news", 1, false)], Ok(vec![("terms", AGREED), ("news", REFUSED)]))]
    #[case::saying_nothing(&[], &[], Err(Problem::Missing))]
    #[case::refusing_the_terms(&[], &[("terms", 2, false)], Err(Problem::Missing))]
    #[case::reading_an_old_version(&[], &[("terms", 1, true)], Err(Problem::Outdated))]
    #[case::about_something_unknown(&[], &[("terms", 2, true), ("rules", 1, true)], Err(Problem::Outdated))]
    #[case::about_what_is_not_asked(&[], &[("terms", 2, true), ("privacy", 1, true)], Err(Problem::Outdated))]
    #[case::taking_the_news_back(&[("terms", 2, AGREED), ("news", 1, AGREED)], &[("news", 1, false)], Ok(vec![("news", WITHDRAWN)]))]
    #[case::refusing_the_news_again(&[("terms", 2, AGREED), ("news", 1, REFUSED)], &[("news", 1, false)], Ok(vec![("news", REFUSED)]))]
    #[case::agreeing_once_more(&[("terms", 1, AGREED)], &[("terms", 2, true)], Ok(vec![("terms", AGREED)]))]
    #[case::news_before_the_new_terms(&[("terms", 1, AGREED)], &[("news", 1, true)], Ok(vec![("news", AGREED)]))]
    fn answers(
        #[case] before: &[(&str, i32, &str)],
        #[case] given: &[(&str, i32, bool)],
        #[case] expected: Result<Vec<(&str, &'static str)>, Problem>,
    ) {
        let documents = [
            document("terms", Asks::Required, 2),
            document("news", Asks::Optional, 1),
            document("privacy", Asks::Nothing, 1),
        ];
        let given: Vec<_> = given
            .iter()
            .map(|(slug, version, agreed)| Answer {
                slug: slug.to_string(),
                version: *version,
                agreed: *agreed,
            })
            .collect();
        let joins = before.is_empty();
        let found = decide(&documents, &said(before), &given, joins).map(|own| {
            own.into_iter().map(|own| (own.kind_id, own.decision)).collect::<Vec<_>>()
        });
        let expected = expected.map(|own| {
            own.into_iter()
                .map(|(slug, decision)| (format!("kind-{slug}"), decision))
                .collect::<Vec<_>>()
        });
        assert_eq!(found, expected);
    }
}
