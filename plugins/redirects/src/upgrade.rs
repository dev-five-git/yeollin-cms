//! Rules of earlier versions, which kept addresses as someone had typed them.

use std::{cmp::Reverse, collections::BTreeMap};

use sea_orm::{ActiveModelTrait, DatabaseConnection, EntityTrait, Set, TransactionTrait};

use crate::{address, models::rule};

pub(crate) async fn initialize(db: DatabaseConnection) -> anyhow::Result<()> {
    vespertide::vespertide_migration!(&db).await?;
    make_readable(&db).await
}

/// Brings every address into the form it is kept in now. Several rules may turn out
/// to be for the same one, and only the one in use stays.
async fn make_readable(db: &DatabaseConnection) -> anyhow::Result<()> {
    let mut rules = BTreeMap::<_, Vec<_>>::new();
    for rule in rule::Entity::find().all(db).await? {
        let source = address::own_path(&rule.source_path);
        let source = source.unwrap_or_else(|| rule.source_path.clone());
        rules.entry(source).or_default().push(rule);
    }

    let transaction = db.begin().await?;
    for (source, mut same) in rules {
        // Browsers ask in ASCII, so a rule with other letters never sent anyone.
        same.sort_by_key(|rule| {
            Reverse((rule.enabled, rule.source_path.is_ascii(), rule.updated_at))
        });
        let mut same = same.into_iter();
        let Some(kept) = same.next() else { continue };
        for other in same {
            tracing::warn!(
                source = other.source_path,
                destination = other.destination_path,
                kept = kept.source_path,
                "Removed a redirect for an address that another one is in use for"
            );
            rule::Entity::delete_by_id(other.id).exec(&transaction).await?;
        }
        let destination = address::readable(&kept.destination_path);
        if kept.source_path != source || kept.destination_path != destination {
            let mut kept: rule::ActiveModel = kept.into();
            kept.source_path = Set(source);
            kept.destination_path = Set(destination);
            kept.update(&transaction).await?;
        }
    }
    transaction.commit().await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use sea_orm::{ActiveModelTrait, Database, IntoActiveModel, QueryOrder};

    use super::*;

    #[tokio::test]
    async fn the_rule_in_use_stays() {
        let db = Database::connect("sqlite::memory:").await.unwrap();
        vespertide::vespertide_migration!(&db).await.unwrap();
        for (number, source, destination, enabled) in [
            // As typed, which never worked, and as copied from the address bar.
            (1, "/공지", "/typed", true),
            (2, "/%EA%B3%B5%EC%A7%80", "/%EC%83%88", true),
            // One of them is off.
            (3, "/%EC%97%AC%EB%A6%84", "/off", false),
            (4, "/여름", "/on", true),
            (5, "/%73ignin", "/hidden", true),
            (6, "/old%20page", "https://example.com/%EA%B3%B5?q=a%20b", true),
            (7, "/plain", "/new", false),
        ] {
            let now = chrono::Utc::now().into();
            rule::Model {
                id: number.to_string(),
                source_path: source.to_string(),
                destination_path: destination.to_string(),
                enabled,
                created_by: "haneul".to_string(),
                created_at: now,
                updated_at: now,
            }
            .into_active_model()
            .reset_all()
            .insert(&db)
            .await
            .unwrap();
        }

        // Every start does it again, and finds nothing more to do.
        for _ in 0..2 {
            make_readable(&db).await.unwrap();
            let left = rule::Entity::find()
                .order_by_asc(rule::Column::Id)
                .all(&db)
                .await
                .unwrap();
            let left: Vec<_> = left
                .iter()
                .map(|rule| (&*rule.id, &*rule.source_path, &*rule.destination_path, rule.enabled))
                .collect();
            assert_eq!(
                left,
                [
                    ("2", "/공지", "/새", true),
                    ("4", "/여름", "/on", true),
                    // The admin has a page there, so it does not apply.
                    ("5", "/signin", "/hidden", true),
                    ("6", "/old%20page", "https://example.com/공?q=a%20b", true),
                    ("7", "/plain", "/new", false),
                ]
            );
        }
    }
}
