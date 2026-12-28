use sea_orm::{ConnectOptions, Database, DatabaseConnection, DbErr};

/// Open the database of a site.
///
/// SQLite only marks the place of a deleted row as free, so what was in it stays in the file.
/// Personal data has to be gone for good, so this overwrites it.
pub async fn open_database(url: &str) -> Result<DatabaseConnection, DbErr> {
    let mut options = ConnectOptions::new(url);
    options.map_sqlx_sqlite_opts(|own| own.pragma("secure_delete", "ON"));
    Database::connect(options).await
}

#[cfg(test)]
mod tests {
    use rstest::rstest;
    use sea_orm::ConnectionTrait;

    use super::*;

    #[rstest]
    #[case::ours(true)]
    #[case::left_to_itself(false)]
    #[tokio::test]
    async fn what_is_deleted_is_not_in_the_file_anymore(#[case] is_ours: bool) {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("db.sqlite");
        let url = format!("sqlite://{}?mode=rwc", path.display());
        let db = if is_ours { open_database(&url).await } else { Database::connect(&url).await }.unwrap();
        for own in [
            "CREATE TABLE people (id INTEGER PRIMARY KEY, phone TEXT)",
            "INSERT INTO people (phone) VALUES ('010-1234-5678'), ('stays')",
            "DELETE FROM people WHERE id = 1",
        ] {
            db.execute_unprepared(own).await.unwrap();
        }
        db.close().await.unwrap();

        let file = std::fs::read(&path).unwrap();
        let has = |text: &[u8]| file.windows(text.len()).any(|own| own == text);
        assert!(has(b"stays"));
        assert_eq!(has(b"010-1234-5678"), !is_ours);
    }
}
