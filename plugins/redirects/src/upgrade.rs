//! Rules of earlier versions, which kept addresses as someone had typed them.

use std::{
    cmp::Reverse,
    collections::{BTreeMap, BTreeSet},
};

use sea_orm::{ActiveModelTrait, DatabaseConnection, EntityTrait, Set, TransactionTrait};

use crate::{address, models::rule};

pub(crate) async fn initialize(db: DatabaseConnection) -> anyhow::Result<()> {
    vespertide::vespertide_migration!(&db).await?;
    make_readable(&db).await
}

/// Brings every address into the form it is kept in now. Several rules may turn out
/// to be for the same one, and only the one in use stays. Rules that begin to work
/// must not send visitors around in circles, so one of each circle is turned off.
async fn make_readable(db: &DatabaseConnection) -> anyhow::Result<()> {
    let mut rules = BTreeMap::<_, Vec<_>>::new();
    for rule in rule::Entity::find().all(db).await? {
        let source = address::own_path(&rule.source_path);
        let source = source.unwrap_or_else(|| rule.source_path.clone());
        rules.entry(source).or_default().push(rule);
    }

    let transaction = db.begin().await?;
    let mut left = BTreeMap::new();
    for (source, mut same) in rules {
        same.sort_by_key(|rule| Reverse((rule.enabled, has_worked(rule), rule.updated_at)));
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
        left.insert(source, kept);
    }

    let circling = in_circles(&left);
    for (source, kept) in left {
        let destination = address::readable(&kept.destination_path);
        let enabled = kept.enabled && !circling.contains(&source);
        if kept.enabled && !enabled {
            tracing::warn!(
                source,
                destination,
                "Turned off a redirect that sent visitors in circles"
            );
        }
        if kept.source_path != source
            || kept.destination_path != destination
            || kept.enabled != enabled
        {
            let mut kept: rule::ActiveModel = kept.into();
            kept.source_path = Set(source);
            kept.destination_path = Set(destination);
            kept.enabled = Set(enabled);
            kept.update(&transaction).await?;
        }
    }
    transaction.commit().await?;
    Ok(())
}

/// Browsers ask in ASCII, so a rule that was kept with other letters never sent
/// anyone anywhere.
fn has_worked(rule: &rule::Model) -> bool {
    rule.source_path.is_ascii()
}

/// The source of one rule for every circle that visitors would be sent around in: one
/// that has not worked so far, or else the one that was changed last.
fn in_circles(rules: &BTreeMap<String, rule::Model>) -> BTreeSet<String> {
    let next = |source: &str| {
        let rule = rules.get(source).filter(|rule| rule.enabled)?;
        address::own_path(&rule.destination_path).filter(|path| rules.contains_key(path))
    };
    let mut seen = BTreeSet::new();
    let mut chosen = BTreeSet::new();
    for start in rules.keys() {
        let mut way = vec![];
        let mut at = Some(start.clone());
        while let Some(source) = at {
            if !seen.insert(source.clone()) {
                // Only a circle leads back to where this way has already been.
                let circle = way.iter().position(|been| *been == source);
                let circle = circle.map(|first| &way[first..]).unwrap_or_default();
                chosen.extend(
                    circle
                        .iter()
                        .max_by_key(|source| {
                            let rule = &rules[*source];
                            (!has_worked(rule), rule.updated_at)
                        })
                        .cloned(),
                );
                break;
            }
            at = next(&source);
            way.push(source);
        }
    }
    chosen
}

#[cfg(test)]
mod tests {
    use rstest::rstest;
    use sea_orm::{Database, IntoActiveModel, QueryOrder};

    use super::*;

    /// Source, destination, and whether it is on. The last one was changed last.
    async fn upgraded(before: &[(&str, &str, bool)]) -> Vec<(String, String, bool)> {
        let db = Database::connect("sqlite::memory:").await.unwrap();
        vespertide::vespertide_migration!(&db).await.unwrap();
        let start = chrono::Utc::now();
        for (number, (source, destination, enabled)) in (0..).zip(before) {
            let at = (start + chrono::TimeDelta::seconds(number)).into();
            rule::Model {
                id: number.to_string(),
                source_path: (*source).to_string(),
                destination_path: (*destination).to_string(),
                enabled: *enabled,
                created_by: "haneul".to_string(),
                created_at: at,
                updated_at: at,
            }
            .into_active_model()
            .reset_all()
            .insert(&db)
            .await
            .unwrap();
        }
        let mut upgrades = vec![];
        // Every start does it again, and finds nothing more to do.
        for _ in 0..2 {
            make_readable(&db).await.unwrap();
            let rules = rule::Entity::find().order_by_asc(rule::Column::Id).all(&db).await;
            let rules = rules.unwrap().into_iter();
            upgrades.push(
                rules
                    .map(|rule| (rule.source_path, rule.destination_path, rule.enabled))
                    .collect::<Vec<_>>(),
            );
        }
        assert_eq!(upgrades[0], upgrades[1]);
        upgrades.remove(0)
    }

    #[rstest]
    // As typed, which never worked, and as copied from the address bar.
    #[case::the_one_that_worked_stays(
        &[("/공지", "/typed", true), ("/%EA%B3%B5%EC%A7%80", "/%EC%83%88", true)],
        &[("/공지", "/새", true)],
    )]
    #[case::the_one_that_is_on_stays(
        &[("/%EC%97%AC%EB%A6%84", "/off", false), ("/여름", "/on", true)],
        &[("/여름", "/on", true)],
    )]
    #[case::every_address_is_readable(
        &[("/old%20page", "https://example.com/%EA%B3%B5?q=a%20b", true), ("/%73ignin", "/x", false)],
        &[("/old%20page", "https://example.com/공?q=a%20b", true), ("/signin", "/x", false)],
    )]
    #[case::a_circle_loses_what_never_worked(
        &[("/공지", "/news", true), ("/news", "/%EA%B3%B5%EC%A7%80", true)],
        &[("/공지", "/news", false), ("/news", "/공지", true)],
    )]
    #[case::a_circle_loses_what_changed_last(
        &[("/a", "/b", true), ("/b", "/c?x=1", true), ("/c", "/a/", true), ("/d", "/a", true)],
        &[("/a", "/b", true), ("/b", "/c?x=1", true), ("/c", "/a/", false), ("/d", "/a", true)],
    )]
    #[case::back_to_itself(
        &[("/공지", "/%EA%B3%B5%EC%A7%80", true)],
        &[("/공지", "/공지", false)],
    )]
    #[case::each_circle_on_its_own(
        &[("/a", "/b", true), ("/b", "/a", true), ("/c", "/d", true), ("/d", "/c", true)],
        &[("/a", "/b", true), ("/b", "/a", false), ("/c", "/d", true), ("/d", "/c", false)],
    )]
    #[case::what_is_off_makes_no_circle(
        &[("/a", "/b", true), ("/b", "/a", false)],
        &[("/a", "/b", true), ("/b", "/a", false)],
    )]
    #[case::a_long_way_is_no_circle(
        &[("/a", "/b", true), ("/b", "/c", true), ("/c", "/d", true)],
        &[("/a", "/b", true), ("/b", "/c", true), ("/c", "/d", true)],
    )]
    #[tokio::test]
    async fn rules_of_earlier_versions(
        #[case] before: &[(&str, &str, bool)],
        #[case] after: &[(&str, &str, bool)],
    ) {
        let after: Vec<_> = after
            .iter()
            .map(|(source, destination, on)| (source.to_string(), destination.to_string(), *on))
            .collect();
        assert_eq!(upgraded(before).await, after);
    }
}
