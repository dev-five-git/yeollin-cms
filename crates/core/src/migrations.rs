//! Framework-owned database migrations.

use std::collections::BTreeMap;

use sea_orm::DatabaseConnection;

/// The table that lists the migrations of the framework, and the latest of them.
pub const CORE_MIGRATIONS: (&str, i64) = ("vespertide_version", 17);

/// Apply all core migrations before plugin initialization.
pub async fn migrate_core(db: &DatabaseConnection) -> anyhow::Result<()> {
    vespertide::vespertide_migration!(db).await?;
    Ok(())
}

/// Backward-compatible name for callers introduced with typed settings.
pub async fn migrate_settings(db: &DatabaseConnection) -> anyhow::Result<()> {
    migrate_core(db).await
}

/// Tables of `found` with later migrations than `known`, so that a newer version of the
/// application has written there. Those of plugins that are not known are another matter.
pub fn newer_migrations<'a>(
    found: &'a BTreeMap<String, i64>,
    known: &BTreeMap<String, i64>,
) -> Vec<&'a str> {
    let is_newer = |(table, version): &(&String, &i64)| {
        known.get(*table).is_some_and(|latest| latest < version)
    };
    found.iter().filter(is_newer).map(|(table, _)| table.as_str()).collect()
}
