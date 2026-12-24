//! The texts of all content in small letters, so that SQLite can look through them.
//!
//! Every row knows which version of a text it has. A search first reads the texts that
//! have changed since, so nothing has to be told about edits, translations, another
//! default language, or the trash, and saving content never waits for this index.

use anyhow::bail;
use sea_orm::{
    ConnectionTrait, DatabaseBackend, DatabaseConnection, Statement, TransactionTrait, Value,
};
use yeollin_plugin::{
    yeollin_core::{content_texts, ContentCollections},
    PluginResult,
};

use crate::excerpt::lowercase;

/// The versions of everything that is written now. The first value is the default
/// language, which the entries hold themselves.
pub const TEXTS: &str = "(
    SELECT id AS entry_id, ? AS locale, content_edit || ' ' || updated_at AS version
    FROM content_entries
    UNION ALL
    SELECT entry_id, locale, content_edit || ' ' || updated_at FROM content_translations
)";

/// Databases limit how many values one statement may name.
const CHUNK: usize = 500;

/// Start with an empty index. The first search fills it.
///
/// An upgrade may read texts in another way, so what is there does not count.
pub async fn create(db: DatabaseConnection) -> anyhow::Result<()> {
    if db.get_database_backend() != DatabaseBackend::Sqlite {
        bail!("the search plugin requires SQLite");
    }
    let transaction = db.begin().await?;
    for statement in [
        // Versions before this one had a full-text index beside it.
        "DROP TABLE IF EXISTS search_documents_fts",
        "DROP TABLE IF EXISTS search_documents",
        "CREATE TABLE search_documents (
            entry_id TEXT NOT NULL,
            locale TEXT NOT NULL,
            version TEXT NOT NULL,
            title TEXT NOT NULL,
            words TEXT NOT NULL,
            PRIMARY KEY (entry_id, locale)
        )",
    ] {
        transaction.execute_unprepared(statement).await?;
    }
    transaction.commit().await?;
    Ok(())
}

pub fn statement(sql: String, values: Vec<Value>) -> Statement {
    Statement::from_sql_and_values(DatabaseBackend::Sqlite, sql, values)
}

/// One `?` for each value.
pub fn places(count: usize) -> String {
    vec!["?"; count].join(", ")
}

/// Read what has changed since the last search.
pub async fn catch_up(
    db: &DatabaseConnection,
    collections: &ContentCollections,
    default: &str,
) -> PluginResult<()> {
    // Entries of a plugin that is not there anymore cannot be read.
    let names: Vec<Value> = collections.iter().map(|shape| shape.name.into()).collect();
    let changed = format!(
        "SELECT text.entry_id, text.locale, text.version
         FROM {TEXTS} text
         JOIN content_entries entry ON entry.id = text.entry_id
         LEFT JOIN search_documents known
             ON known.entry_id = text.entry_id AND known.locale = text.locale
         WHERE known.version IS NOT text.version AND entry.collection IN ({})
         ORDER BY text.entry_id",
        places(names.len()),
    );
    let values = std::iter::once(default.into()).chain(names).collect();
    // Read before the texts: if someone saves in between, the next search sees that
    // this version is not the latest one.
    let changed = db
        .query_all_raw(statement(changed, values))
        .await?
        .into_iter()
        .map(|row| {
            Ok((
                row.try_get::<String>("", "entry_id")?,
                row.try_get::<String>("", "locale")?,
                row.try_get::<String>("", "version")?,
            ))
        })
        .collect::<Result<Vec<_>, sea_orm::DbErr>>()?;

    for some in changed.chunks(CHUNK) {
        let mut ids: Vec<_> = some.iter().map(|(id, ..)| id.clone()).collect();
        ids.dedup();
        let texts = content_texts(db, collections, &ids).await?;
        let transaction = db.begin().await?;
        for (id, locale, version) in some {
            let Some(text) = texts.iter().find(|text| text.entry_id == *id && text.locale == *locale)
            else {
                continue;
            };
            let title = lowercase(&text.title);
            let words = format!("{title}\n{}", lowercase(&text.words));
            let row = [id, locale, version, &title, &words].map(|value| value.as_str().into());
            transaction
                .execute_raw(statement(
                    "INSERT OR REPLACE INTO search_documents VALUES (?, ?, ?, ?, ?)".to_string(),
                    row.into(),
                ))
                .await?;
        }
        transaction.commit().await?;
    }

    let gone = format!(
        "FROM search_documents WHERE (entry_id, locale) NOT IN (SELECT entry_id, locale FROM {TEXTS})"
    );
    let any = statement(format!("SELECT 1 {gone} LIMIT 1"), vec![default.into()]);
    if db.query_one_raw(any).await?.is_some() {
        db.execute_raw(statement(format!("DELETE {gone}"), vec![default.into()])).await?;
    }
    Ok(())
}
