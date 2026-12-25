//! Members as administrators look for them.

use std::collections::{HashMap, HashSet};

use chrono::{DateTime, FixedOffset, NaiveDate};
use sea_orm::{
    sea_query::{Expr, Query, SelectStatement},
    ColumnTrait, Condition, ConnectionTrait, EntityTrait, QueryFilter, QueryOrder, Select,
};
use serde::{Deserialize, Serialize};
use site::Clock;
use vespera::Schema;
use yeollin_plugin::{masked_email, masked_name, masked_phone, PluginError, PluginResult};

use crate::models::{accounts, logins, restrictions};

const MAX_SEARCH_CHARS: usize = 100;
/// Fewer digits fit too many people.
const PHONE_DIGITS: usize = 4;
/// Of people at once in a question to the database, which takes no more than 32,766 values.
const CHUNK: usize = 1_000;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Schema)]
#[serde(rename_all = "camelCase")]
pub enum MemberStatus {
    Active,
    /// A member who cannot sign in now.
    Restricted,
    /// No member anymore, but not erased yet.
    Left,
}

/// How someone signs in.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Schema)]
#[serde(rename_all = "camelCase")]
pub enum LoginKind {
    /// With a username or the email, and a password.
    Password,
    Kakao,
    Naver,
    Google,
    Apple,
}

impl LoginKind {
    /// As the logins have it. A password is none of them.
    const fn provider(self) -> Option<&'static str> {
        match self {
            Self::Password => None,
            Self::Kakao => Some("kakao"),
            Self::Naver => Some("naver"),
            Self::Google => Some("google"),
            Self::Apple => Some("apple"),
        }
    }
}

/// Who is looked for. What is left out does not matter.
#[derive(Clone, Debug, Default, Deserialize, Schema)]
#[serde(rename_all = "camelCase")]
pub struct MemberConditions {
    /// Part of the name, the username, or the email, or the last digits of the phone number,
    /// at least four.
    pub search: Option<String>,
    /// Everyone who is a member now when left out.
    pub status: Option<MemberStatus>,
    pub login: Option<LoginKind>,
    /// ID of the kind.
    pub kind_id: Option<String>,
    /// First day on which they joined.
    pub from: Option<NaiveDate>,
    /// Last day on which they joined.
    pub to: Option<NaiveDate>,
}

/// Those who cannot sign in at that time, as a question for their IDs.
fn restricted_at(now: DateTime<FixedOffset>) -> SelectStatement {
    let open = Condition::any()
        .add(restrictions::Column::EndsAt.is_null())
        .add(restrictions::Column::EndsAt.gt(now));
    Query::select()
        .column(restrictions::Column::MemberId)
        .from(restrictions::Entity)
        .and_where(restrictions::Column::LiftedAt.is_null())
        .and_where(restrictions::Column::StartsAt.lte(now))
        .cond_where(open)
        .to_owned()
}

/// Members who need a password, also those who have not chosen one yet.
pub(crate) fn with_password() -> Condition {
    Condition::all()
        .add(accounts::Column::LeftAt.is_null())
        .add(signs_in_with(LoginKind::Password))
}

fn signs_in_with(login: LoginKind) -> Condition {
    let with = |provider: Option<&str>| {
        let mut own = Query::select();
        own.column(logins::Column::MemberId).from(logins::Entity);
        if let Some(provider) = provider {
            own.and_where(logins::Column::Provider.eq(provider));
        }
        own
    };
    match login.provider() {
        // Also those who have not chosen their password yet.
        None => Condition::any()
            .add(accounts::Column::Username.is_not_null())
            .add(accounts::Column::PasswordHash.is_not_null())
            .add(accounts::Column::Id.not_in_subquery(with(None))),
        Some(provider) => {
            Condition::all().add(accounts::Column::Id.in_subquery(with(Some(provider))))
        }
    }
}

fn called(text: &str) -> Condition {
    let text = text.to_lowercase();
    let digits: String = text.chars().filter(|letter| !" -".contains(*letter)).collect();
    let is_number =
        digits.len() >= PHONE_DIGITS && digits.bytes().all(|digit| digit.is_ascii_digit());
    let found = r#"(INSTR(LOWER("members_accounts"."name"), ?) > 0 OR INSTR("members_accounts"."username", ?) > 0 OR INSTR(LOWER("members_accounts"."email"), ?) > 0)"#;
    Condition::any()
        .add(Expr::cust_with_values(found, [text.clone(), text.clone(), text]))
        .add_option(is_number.then(|| accounts::Column::Phone.ends_with(digits)))
}

impl MemberConditions {
    pub(crate) fn is_search(&self) -> bool {
        self.search.as_deref().is_some_and(|text| !text.trim().is_empty())
    }

    /// The latest first.
    pub(crate) fn find(&self, clock: &Clock) -> PluginResult<Select<accounts::Entity>> {
        let text = self.search.as_deref().unwrap_or_default().trim();
        if text.chars().count() > MAX_SEARCH_CHARS {
            return Err(PluginError::bad_request(format!(
                "The search text has at most {MAX_SEARCH_CHARS} characters"
            )));
        }
        let now = clock.now.fixed_offset();
        let start = |day: NaiveDate| clock.start_of(day).fixed_offset();
        let is_member = accounts::Column::LeftAt.is_null();
        let status = match self.status {
            None => Condition::all().add(is_member),
            Some(MemberStatus::Active) => Condition::all()
                .add(is_member)
                .add(accounts::Column::Id.not_in_subquery(restricted_at(now))),
            Some(MemberStatus::Restricted) => Condition::all()
                .add(is_member)
                .add(accounts::Column::Id.in_subquery(restricted_at(now))),
            Some(MemberStatus::Left) => {
                Condition::all().add(accounts::Column::LeftAt.is_not_null())
            }
        };
        let after = self.to.map(|day| day.succ_opt().unwrap_or(day));
        let conditions = status
            .add_option((!text.is_empty()).then(|| called(text)))
            .add_option(self.login.map(signs_in_with))
            .add_option(self.kind_id.as_deref().map(|id| accounts::Column::KindId.eq(id)))
            .add_option(self.from.map(|day| accounts::Column::JoinedAt.gte(start(day))))
            .add_option(after.map(|day| accounts::Column::JoinedAt.lt(start(day))));
        let latest = match self.status {
            Some(MemberStatus::Left) => accounts::Column::LeftAt,
            _ => accounts::Column::JoinedAt,
        };
        Ok(accounts::Entity::find()
            .filter(conditions)
            .order_by_desc(latest)
            .order_by_asc(accounts::Column::Id))
    }
}

/// A member in a list.
#[derive(Clone, Debug, Serialize, Schema)]
#[serde(rename_all = "camelCase")]
pub struct MemberRow {
    pub id: String,
    /// Services may not tell it.
    pub name: Option<String>,
    /// Nothing if the person signs in with the email or a service only.
    pub username: Option<String>,
    pub email: Option<String>,
    /// Digits only, unless a part of it is hidden.
    pub phone: Option<String>,
    /// Services that the person signs in with, in the order in which they were added.
    pub logins: Vec<String>,
    /// Whether the person signs in with a password, or can choose one.
    pub password: bool,
    pub kind_id: String,
    pub status: MemberStatus,
    pub joined_at: String,
    pub signed_in_at: Option<String>,
    pub left_at: Option<String>,
    /// Day on which everything about someone who left is deleted.
    pub erase_on: Option<NaiveDate>,
}

impl MemberRow {
    pub(crate) fn masked(self) -> Self {
        Self {
            name: self.name.as_deref().map(masked_name),
            email: self.email.as_deref().map(masked_email),
            phone: self.phone.as_deref().map(masked_phone),
            ..self
        }
    }
}

/// Members with what other tables know about them.
pub(crate) async fn rows(
    db: &impl ConnectionTrait,
    clock: &Clock,
    members: Vec<accounts::Model>,
) -> PluginResult<Vec<MemberRow>> {
    let mut services: HashMap<String, Vec<String>> = HashMap::new();
    let mut restricted: HashSet<String> = HashSet::new();
    for some in members.chunks(CHUNK) {
        let ids = || some.iter().map(|member| member.id.as_str());
        let own = logins::Entity::find()
            .filter(logins::Column::MemberId.is_in(ids()))
            .order_by_asc(logins::Column::Id);
        for login in own.all(db).await? {
            services.entry(login.member_id).or_default().push(login.provider);
        }
        restricted.extend(restricted_among(db, clock, ids()).await?);
    }
    Ok(members
        .into_iter()
        .map(|member| {
            let logins = services.remove(&member.id).unwrap_or_default();
            MemberRow {
                status: match member.left_at {
                    Some(_) => MemberStatus::Left,
                    None if restricted.contains(&member.id) => MemberStatus::Restricted,
                    None => MemberStatus::Active,
                },
                password: logins.is_empty()
                    || member.username.is_some()
                    || member.password_hash.is_some(),
                logins,
                id: member.id,
                name: member.name,
                username: member.username,
                email: member.email,
                phone: member.phone,
                kind_id: member.kind_id,
                joined_at: member.joined_at.to_rfc3339(),
                signed_in_at: member.signed_in_at.map(|time| time.to_rfc3339()),
                left_at: member.left_at.map(|time| time.to_rfc3339()),
                erase_on: member.erase_at.map(|time| clock.day_of(time.to_utc())),
            }
        })
        .collect())
}

/// Which of them cannot sign in now.
pub(crate) async fn restricted_among<'a>(
    db: &impl ConnectionTrait,
    clock: &Clock,
    ids: impl Iterator<Item = &'a str>,
) -> PluginResult<HashSet<String>> {
    let found = accounts::Entity::find()
        .filter(accounts::Column::Id.is_in(ids))
        .filter(accounts::Column::Id.in_subquery(restricted_at(clock.now.fixed_offset())))
        .all(db)
        .await?;
    Ok(found.into_iter().map(|member| member.id).collect())
}

/// Whoever is or was a member, until everything about the person is erased.
pub(crate) async fn find_member(
    db: &impl ConnectionTrait,
    id: &str,
) -> PluginResult<accounts::Model> {
    accounts::Entity::find_by_id(id)
        .one(db)
        .await?
        .ok_or_else(|| PluginError::not_found("Member not found").with_code("UNKNOWN_MEMBER"))
}

#[cfg(test)]
mod tests {
    use chrono::Duration;
    use rstest::rstest;
    use sea_orm::{Database, DatabaseConnection, Set};
    use yeollin_plugin::yeollin_core::migrate_core;

    use super::*;

    async fn site() -> (DatabaseConnection, Clock) {
        let db = Database::connect("sqlite::memory:").await.unwrap();
        migrate_core(&db).await.unwrap();
        vespertide::vespertide_migration!(&db).await.unwrap();
        let clock = Clock::read(&db).await.unwrap();
        for (id, name, email, phone, days) in [
            ("sky", "김하늘", Some("Sky@example.com"), Some("01012345678"), 1),
            ("rain", "Rain Lee", Some("rain@example.com"), None, 10),
            ("snow", "박눈", None, Some("01099991234"), 100),
            ("gone", "김하늘", Some("gone@example.com"), None, 200),
        ] {
            let joined = clock.now.fixed_offset() - Duration::days(days);
            accounts::Entity::insert(accounts::ActiveModel {
                id: Set(id.to_string()),
                username: Set((id != "snow").then(|| format!("{id}1004"))),
                name: Set(Some(name.to_string())),
                email: Set(email.map(str::to_string)),
                phone: Set(phone.map(str::to_string)),
                kind_id: Set(if id == "rain" { "group" } else { "general" }.to_string()),
                joined_at: Set(joined),
                left_at: Set((id == "gone").then_some(joined)),
                ..Default::default()
            })
            .exec_without_returning(&db)
            .await
            .unwrap();
        }
        logins::Entity::insert(logins::ActiveModel {
            member_id: Set("snow".to_string()),
            provider: Set("kakao".to_string()),
            subject_key: Set(Some("kakao:1".to_string())),
            ..Default::default()
        })
        .exec_without_returning(&db)
        .await
        .unwrap();
        (db, clock)
    }

    async fn found(db: &DatabaseConnection, clock: &Clock, who: MemberConditions) -> Vec<String> {
        let members = who.find(clock).unwrap().all(db).await.unwrap();
        members.into_iter().map(|member| member.id).collect()
    }

    #[rstest]
    #[case::everyone("", &["sky", "rain", "snow"])]
    #[case::part_of_a_name("하늘", &["sky"])]
    #[case::small_letters("rain l", &["rain"])]
    #[case::username("SKY10", &["sky"])]
    #[case::email("sky@EXAMPLE", &["sky"])]
    #[case::end_of_a_phone_number("5678", &["sky"])]
    #[case::whole_phone_number("010-9999-1234", &["snow"])]
    #[case::beginning_of_a_phone_number("0101", &[])]
    #[case::too_few_digits("678", &[])]
    #[case::not_a_pattern("%", &[])]
    #[tokio::test]
    async fn people_are_found_by_what_is_known(#[case] text: &str, #[case] expected: &[&str]) {
        let (db, clock) = site().await;
        let who = MemberConditions { search: Some(text.to_string()), ..Default::default() };
        assert_eq!(found(&db, &clock, who).await, expected);
    }

    #[rstest]
    #[case::left(MemberConditions { status: Some(MemberStatus::Left), ..Default::default() }, &["gone"])]
    #[case::with_a_password(MemberConditions { login: Some(LoginKind::Password), ..Default::default() }, &["sky", "rain"])]
    #[case::with_a_service(MemberConditions { login: Some(LoginKind::Kakao), ..Default::default() }, &["snow"])]
    #[case::of_a_kind(MemberConditions { kind_id: Some("group".to_string()), ..Default::default() }, &["rain"])]
    #[tokio::test]
    async fn people_are_narrowed_down(#[case] who: MemberConditions, #[case] expected: &[&str]) {
        let (db, clock) = site().await;
        assert_eq!(found(&db, &clock, who).await, expected);
    }

    #[tokio::test]
    async fn people_are_found_by_the_day_they_joined() {
        let (db, clock) = site().await;
        let day = Some(clock.today() - chrono::Days::new(10));
        let on = MemberConditions { from: day, to: day, ..Default::default() };
        assert_eq!(found(&db, &clock, on).await, ["rain"]);
        let since = MemberConditions { from: day, ..Default::default() };
        assert_eq!(found(&db, &clock, since).await, ["sky", "rain"]);
    }

    #[rstest]
    #[case::without_an_end(-1, None, None, MemberStatus::Restricted)]
    #[case::until_tomorrow(-1, Some(1), None, MemberStatus::Restricted)]
    #[case::over(-9, Some(-1), None, MemberStatus::Active)]
    #[case::lifted(-9, None, Some(-1), MemberStatus::Active)]
    #[tokio::test]
    async fn a_restriction_counts_while_it_lasts(
        #[case] starts: i64,
        #[case] ends: Option<i64>,
        #[case] lifted: Option<i64>,
        #[case] expected: MemberStatus,
    ) {
        let (db, clock) = site().await;
        let at = |days: i64| clock.now.fixed_offset() + Duration::days(days);
        restrictions::Entity::insert(restrictions::ActiveModel {
            member_id: Set("sky".to_string()),
            reason: Set("spam".to_string()),
            starts_at: Set(at(starts)),
            ends_at: Set(ends.map(at)),
            lifted_at: Set(lifted.map(at)),
            created_by: Set("admin".to_string()),
            ..Default::default()
        })
        .exec_without_returning(&db)
        .await
        .unwrap();

        let with = |status| MemberConditions { status: Some(status), ..Default::default() };
        let is_restricted = found(&db, &clock, with(MemberStatus::Restricted)).await == ["sky"];
        assert_eq!(is_restricted, expected == MemberStatus::Restricted);
        let active = found(&db, &clock, with(MemberStatus::Active)).await;
        assert_eq!(active.contains(&"sky".to_string()), !is_restricted);
        let sky = find_member(&db, "sky").await.unwrap();
        assert_eq!(rows(&db, &clock, vec![sky]).await.unwrap()[0].status, expected);
    }
}
