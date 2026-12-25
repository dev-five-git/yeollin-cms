//! Tables whose rows have a name in each language of the site.
//!
//! The default language always has a name. When another one becomes the default, rows
//! without a name in it take over the one they had, in the transaction that saves the
//! setting.

use std::sync::Arc;

use sea_orm::{ConnectionTrait, DbBackend, EntityTrait, Statement};
use serde_json::Value;

use crate::{
    names::{read, take_over, unreadable, Names},
    PluginResult,
};

/// A table with a text column `id` and a JSON column `names`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NameTable(&'static str);

impl NameTable {
    pub fn of<E: EntityTrait>() -> Self {
        Self(E::default().table_name())
    }

    /// Rows without a name in a language, by their ID.
    async fn without(
        &self,
        db: &impl ConnectionTrait,
        code: &str,
    ) -> PluginResult<Vec<(String, Names)>> {
        let all = format!(r#"SELECT "id", "names" FROM "{}""#, self.0);
        let mut found = vec![];
        for row in db
            .query_all_raw(Statement::from_string(DbBackend::Sqlite, all))
            .await?
        {
            let names = read(&row.try_get::<Value>("", "names")?)?;
            if !names.contains_key(code) {
                found.push((row.try_get("", "id")?, names));
            }
        }
        Ok(found)
    }

    async fn store(&self, db: &impl ConnectionTrait, id: String, names: Names) -> PluginResult<()> {
        let names = serde_json::to_value(names).map_err(unreadable)?;
        let sql = format!(r#"UPDATE "{}" SET "names" = ? WHERE "id" = ?"#, self.0);
        let values: [sea_orm::Value; 2] = [names.into(), id.into()];
        db.execute_raw(Statement::from_sql_and_values(
            DbBackend::Sqlite,
            sql,
            values,
        ))
        .await?;
        Ok(())
    }
}

/// Those of every installed plugin.
#[derive(Clone, Debug, Default)]
pub struct NameTables(Arc<Vec<NameTable>>);

impl NameTables {
    pub fn new(tables: Vec<NameTable>) -> Self {
        Self(Arc::new(tables))
    }

    /// Whether anything has no name in a language.
    pub async fn lack(&self, db: &impl ConnectionTrait, code: &str) -> PluginResult<bool> {
        for table in self.0.iter() {
            if !table.without(db, code).await?.is_empty() {
                return Ok(true);
            }
        }
        Ok(false)
    }

    /// Give everything a name in the language that becomes the default one.
    pub async fn follow(
        &self,
        db: &impl ConnectionTrait,
        before: &str,
        after: &str,
    ) -> PluginResult<()> {
        for table in self.0.iter() {
            for (id, mut names) in table.without(db, after).await? {
                if take_over(&mut names, before, after) {
                    table.store(db, id, names).await?;
                }
            }
        }
        Ok(())
    }
}
