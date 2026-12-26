//! Where the database has the usernames of administrators.
//!
//! An account that someone deletes is remembered for as long as the activity log may mention
//! it. Then its username is free for others, and whatever still has it would seem to be
//! theirs. So all of it changes to [`FORGOTTEN_ACCOUNT`] in the same moment.

use std::{
    collections::{BTreeSet, HashSet},
    sync::Arc,
};

use sea_orm::{
    sea_query::{Alias, Expr, ExprTrait, Query},
    ColumnTrait, ConnectionTrait, DbBackend, DbErr, EntityName, EntityTrait, FromQueryResult,
    IdenStatic, QueryFilter, QuerySelect, Set, Statement,
};
use serde_json::Value;

use crate::{
    models::{
        content_deletions, content_entries, content_translations, disposals, events, restores,
        trash,
    },
    Event,
};

/// What a username becomes once nobody may know anymore whose it was.
pub const FORGOTTEN_ACCOUNT: &str = "";

/// What people have written into content is theirs, whatever it is called.
const WRITTEN: &str = "fields";

/// Somewhere with the username of an administrator. Plugins list theirs as `accounts`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AccountPlace {
    /// Also under the name of the column in what the trash and the events have.
    Column { table: &'static str, column: &'static str },
    /// Under these names, anywhere in a JSON column.
    Json { table: &'static str, column: &'static str, keys: &'static [&'static str] },
    /// Under names that mean something else in other events.
    Event { name: &'static str, keys: &'static [&'static str] },
}

impl AccountPlace {
    pub fn column<C: ColumnTrait>(column: C) -> Self {
        Self::Column { table: C::EntityName::default().table_name(), column: column.as_str() }
    }

    /// `keys` as the JSON of the column has them.
    pub fn json<C: ColumnTrait>(column: C, keys: &'static [&'static str]) -> Self {
        let table = C::EntityName::default().table_name();
        Self::Json { table, column: column.as_str(), keys }
    }

    /// `keys` of what the event says, which are not named like a column.
    pub fn event<E: Event>(keys: &'static [&'static str]) -> Self {
        Self::Event { name: E::NAME, keys }
    }
}

/// Those of every installed plugin.
#[derive(Clone, Debug)]
pub struct AccountPlaces(Arc<Vec<AccountPlace>>);

impl Default for AccountPlaces {
    fn default() -> Self {
        Self::new(vec![])
    }
}

impl AccountPlaces {
    /// Together with those that every site has.
    pub fn new(plugins: Vec<AccountPlace>) -> Self {
        let own = [
            AccountPlace::column(content_entries::Column::Author),
            AccountPlace::column(content_entries::Column::UpdatedBy),
            AccountPlace::column(content_entries::Column::FirstPublishedBy),
            AccountPlace::column(content_entries::Column::ContentEditedBy),
            AccountPlace::column(content_entries::Column::SlugEditedBy),
            AccountPlace::column(content_entries::Column::MediaEditedBy),
            AccountPlace::column(content_translations::Column::UpdatedBy),
            AccountPlace::column(content_deletions::Column::DeletedBy),
            AccountPlace::column(disposals::Column::Actor),
            AccountPlace::column(events::Column::Actor),
            AccountPlace::column(restores::Column::AskedBy),
            AccountPlace::column(trash::Column::DeletedBy),
        ];
        Self(Arc::new(own.into_iter().chain(plugins).collect()))
    }

    /// Whether a column is one of them.
    pub fn has(&self, table: &str, column: &str) -> bool {
        self.0.iter().any(|place| {
            matches!(place, AccountPlace::Column { table: t, column: c } if *t == table && *c == column)
        })
    }

    /// Forget these usernames everywhere. Others can have them once this is committed.
    pub async fn forget(
        &self,
        db: &impl ConnectionTrait,
        usernames: &[String],
    ) -> Result<(), DbErr> {
        if usernames.is_empty() {
            return Ok(());
        }
        let mut names = HashSet::new();
        for place in self.0.iter() {
            if let AccountPlace::Column { table, column } = *place {
                names.extend([column.to_string(), camel_case(column)]);
                let change = Query::update()
                    .table(Alias::new(table))
                    .value(Alias::new(column), FORGOTTEN_ACCOUNT)
                    .and_where(Expr::col(Alias::new(column)).is_in(usernames))
                    .to_owned();
                db.execute(&change).await?;
            }
        }
        let gone: BTreeSet<&str> = usernames.iter().map(String::as_str).collect();
        for place in self.0.iter() {
            if let AccountPlace::Json { table, column, keys } = *place {
                let names = keys.iter().map(ToString::to_string).collect();
                forget_in_json(db, (table, column), &gone, &names, None).await?;
            }
        }
        // Whatever comes back from the trash is written as it was.
        let trash = (trash::Entity.table_name(), trash::Column::Data.as_str());
        forget_in_json(db, trash, &gone, &names, Some(WRITTEN)).await?;
        self.forget_in_events(db, &gone, &names).await
    }

    /// What happened to someone's work after the account was deleted still says whose it was.
    async fn forget_in_events(
        &self,
        db: &impl ConnectionTrait,
        gone: &BTreeSet<&str>,
        names: &HashSet<String>,
    ) -> Result<(), DbErr> {
        for username in gone {
            let found = events::Entity::find()
                .select_only()
                .columns([events::Column::Id, events::Column::Name, events::Column::Payload])
                .filter(mentions(events::Column::Payload.as_str(), username))
                .into_model::<Said>()
                .all(db)
                .await?;
            for Said { id, name, mut payload } in found {
                let mut names = names.clone();
                for place in self.0.iter() {
                    if let AccountPlace::Event { name: event, keys } = place {
                        if *event == name {
                            names.extend(keys.iter().map(ToString::to_string));
                        }
                    }
                }
                if forget_in(&mut payload, gone, &names, Some(WRITTEN)) {
                    let change = events::ActiveModel { payload: Set(payload), ..Default::default() };
                    events::Entity::update_many()
                        .set(change)
                        .filter(events::Column::Id.eq(id))
                        .exec(db)
                        .await?;
                }
            }
        }
        Ok(())
    }
}

#[derive(FromQueryResult)]
struct Said {
    id: i64,
    name: String,
    payload: Value,
}

/// Forget usernames in the rows of a table that have JSON, apart from what is under `written`.
async fn forget_in_json(
    db: &impl ConnectionTrait,
    (table, column): (&str, &str),
    gone: &BTreeSet<&str>,
    names: &HashSet<String>,
    written: Option<&str>,
) -> Result<(), DbErr> {
    let run = |sql: String, values: Vec<sea_orm::Value>| {
        Statement::from_sql_and_values(DbBackend::Sqlite, sql, values)
    };
    for username in gone {
        let sql = format!(
            r#"SELECT rowid AS "row", "{column}" AS "data" FROM "{table}" WHERE instr("{column}", ?) > 0"#
        );
        for row in db.query_all_raw(run(sql, vec![quoted(username).into()])).await? {
            let mut data: Value = row.try_get("", "data")?;
            if forget_in(&mut data, gone, names, written) {
                let sql = format!(r#"UPDATE "{table}" SET "{column}" = ? WHERE rowid = ?"#);
                let id: i64 = row.try_get("", "row")?;
                db.execute_raw(run(sql, vec![data.into(), id.into()])).await?;
            }
        }
    }
    Ok(())
}

fn quoted(username: &str) -> String {
    Value::from(username).to_string()
}

/// Whether the text of a JSON column has this as a whole string somewhere.
fn mentions(column: &'static str, username: &str) -> Expr {
    Expr::cust_with_values(format!(r#"instr("{column}", ?) > 0"#), [quoted(username)])
}

/// Forget usernames under any of these names, but not in what is `written`. Answers whether
/// there were any.
fn forget_in(
    value: &mut Value,
    gone: &BTreeSet<&str>,
    names: &HashSet<String>,
    written: Option<&str>,
) -> bool {
    let mut any = false;
    match value {
        Value::Array(items) => {
            for item in items {
                any |= forget_in(item, gone, names, written);
            }
        }
        Value::Object(own) => {
            for (name, value) in own.iter_mut().filter(|(name, _)| Some(name.as_str()) != written) {
                any |= match value {
                    Value::String(text) if names.contains(name) && gone.contains(text.as_str()) => {
                        *text = FORGOTTEN_ACCOUNT.to_string();
                        true
                    }
                    _ => forget_in(value, gone, names, written),
                };
            }
        }
        _ => {}
    }
    any
}

/// How answers and events name a column.
fn camel_case(column: &str) -> String {
    let mut parts = column.split('_');
    let first = parts.next().unwrap_or_default().to_string();
    parts.fold(first, |name, part| {
        let (initial, rest) = part.split_at(part.len().min(1));
        name + &initial.to_uppercase() + rest
    })
}
