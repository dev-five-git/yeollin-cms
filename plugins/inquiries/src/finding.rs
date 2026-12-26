//! Inquiries as administrators look for them.

use std::collections::{BTreeMap, HashSet};

use chrono::NaiveDate;
use sea_orm::{
    sea_query::Expr, ColumnTrait, Condition, ConnectionTrait, DatabaseConnection, EntityTrait,
    QueryFilter, QueryOrder, Select,
};
use serde::{Deserialize, Serialize};
use site::Clock;
use vespera::Schema;
use yeollin_plugin::{masked_name, PluginError, PluginResult};

use crate::{
    models::{entries, replies},
    state::{InquiryState, ReplyState},
};

const MAX_SEARCH_CHARS: usize = 100;

/// What is looked for. What is left out does not matter.
#[derive(Clone, Debug, Default, Deserialize, Schema)]
#[serde(rename_all = "camelCase")]
pub struct InquiryConditions {
    /// Part of the title, the name, or the email.
    pub search: Option<String>,
    pub state: Option<InquiryState>,
    /// Username of whoever looks after it.
    pub assignee: Option<String>,
    /// Only those that nobody looks after, instead of `assignee`.
    pub unassigned: Option<bool>,
    /// ID of the member who asked, while signed in.
    pub member_id: Option<String>,
    /// First day on which they came in.
    pub from: Option<NaiveDate>,
    /// Last day on which they came in.
    pub to: Option<NaiveDate>,
}

fn has(text: &str) -> Condition {
    let text = text.to_lowercase();
    let found = r#"(INSTR(LOWER("inquiries_entries"."title"), ?) > 0 OR INSTR(LOWER("inquiries_entries"."name"), ?) > 0 OR INSTR(LOWER("inquiries_entries"."email"), ?) > 0)"#;
    Condition::all().add(Expr::cust_with_values(found, [text.clone(), text.clone(), text]))
}

impl InquiryConditions {
    pub(crate) fn is_search(&self) -> bool {
        self.search.as_deref().is_some_and(|text| !text.trim().is_empty())
    }

    /// The latest first.
    pub(crate) fn find(&self, clock: &Clock) -> PluginResult<Select<entries::Entity>> {
        let text = self.search.as_deref().unwrap_or_default().trim();
        if text.chars().count() > MAX_SEARCH_CHARS {
            return Err(PluginError::bad_request("The search text has at most 100 characters"));
        }
        let after = self.to.map(|day| day.succ_opt().unwrap_or(day));
        let nobody = self.unassigned == Some(true);
        let somebody = self.assignee.as_deref().filter(|_| !nobody);
        let conditions = Condition::all()
            .add_option((!text.is_empty()).then(|| has(text)))
            .add_option(self.state.map(|state| entries::Column::State.eq(state.name())))
            .add_option(somebody.map(|own| entries::Column::Assignee.eq(own)))
            .add_option(nobody.then(|| entries::Column::Assignee.is_null()))
            .add_option(self.member_id.as_deref().map(|own| entries::Column::MemberId.eq(own)))
            .add_option(self.from.map(|day| entries::Column::CreatedAt.gte(clock.start_of(day))))
            .add_option(after.map(|day| entries::Column::CreatedAt.lt(clock.start_of(day))));
        Ok(entries::Entity::find().filter(conditions).order_by_desc(entries::Column::Number))
    }
}

/// An inquiry in a list. Whoever wants to know more opens it, which is on record.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Schema)]
#[serde(rename_all = "camelCase")]
pub struct InquiryRow {
    pub id: String,
    pub number: i32,
    pub title: String,
    /// Without its middle.
    pub name: String,
    pub state: InquiryState,
    /// Whether the mail with the last answer could not be sent, and someone has to do something
    /// about it. Not once an administrator has ended the inquiry without that.
    pub mail_failed: bool,
    /// Username. Empty if the account is long gone.
    pub assignee: Option<String>,
    pub created_at: String,
}

pub(crate) async fn rows(
    db: &impl ConnectionTrait,
    found: Vec<entries::Model>,
) -> PluginResult<Vec<InquiryRow>> {
    let ids = found.iter().map(|own| own.id.as_str());
    let answers = replies::Entity::find()
        .filter(replies::Column::EntryId.is_in(ids))
        .order_by_asc(replies::Column::CreatedAt)
        .order_by_asc(replies::Column::Id)
        .all(db)
        .await?;
    // The last one of each stays.
    let last: BTreeMap<String, String> =
        answers.into_iter().map(|own| (own.entry_id, own.state)).collect();
    let failed: HashSet<&str> = last
        .iter()
        .filter(|(_, state)| *state == ReplyState::Failed.name())
        .map(|(id, _)| id.as_str())
        .collect();
    Ok(found
        .iter()
        .map(|own| InquiryRow {
            id: own.id.clone(),
            number: own.number,
            title: own.title.clone(),
            name: masked_name(&own.name),
            state: InquiryState::of(own),
            mail_failed: InquiryState::of(own) != InquiryState::Done
                && failed.contains(own.id.as_str()),
            assignee: own.assignee.clone(),
            created_at: own.created_at.to_rfc3339(),
        })
        .collect())
}

/// Names of administrators, by their usernames. Those without a name are left out.
pub(crate) async fn names_of(db: &DatabaseConnection) -> PluginResult<BTreeMap<String, String>> {
    let people = auth::people(db).await?;
    Ok(people.into_iter().filter_map(|person| Some((person.username, person.name?))).collect())
}
