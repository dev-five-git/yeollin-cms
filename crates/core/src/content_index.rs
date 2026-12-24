//! The texts of all content in small letters, so that SQLite can look through them.
//!
//! Every row knows which version of a text it has. A search first reads the texts that
//! have changed since, so nothing has to be told about edits, translations, another
//! default language, or the trash, and saving content never waits for this index.
//!
//! A plugin that searches calls [`create`] when the server starts, and [`update`] before
//! each search.

use std::ops::RangeInclusive;

use anyhow::bail;
use sea_orm::{
    sea_query::{Expr, SimpleExpr},
    ConnectionTrait, DatabaseBackend, DatabaseConnection, DbErr, Statement, TransactionTrait,
    Value,
};

use crate::{content_texts, ContentCollections, ContentError};

/// How many letters people have to look for, and the most.
const LETTERS: RangeInclusive<usize> = 2..=200;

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

/// Start with an empty index. The first search fills it. It does no harm if several
/// plugins do so.
///
/// An upgrade may read texts in another way, so what is there does not count.
pub async fn create(db: DatabaseConnection) -> anyhow::Result<()> {
    if db.get_database_backend() != DatabaseBackend::Sqlite {
        bail!("searching content requires SQLite");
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

/// In small letters, one by one, so that a letter is the same wherever it stands.
pub fn lowercase(text: &str) -> String {
    text.chars().flat_map(char::to_lowercase).collect()
}

/// What to look for. Fails if there is too little of it, or too much.
pub fn words_of(text: &str) -> Result<Vec<String>, ContentError> {
    if !LETTERS.contains(&text.trim().chars().count()) {
        return Err(ContentError::Invalid(format!(
            "a search needs {} to {} letters",
            LETTERS.start(),
            LETTERS.end()
        )));
    }
    Ok(text.split_whitespace().map(lowercase).collect())
}

/// Entries that have every one of the [`words_of`] a search in their title or their text
/// in one language, to use in [`ContentQuery`](crate::ContentQuery).
pub fn entry_says(words: &[String], locale: &str) -> SimpleExpr {
    let every = vec!["instr(words, ?) > 0"; words.len()].join(" AND ");
    let found = format!(
        "content_entries.id IN
             (SELECT entry_id FROM search_documents WHERE locale = ? AND {every})"
    );
    let values = std::iter::once(locale).chain(words.iter().map(String::as_str));
    Expr::cust_with_values(found, values.map(Value::from))
}

/// Read what has changed since the last search.
pub async fn update(
    db: &DatabaseConnection,
    collections: &ContentCollections,
    default: &str,
) -> Result<(), ContentError> {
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
        .collect::<Result<Vec<_>, DbErr>>()?;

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
