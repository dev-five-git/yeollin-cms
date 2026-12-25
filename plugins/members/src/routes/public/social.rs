//! Signing in on the site with another service.
//!
//! The site asks for an address, keeps the `secret` in the browser, and goes there. The browser
//! comes back to the site with a `ticket`, which the site sends here with the secret.

use axum::{http::HeaderMap, Extension, Json};
use chrono::NaiveDate;
use sea_orm::{ColumnTrait, ConnectionTrait, EntityTrait, PaginatorTrait, QueryFilter, Set};
use serde::{Deserialize, Serialize};
use site::Clock;
use vespera::Schema;
use yeollin_plugin::{
    yeollin_core::Images, EventBus, PluginError, PluginResult, Seal,
};

use super::{asked, confirm, current, pending, AskedDocument, PendingResponse, RestrictionNotice};
use crate::{
    connections::{remember, Connections},
    consent::{all_documents, decide, store, Answer, Said},
    digest::{Digester, Of},
    joining::{join_from, refused, Problems},
    leaving::{barred_until, last_day, restriction_of},
    models::{accounts, logins},
    rules::{email_key, Problem},
    services::find_app,
    session,
    settings::MemberSettings,
    social::{authorize_url, Service},
    visits::{self, Arrived, Purpose},
};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize, Schema)]
#[serde(rename_all = "camelCase")]
pub enum SocialPurpose {
    /// Sign in, or join.
    #[default]
    SignIn,
    /// Whoever is signed in can sign in with this service as well from now on.
    Connect,
    /// Whoever is signed in shows to be the member, in place of a password.
    Confirm,
}

#[derive(Debug, Deserialize, Schema)]
#[serde(rename_all = "camelCase")]
pub struct StartSocialRequest {
    pub service: Service,
    /// Page of the site to come back to. One of those in the settings, exactly.
    pub return_to: String,
    /// `signIn` when left out. The others need the token of a session.
    pub purpose: Option<SocialPurpose>,
    /// Only for `connect`: the password once more.
    pub password: Option<String>,
    /// Only for `connect`: from `confirm`, for members without a password.
    pub confirmation: Option<String>,
}

#[derive(Debug, Serialize, Schema)]
#[serde(rename_all = "camelCase")]
pub struct StartSocialResponse {
    /// Where to send the browser, for 10 minutes.
    pub url: String,
    /// Keep it in the browser, such as in `sessionStorage`, and send it with the ticket.
    pub secret: String,
}

#[derive(Debug, Deserialize, Schema)]
#[serde(rename_all = "camelCase")]
pub struct FinishSocialRequest {
    /// From the address that the browser came back to.
    pub ticket: String,
    pub secret: String,
    /// What the person says about each of `joining.documents`. Leave it out the first time.
    pub consents: Option<Vec<Answer>>,
    pub is_fourteen_or_older: Option<bool>,
    /// Language of mails to the person.
    pub locale: Option<String>,
    /// To stay signed in for 30 days after the last visit instead of 12 hours.
    pub stays: Option<bool>,
}

/// Someone who is no member yet.
#[derive(Debug, Serialize, Schema)]
#[serde(rename_all = "camelCase")]
pub struct JoiningNotice {
    /// Ask for these and for the age, and send the same ticket again within 30 minutes.
    pub documents: Vec<AskedDocument>,
    /// What the service has told, to show to the person.
    pub name: Option<String>,
    pub email: Option<String>,
}

/// One of these, by what the visit was for.
#[derive(Debug, Default, Serialize, Schema)]
#[serde(rename_all = "camelCase")]
pub struct SocialResponse {
    pub token: Option<String>,
    pub expires_at: Option<String>,
    /// With a token: what the person has to agree to before going on.
    pub pending: Option<PendingResponse>,
    /// Instead of a token.
    pub restriction: Option<RestrictionNotice>,
    /// Instead of a token.
    pub joining: Option<JoiningNotice>,
    /// Instead of a token: the person left while being restricted, and cannot join again until
    /// after this day.
    pub barred_until: Option<NaiveDate>,
    /// After `connect`.
    pub connected: Option<Service>,
    /// After `confirm`: send it in place of a password, once, within 5 minutes.
    pub confirmation: Option<String>,
}

#[derive(Debug, Deserialize, Schema)]
#[serde(rename_all = "camelCase")]
pub struct DisconnectSocialRequest {
    pub service: Service,
}

#[derive(Debug, Serialize, Schema)]
#[serde(rename_all = "camelCase")]
pub struct DisconnectSocialResponse {
    /// The service did not end the connection. The person can do that in the settings of the
    /// account there. Signing in with it does not work anymore in any case.
    pub still_connected: Vec<Service>,
}

fn already(message: &str, code: &'static str) -> PluginError {
    PluginError::conflict(message).with_code(code)
}

fn off() -> PluginError {
    PluginError::forbidden("This service is off").with_code("SERVICE_OFF")
}

/// Whether new people can come with this service, and members can connect it.
fn can_join(settings: &MemberSettings, service: Service) -> bool {
    settings.services.contains(&service)
}

/// Get the address of a service to sign in at.
#[vespera::route(post, path = "/start", tags = ["members"])]
pub async fn start_social_visit(
    Extension(events): Extension<EventBus>,
    Extension(seal): Extension<Seal>,
    headers: HeaderMap,
    Json(request): Json<StartSocialRequest>,
) -> Result<Json<StartSocialResponse>, PluginError> {
    let db = events.database();
    let settings = MemberSettings::read(db).await?;
    if !settings.return_urls.contains(&request.return_to) {
        return Err(PluginError::bad_request("This page is not in the settings of the members")
            .with_code("UNKNOWN_RETURN_URL"));
    }
    let service = request.service;
    let app = find_app(db, &seal, service).await?.ok_or_else(off)?;
    let purpose = request.purpose.unwrap_or_default();
    // Whoever has joined with it can go on after it is turned off, but nobody else can begin.
    let own = logins::Entity::find()
        .filter(logins::Column::Provider.eq(service.name()))
        .filter(logins::Column::SubjectKey.is_not_null());
    if !can_join(&settings, service)
        && (purpose == SocialPurpose::Connect || own.count(db).await? == 0)
    {
        return Err(off());
    }
    let purpose = match purpose {
        SocialPurpose::SignIn => Purpose::SignIn,
        SocialPurpose::Connect => {
            let member = current(db, &headers).await?.0;
            // Someone at a computer that was left open could come back for good otherwise.
            confirm(db, &member, request.password, request.confirmation).await?;
            Purpose::Connect(member.id)
        }
        SocialPurpose::Confirm => Purpose::Confirm(current(db, &headers).await?.0.id),
    };
    let again = matches!(purpose, Purpose::Confirm(_));
    let [state, nonce, secret] = visits::begin(service, request.return_to, purpose)
        .ok_or_else(|| PluginError::too_many_requests("Please try again in some minutes"))?;
    let url = authorize_url(&app, &service.live(), &state, &nonce, again);
    Ok(Json(StartSocialResponse { url, secret }))
}

/// Finish what the visit was for, with the ticket that the browser came back with.
#[vespera::route(post, path = "/finish", tags = ["members"])]
pub async fn finish_social_visit(
    Extension(events): Extension<EventBus>,
    Extension(images): Extension<Images>,
    Extension(seal): Extension<Seal>,
    headers: HeaderMap,
    Json(request): Json<FinishSocialRequest>,
) -> Result<Json<SocialResponse>, PluginError> {
    let db = events.database();
    let own = visits::find(&request.ticket, &request.secret)
        .ok_or_else(|| PluginError::bad_request("Please begin again").with_code("VISIT_OVER"))?;
    let key = own.key();
    let login = logins::Entity::find()
        .filter(logins::Column::SubjectKey.eq(&key))
        .one(db)
        .await?;
    let (ticket, response) = match own.purpose.clone() {
        Purpose::Connect(id) => {
            let member = current(db, &headers).await?.0;
            if member.id != id {
                return Err(PluginError::unauthorized("Someone else has signed in since")
                    .with_code("SIGNED_OUT"));
            }
            connect(&events, &member, &own, login).await?;
            remember(db, &seal, own.service, &key, &own.person.tokens).await?;
            let connected = Some(own.service);
            (request.ticket, SocialResponse { connected, ..Default::default() })
        }
        Purpose::Confirm(id) => {
            let member = current(db, &headers).await?.0;
            if member.id != id || login.is_none_or(|login| login.member_id != id) {
                return Err(PluginError::unauthorized("This is another account of the service")
                    .with_code("ANOTHER_ACCOUNT"));
            }
            // Leaving uses the newest token.
            remember(db, &seal, own.service, &key, &own.person.tokens).await?;
            let confirmation = Some(visits::confirm(id));
            (request.ticket, SocialResponse { confirmation, ..Default::default() })
        }
        Purpose::SignIn => {
            let member_id = match login {
                Some(login) => login.member_id,
                None => match join(&events, images, &own, &request).await? {
                    Newcomer::Member(id) => id,
                    Newcomer::NotYet(response) => return Ok(Json(response)),
                },
            };
            remember(db, &seal, own.service, &key, &own.person.tokens).await?;
            let stays = request.stays.unwrap_or_default();
            (request.ticket, sign_in(&events, images, &member_id, stays).await?)
        }
    };
    visits::finish(&ticket);
    Ok(Json(response))
}

async fn sign_in(
    events: &EventBus,
    images: Images,
    member_id: &str,
    stays: bool,
) -> PluginResult<SocialResponse> {
    let db = events.database();
    let clock = Clock::read(db).await?;
    if let Some(own) = restriction_of(db, member_id, clock.now.fixed_offset()).await? {
        let until = own.ends_at.map(|end| last_day(&clock, end));
        let restriction = Some(RestrictionNotice { reason: own.reason, until });
        return Ok(SocialResponse { restriction, ..Default::default() });
    }
    let member = accounts::Entity::find_by_id(member_id)
        .filter(accounts::Column::LeftAt.is_null())
        .one(db)
        .await?
        .ok_or_else(PluginError::internal)?;
    let documents = all_documents(db, events, images).await?;
    let pending = pending(&documents, &Said::by(db, &member.id).await?, &member);
    let transaction = events.begin().await?;
    let (token, until) = session::sign_in(transaction.connection(), &member.id, stays).await?;
    transaction.commit().await?;
    Ok(SocialResponse {
        token: Some(token),
        expires_at: Some(until.to_rfc3339()),
        pending: Some(pending),
        ..Default::default()
    })
}

enum Newcomer {
    Member(String),
    NotYet(SocialResponse),
}

/// Whether someone else is a member with this email, or cannot come back with it yet. The
/// answer is the same for both.
async fn is_email_taken(
    db: &impl ConnectionTrait,
    digester: &Digester,
    email: &str,
) -> PluginResult<bool> {
    let key = email_key(email);
    let own = accounts::Entity::find().filter(accounts::Column::EmailKey.eq(&key)).one(db).await?;
    if own.is_some() {
        return Ok(true);
    }
    Ok(barred_until(db, &digester.digest(Of::Email, &key).await?).await?.is_some())
}

async fn join(
    events: &EventBus,
    images: Images,
    own: &Arrived,
    request: &FinishSocialRequest,
) -> PluginResult<Newcomer> {
    let db = events.database();
    let digester = Digester::of_site(db).await?;
    // The service has said who it is, so nobody else hears this.
    let digest = digester.digest(Of::Login, &own.key()).await?;
    if let Some(until) = barred_until(db, &digest).await? {
        let clock = Clock::read(db).await?;
        let barred_until = Some(last_day(&clock, until));
        return Ok(Newcomer::NotYet(SocialResponse { barred_until, ..Default::default() }));
    }
    let taken = || already("Someone is a member with this email", "ALREADY_MEMBER");
    if let Some(email) = &own.person.email {
        if is_email_taken(db, &digester, email).await? {
            return Err(taken());
        }
    }
    if !can_join(&MemberSettings::read(db).await?, own.service) {
        return Err(PluginError::forbidden("Nobody can join with this service")
            .with_code("SIGN_UP_OFF"));
    }

    let documents = all_documents(db, events, images).await?;
    let Some(answers) = &request.consents else {
        let joining = Some(JoiningNotice {
            documents: documents.iter().filter_map(asked).collect(),
            name: own.person.name.clone(),
            email: own.person.email.clone(),
        });
        return Ok(Newcomer::NotYet(SocialResponse { joining, ..Default::default() }));
    };
    let mut problems = Problems::new();
    if request.is_fourteen_or_older != Some(true) {
        problems.insert("isFourteenOrOlder", Problem::Missing);
    }
    let decisions = decide(&documents, &Said::default(), answers, true)
        .map_err(|problem| problems.insert("consents", problem))
        .unwrap_or_default();
    if !problems.is_empty() {
        return Err(refused(problems));
    }

    let transaction = events.begin().await?;
    let connection = transaction.connection();
    // Two windows may finish at the same time.
    let key = own.key();
    let same = logins::Entity::find().filter(logins::Column::SubjectKey.eq(&key)).one(connection);
    if let Some(same) = same.await? {
        return Ok(Newcomer::Member(same.member_id));
    }
    if let Some(email) = &own.person.email {
        if is_email_taken(connection, &digester, email).await? {
            return Err(taken());
        }
    }
    let id = join_from(connection, &own.person, request.locale.clone()).await?;
    add_login(connection, &id, own).await?;
    store(connection, &id, decisions).await?;
    transaction.commit().await?;
    Ok(Newcomer::Member(id))
}

async fn add_login(db: &impl ConnectionTrait, id: &str, own: &Arrived) -> PluginResult<()> {
    logins::Entity::insert(logins::ActiveModel {
        member_id: Set(id.to_string()),
        provider: Set(own.service.name().to_string()),
        subject_key: Set(Some(own.key())),
        connected_at: Set(chrono::Utc::now().fixed_offset()),
        ..Default::default()
    })
    .exec_without_returning(db)
    .await?;
    Ok(())
}

async fn connect(
    events: &EventBus,
    member: &accounts::Model,
    own: &Arrived,
    login: Option<logins::Model>,
) -> PluginResult<()> {
    let taken = || already("This account of the service belongs to a member", "ALREADY_CONNECTED");
    if let Some(login) = login {
        return if login.member_id == member.id { Ok(()) } else { Err(taken()) };
    }
    let db = events.database();
    if !can_join(&MemberSettings::read(db).await?, own.service) {
        return Err(off());
    }
    let digest = Digester::of_site(db).await?.digest(Of::Login, &own.key()).await?;
    let transaction = events.begin().await?;
    let same = logins::Entity::find()
        .filter(logins::Column::MemberId.eq(&member.id))
        .filter(logins::Column::Provider.eq(own.service.name()));
    // The same answer for someone who cannot come back yet, as when joining.
    if same.count(transaction.connection()).await? > 0
        || barred_until(transaction.connection(), &digest).await?.is_some()
    {
        return Err(taken());
    }
    add_login(transaction.connection(), &member.id, own).await?;
    transaction.commit().await?;
    Ok(())
}

/// Stop signing in with a service. The last way to sign in stays.
#[vespera::route(post, path = "/disconnect", tags = ["members"])]
pub async fn disconnect_social(
    Extension(events): Extension<EventBus>,
    Extension(seal): Extension<Seal>,
    headers: HeaderMap,
    Json(request): Json<DisconnectSocialRequest>,
) -> Result<Json<DisconnectSocialResponse>, PluginError> {
    let db = events.database();
    let (member, _) = current(db, &headers).await?;
    let service = request.service;
    let connections = Connections::of(db, &seal, &member.id, Some(service)).await?;
    let transaction = events.begin().await?;
    let all = logins::Entity::find().filter(logins::Column::MemberId.eq(&member.id));
    let all = all.all(transaction.connection()).await?;
    let (own, others): (Vec<_>, Vec<_>) =
        all.into_iter().partition(|login| login.provider == service.name());
    if own.is_empty() {
        return Err(PluginError::not_found("There is no such connection")
            .with_code("NOT_CONNECTED"));
    }
    if others.is_empty() && member.password_hash.is_none() {
        return Err(already("Nobody could sign in to this account anymore", "LAST_LOGIN"));
    }
    logins::Entity::delete_many()
        .filter(logins::Column::Id.is_in(own.iter().map(|login| login.id)))
        .exec(transaction.connection())
        .await?;
    transaction.commit().await?;
    Ok(Json(DisconnectSocialResponse { still_connected: connections.end().await }))
}

#[cfg(test)]
mod tests {
    use axum::http::{header::AUTHORIZATION, HeaderValue};
    use sea_orm::{Database, DatabaseConnection, DbBackend, Statement};
    use serde_json::{json, Value};
    use yeollin_plugin::{yeollin_core::migrate_core, Mailer};

    use super::*;
    use crate::{
        models::{restrictions, services},
        routes::{
            oauth::{receive, SocialCallback},
            public::{leave_site, LeaveRequest},
        },
        services::place,
        settings::comes_from_a_service,
        social::pretend::{code, has_ended},
    };

    const PAGE: &str = "https://www.example.com/auth?from=cms";

    /// A site that knows every service.
    struct Site {
        events: EventBus,
        seal: Seal,
    }

    impl Site {
        async fn new() -> Self {
            let name = session::new_token();
            let path = std::env::temp_dir().join(format!("members-{name}.db"));
            let db = Database::connect(format!("sqlite://{}?mode=rwc", path.display())).await.unwrap();
            migrate_core(&db).await.unwrap();
            for plugin in [policies::metadata(), crate::metadata()] {
                (plugin.on_init.unwrap())(db.clone()).await.unwrap();
            }
            let seal = Seal::new("a key that is long enough for tests");
            for service in Service::ALL {
                services::Entity::insert(services::ActiveModel {
                    service: Set(service.name().to_string()),
                    client_id: Set("our-id".to_string()),
                    team_id: Set(None),
                    key_id: Set(None),
                    secret: Set(seal.seal(&place(service), "our-secret").unwrap()),
                    origin: Set("https://cms.example.com".to_string()),
                    saved_at: Set(chrono::Utc::now().into()),
                    saved_by: Set("admin".to_string()),
                })
                .exec_without_returning(&db)
                .await
                .unwrap();
            }
            let site = Self { events: EventBus::new(db, []).unwrap(), seal };
            site.set(&["kakao", "naver", "google"]).await;
            site
        }

        fn db(&self) -> &DatabaseConnection {
            self.events.database()
        }

        async fn set(&self, services: &[&str]) {
            let settings = json!({ "services": services, "returnUrls": [PAGE] });
            let sql = "INSERT INTO settings (plugin_name, value, updated_at) VALUES (?, ?, ?) \
                       ON CONFLICT (plugin_name) DO UPDATE SET value = excluded.value";
            let values = ["members".into(), settings.into(), chrono::Utc::now().into()];
            let row = Statement::from_sql_and_values(DbBackend::Sqlite, sql, values);
            self.db().execute_raw(row).await.unwrap();
        }

        /// To the service and back, as this person. Answers where the browser goes, and the
        /// secret.
        async fn go(
            &self,
            service: Service,
            purpose: SocialPurpose,
            token: &str,
            person: impl FnOnce(&str) -> Value,
        ) -> PluginResult<(String, String)> {
            self.go_with(service, purpose, token, None, person).await
        }

        async fn go_with(
            &self,
            service: Service,
            purpose: SocialPurpose,
            token: &str,
            confirmation: Option<String>,
            person: impl FnOnce(&str) -> Value,
        ) -> PluginResult<(String, String)> {
            let request = StartSocialRequest {
                service,
                return_to: PAGE.to_string(),
                purpose: Some(purpose),
                password: None,
                confirmation,
            };
            let (events, seal) = (self.events.clone(), self.seal.clone());
            let begun =
                start_social_visit(Extension(events), Extension(seal), bearer(token), Json(request))
                    .await?;
            let query = begun.url.split_once('?').unwrap().1.to_string();
            let own: std::collections::HashMap<_, _> =
                form_urlencoded::parse(query.as_bytes()).into_owned().collect();
            let nonce = own.get("nonce").cloned().unwrap_or_default();
            let said = SocialCallback {
                state: own.get("state").cloned(),
                code: Some(code(&person(&nonce))),
                ..Default::default()
            };
            let back = receive(self.db(), &self.seal, service.name(), said).await?;
            assert_eq!(back.status(), 303);
            let to = back.headers()["location"].to_str().unwrap().to_string();
            Ok((to, begun.0.secret))
        }

        async fn finish(
            &self,
            (to, secret): &(String, String),
            token: &str,
            agrees: bool,
        ) -> PluginResult<SocialResponse> {
            let ticket = to.strip_prefix(&format!("{PAGE}&ticket=")).expect(to).to_string();
            let request = FinishSocialRequest {
                ticket,
                secret: secret.clone(),
                consents: agrees.then(Vec::new),
                is_fourteen_or_older: agrees.then_some(true),
                locale: None,
                stays: None,
            };
            let (events, seal) = (self.events.clone(), self.seal.clone());
            let images = Extension(Images::Missing);
            let headers = bearer(token);
            finish_social_visit(Extension(events), images, Extension(seal), headers, Json(request))
                .await
                .map(|own| own.0)
        }

        /// Sign in, or join. Answers the token.
        async fn enter(&self, service: Service, own: &Value) -> String {
            let visit = self.go(service, SocialPurpose::SignIn, "", |_| own.clone()).await.unwrap();
            self.finish(&visit, "", true).await.unwrap().token.unwrap()
        }

        /// Show to be this person with Kakao, without a password.
        async fn confirm(&self, token: &str, own: &Value) -> Option<String> {
            let purpose = SocialPurpose::Confirm;
            let visit = self.go(Service::Kakao, purpose, token, |_| own.clone()).await.unwrap();
            let confirmation = self.finish(&visit, token, false).await.unwrap().confirmation;
            assert!(confirmation.is_some());
            confirmation
        }

        async fn leave(&self, token: &str, own: &Value) -> Vec<Service> {
            let confirmation = self.confirm(token, own).await;
            let request = LeaveRequest { password: None, confirmation };
            leave_site(
                Extension(self.events.clone()),
                Extension(Mailer::default()),
                Extension(self.seal.clone()),
                bearer(token),
                Json(request),
            )
            .await
            .unwrap()
            .0
            .still_connected
        }
    }

    fn bearer(token: &str) -> HeaderMap {
        let mut headers = HeaderMap::new();
        if !token.is_empty() {
            let value = HeaderValue::from_str(&format!("Bearer {token}")).unwrap();
            headers.insert(AUTHORIZATION, value);
        }
        headers
    }

    fn of_kakao(id: i64, email: &str) -> Value {
        let account = json!({
            "email": email, "is_email_valid": true, "is_email_verified": true, "name": "김하늘",
        });
        json!({ "id": id, "kakao_account": account })
    }

    fn refused<T>(result: PluginResult<T>) -> String {
        format!("{:?}", result.err().expect("an error"))
    }

    #[tokio::test]
    async fn people_join_once_and_then_sign_in() {
        let site = Site::new().await;
        let sky = of_kakao(1, "sky@example.com");
        let visit = site.go(Service::Kakao, SocialPurpose::SignIn, "", |_| sky.clone()).await.unwrap();
        // Nobody else can use the ticket.
        let stolen = (visit.0.clone(), "another browser".to_string());
        assert!(refused(site.finish(&stolen, "", true).await).contains("VISIT_OVER"));
        let answer = site.finish(&visit, "", false).await.unwrap();
        let joining = answer.joining.unwrap();
        assert_eq!((joining.name.as_deref(), joining.email.as_deref()), (Some("김하늘"), Some("sky@example.com")));
        assert!(answer.token.is_none());
        assert_eq!(accounts::Entity::find().count(site.db()).await.unwrap(), 0, "only after agreeing");
        assert!(site.finish(&visit, "", true).await.unwrap().token.is_some());
        assert!(refused(site.finish(&visit, "", true).await).contains("VISIT_OVER"), "only once");

        site.set(&["naver"]).await;
        let again = site.go(Service::Kakao, SocialPurpose::SignIn, "", |_| sky.clone()).await.unwrap();
        assert!(site.finish(&again, "", false).await.unwrap().token.is_some(), "also once it is off");
        let rain = of_kakao(2, "rain@example.com");
        let new = site.go(Service::Kakao, SocialPurpose::SignIn, "", |_| rain).await.unwrap();
        assert!(refused(site.finish(&new, "", true).await).contains("SIGN_UP_OFF"));
        assert_eq!(accounts::Entity::find().count(site.db()).await.unwrap(), 1);
    }

    #[tokio::test]
    async fn an_email_does_not_open_the_account_of_someone_else() {
        let site = Site::new().await;
        site.enter(Service::Kakao, &of_kakao(1, "sky@example.com")).await;
        let google = |email: &'static str, sub: &'static str| {
            move |nonce: &str| {
                json!({
                    "iss": "https://accounts.google.com", "aud": "our-id", "nonce": nonce,
                    "exp": 9_999_999_999_i64, "sub": sub, "email": email, "email_verified": true,
                })
            }
        };
        let own = google("Sky@Example.com", "g-1");
        let visit = site.go(Service::Google, SocialPurpose::SignIn, "", own).await.unwrap();
        assert!(refused(site.finish(&visit, "", true).await).contains("ALREADY_MEMBER"));
        let own = google("rain@example.com", "g-2");
        let visit = site.go(Service::Google, SocialPurpose::SignIn, "", own).await.unwrap();
        assert!(site.finish(&visit, "", true).await.unwrap().token.is_some());
        // An answer for another visit is worth nothing.
        let own = |_: &str| google("rain@example.com", "g-2")("old");
        let visit = site.go(Service::Google, SocialPurpose::SignIn, "", own).await.unwrap();
        assert_eq!(visit.0, format!("{PAGE}&error=failed"));
    }

    #[tokio::test]
    async fn someone_connects_a_second_service_and_keeps_the_last() {
        let site = Site::new().await;
        let (of_sky, of_rain) = (of_kakao(1, "sky@example.com"), of_kakao(2, "rain@example.com"));
        let sky = site.enter(Service::Kakao, &of_sky).await;
        let rain = site.enter(Service::Kakao, &of_rain).await;
        let naver = json!({ "response": { "id": "n-connects" } });
        let connect = async |token: &str, confirmation: Option<String>| {
            let purpose = SocialPurpose::Connect;
            let visit = site
                .go_with(Service::Naver, purpose, token, confirmation, |_| naver.clone())
                .await?;
            site.finish(&visit, token, false).await
        };
        assert!(refused(connect("", None).await).contains("SIGNED_OUT"));
        // Being signed in is not enough, and neither is what someone else has confirmed.
        assert!(refused(connect(&sky, None).await).contains("WRONG_PASSWORD"));
        let other = site.confirm(&rain, &of_rain).await;
        assert!(refused(connect(&sky, other).await).contains("CONFIRMATION_OVER"));
        let own = site.confirm(&sky, &of_sky).await;
        assert_eq!(connect(&sky, own.clone()).await.unwrap().connected, Some(Service::Naver));
        assert!(refused(connect(&sky, own).await).contains("CONFIRMATION_OVER"), "only once");
        let own = site.confirm(&rain, &of_rain).await;
        assert!(refused(connect(&rain, own).await).contains("ALREADY_CONNECTED"));
        // Members with a service that is off go on with it, but nobody connects it anymore.
        site.set(&["kakao"]).await;
        let own = site.confirm(&rain, &of_rain).await;
        assert!(refused(connect(&rain, own).await).contains("SERVICE_OFF"));

        let disconnect = async |service: Service| {
            let (events, seal) = (site.events.clone(), site.seal.clone());
            let request = Json(DisconnectSocialRequest { service });
            let answer =
                disconnect_social(Extension(events), Extension(seal), bearer(&sky), request).await;
            answer.map(|own| own.0.still_connected)
        };
        assert_eq!(disconnect(Service::Naver).await.unwrap(), []);
        assert!(has_ended(&naver));
        assert!(refused(disconnect(Service::Naver).await).contains("NOT_CONNECTED"));
        assert!(refused(disconnect(Service::Kakao).await).contains("LAST_LOGIN"));
    }

    #[tokio::test]
    async fn whoever_leaves_hears_what_is_still_connected() {
        let site = Site::new().await;
        let sky = of_kakao(11, "sky@example.com");
        let token = site.enter(Service::Kakao, &sky).await;
        // Another account of the service does not confirm anything.
        let other = of_kakao(12, "other@example.com");
        let visit = site.go(Service::Kakao, SocialPurpose::Confirm, &token, |_| other).await.unwrap();
        assert!(refused(site.finish(&visit, &token, false).await).contains("ANOTHER_ACCOUNT"));
        assert!(comes_from_a_service(site.db()).await.unwrap());
        assert_eq!(site.leave(&token, &sky).await, []);
        assert!(has_ended(&sky));
        assert!(!comes_from_a_service(site.db()).await.unwrap(), "no page needs to stay");

        let mut stuck = of_kakao(13, "rain@example.com");
        stuck["stuck"] = true.into();
        let token = site.enter(Service::Kakao, &stuck).await;
        assert_eq!(site.leave(&token, &stuck).await, [Service::Kakao]);
        assert_eq!(accounts::Entity::find().count(site.db()).await.unwrap(), 0, "gone in any case");
    }

    #[tokio::test]
    async fn whoever_is_kept_out_hears_until_when() {
        let site = Site::new().await;
        let sky = of_kakao(21, "sky@example.com");
        site.enter(Service::Kakao, &sky).await;
        let member = accounts::Entity::find().one(site.db()).await.unwrap().unwrap();
        let clock = Clock::read(site.db()).await.unwrap();
        let end = clock.start_of(clock.today() + chrono::Duration::days(10));
        restrictions::Entity::insert(restrictions::ActiveModel {
            member_id: Set(member.id.clone()),
            reason: Set("광고".to_string()),
            starts_at: Set(clock.now.into()),
            ends_at: Set(Some(end.into())),
            created_by: Set("admin".to_string()),
            ..Default::default()
        })
        .exec_without_returning(site.db())
        .await
        .unwrap();
        let last = Some(clock.today() + chrono::Duration::days(9));
        let enter = async |own: Value| {
            let visit = site.go(Service::Kakao, SocialPurpose::SignIn, "", |_| own).await.unwrap();
            site.finish(&visit, "", true).await
        };
        let answer = enter(sky.clone()).await.unwrap();
        assert_eq!(answer.restriction.map(|own| (own.reason, own.until)), Some(("광고".to_string(), last)));
        assert!(answer.token.is_none());

        let digester = Digester::of_site(site.db()).await.unwrap();
        let leaving = crate::leaving::Leaving::now(site.db(), &member, None).await.unwrap();
        let traces =
            crate::leaving::Traces::of(site.db(), &digester, &member, &leaving).await.unwrap();
        let transaction = site.events.begin().await.unwrap();
        let by = Some(("admin", "광고"));
        let mailer = Mailer::default();
        crate::leaving::leave(transaction.connection(), mailer, &member, leaving, traces, by)
            .await
            .unwrap();
        transaction.commit().await.unwrap();
        assert_eq!(enter(sky).await.unwrap().barred_until, last, "the service has said who it is");
        // With the same address only, it is the same as for a member.
        let answer = enter(of_kakao(22, "sky@example.com")).await;
        assert!(refused(answer).contains("ALREADY_MEMBER"));
    }

    #[tokio::test]
    async fn a_visit_that_goes_wrong_leads_back_to_the_site() {
        let site = Site::new().await;
        let request = |return_to: &str| StartSocialRequest {
            service: Service::Kakao,
            return_to: return_to.to_string(),
            purpose: None,
            password: None,
            confirmation: None,
        };
        let start = async |return_to: &str| {
            let (events, seal) = (site.events.clone(), site.seal.clone());
            let request = Json(request(return_to));
            start_social_visit(Extension(events), Extension(seal), bearer(""), request).await
        };
        assert!(refused(start("https://attacker.example/auth").await).contains("UNKNOWN_RETURN_URL"));
        let url = start(PAGE).await.unwrap().0.url;
        let state = url.split("state=").nth(1).unwrap().split('&').next().unwrap().to_string();
        let said = || SocialCallback {
            state: Some(state.clone()),
            error: Some("access_denied".to_string()),
            ..Default::default()
        };
        let back = receive(site.db(), &site.seal, "kakao", said()).await.unwrap();
        assert_eq!(back.headers()["location"], format!("{PAGE}&error=cancelled"));
        let again = receive(site.db(), &site.seal, "kakao", said()).await;
        assert!(refused(again).contains("VISIT_OVER"));
    }
}
