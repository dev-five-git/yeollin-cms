//! Other services that people sign in with, and what they tell about them.
//!
//! Every service follows OAuth 2.0 in its own way. Google and Apple answer with an ID token,
//! which comes from them directly over TLS, so its claims count without its signature. Kakao
//! and Naver want another request for the person.

use std::{sync::LazyLock, time::Duration};

use chrono::Utc;
use data_encoding::BASE64URL_NOPAD;
use jsonwebtoken::{encode, Algorithm, EncodingKey, Header};
use reqwest::{header::CONTENT_TYPE, redirect::Policy, Client};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use vespera::Schema;
use yeollin_plugin::WidgetText;

use crate::rules;

/// People wait for these answers.
const PATIENCE: Duration = Duration::from_secs(10);
/// Apple takes a secret for six months at most, and this one is used at once.
const SECRET_SECONDS: i64 = 300;
const APPLE: &str = "https://appleid.apple.com";
const GOOGLE: [&str; 2] = ["https://accounts.google.com", "accounts.google.com"];

static CLIENT: LazyLock<Client> = LazyLock::new(|| {
    Client::builder().redirect(Policy::none()).timeout(PATIENCE).build().unwrap_or_default()
});

#[derive(
    Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, Schema,
)]
#[serde(rename_all = "camelCase")]
pub enum Service {
    Kakao,
    Naver,
    Google,
    Apple,
}

impl Service {
    pub(crate) const ALL: [Self; 4] = [Self::Kakao, Self::Naver, Self::Google, Self::Apple];

    pub(crate) const fn name(self) -> &'static str {
        match self {
            Self::Kakao => "kakao",
            Self::Naver => "naver",
            Self::Google => "google",
            Self::Apple => "apple",
        }
    }

    pub(crate) fn named(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|service| service.name() == name)
    }

    /// As people know it.
    pub(crate) fn title(self) -> WidgetText {
        match self {
            Self::Kakao => WidgetText::new("Kakao", "카카오"),
            Self::Naver => WidgetText::new("Naver", "네이버"),
            Self::Google => WidgetText::new("Google", "Google"),
            Self::Apple => WidgetText::new("Apple", "Apple"),
        }
    }

    /// How the database knows someone of this service.
    pub(crate) fn key_of(self, subject: &str) -> String {
        format!("{}:{subject}", self.name())
    }

    /// Where to ask.
    #[cfg(not(test))]
    pub(crate) fn live(self) -> Endpoints {
        self.endpoints()
    }

    /// Tests ask a server of their own.
    #[cfg(test)]
    pub(crate) fn live(self) -> Endpoints {
        pretend::endpoints()
    }

    pub(crate) fn endpoints(self) -> Endpoints {
        let of = |authorize: &str, token: &str, person: &str, end: &str| Endpoints {
            authorize: authorize.to_string(),
            token: token.to_string(),
            person: person.to_string(),
            end: end.to_string(),
        };
        match self {
            Self::Kakao => of(
                "https://kauth.kakao.com/oauth/authorize",
                "https://kauth.kakao.com/oauth/token",
                "https://kapi.kakao.com/v2/user/me",
                "https://kapi.kakao.com/v1/user/unlink",
            ),
            Self::Naver => of(
                "https://nid.naver.com/oauth2.0/authorize",
                "https://nid.naver.com/oauth2.0/token",
                "https://openapi.naver.com/v1/nid/me",
                "https://nid.naver.com/oauth2.0/revoke",
            ),
            Self::Google => of(
                "https://accounts.google.com/o/oauth2/v2/auth",
                "https://oauth2.googleapis.com/token",
                "",
                "https://oauth2.googleapis.com/revoke",
            ),
            Self::Apple => of(
                "https://appleid.apple.com/auth/authorize",
                "https://appleid.apple.com/auth/token",
                "",
                "https://appleid.apple.com/auth/revoke",
            ),
        }
    }
}

/// Where a service listens. Tests have their own.
#[derive(Clone, Debug)]
pub(crate) struct Endpoints {
    pub authorize: String,
    pub token: String,
    /// Empty where the ID token has everything.
    pub person: String,
    /// Ends the connection between the person and the site.
    pub end: String,
}

/// The site as the service knows it.
#[derive(Clone)]
pub(crate) struct App {
    pub service: Service,
    pub client_id: String,
    /// The private key itself for Apple.
    pub secret: String,
    /// Only for Apple.
    pub team_id: String,
    pub key_id: String,
    /// Where the service sends people back to.
    pub callback: String,
}

/// What a service tells about someone.
#[derive(Clone, PartialEq, Eq)]
pub(crate) struct Person {
    /// Never changes.
    pub subject: String,
    /// Nothing if the service says that nobody has confirmed it.
    pub email: Option<String>,
    pub name: Option<String>,
    pub tokens: Tokens,
}

/// Keys that end the connection between the person and the site.
#[derive(Clone, Default, PartialEq, Eq)]
pub(crate) struct Tokens {
    /// Works for some hours, so only the memory has it.
    pub access: Option<String>,
    /// Google only gives one the first time.
    pub refresh: Option<String>,
}

/// Neither has anything about the person, or a secret.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub(crate) enum SocialError {
    #[error("the service did not answer")]
    Unreachable,
    #[error("the service refused with {0}")]
    Refused(String),
    #[error("the service answered something else than it says it does")]
    Unexpected,
    #[error("the private key cannot sign")]
    PrivateKey,
}

type Answer<T> = Result<T, SocialError>;

fn form(fields: &[(&str, &str)]) -> String {
    form_urlencoded::Serializer::new(String::new()).extend_pairs(fields).finish()
}

/// Where to send the browser. `again` has the person enter the password of the service once
/// more, if the service can do that.
pub(crate) fn authorize_url(
    app: &App,
    endpoints: &Endpoints,
    state: &str,
    nonce: &str,
    again: bool,
) -> String {
    let mut fields = vec![
        ("response_type", "code"),
        ("client_id", &app.client_id),
        ("redirect_uri", &app.callback),
        ("state", state),
    ];
    match app.service {
        // What they ask people for is set at the service.
        Service::Kakao if again => fields.push(("prompt", "login")),
        Service::Naver if again => fields.push(("auth_type", "reauthenticate")),
        Service::Kakao | Service::Naver => {}
        Service::Google => fields.extend([
            ("scope", "openid email profile"),
            ("access_type", "offline"),
            ("nonce", nonce),
            ("prompt", "select_account"),
        ]),
        Service::Apple => fields.extend([
            ("scope", "name email"),
            ("response_mode", "form_post"),
            ("nonce", nonce),
        ]),
    }
    format!("{}?{}", endpoints.authorize, form(&fields))
}

/// The secret that Apple wants is a token that the private key has signed.
fn client_secret(app: &App) -> Answer<String> {
    if app.service != Service::Apple {
        return Ok(app.secret.clone());
    }
    let key = EncodingKey::from_ec_pem(app.secret.as_bytes()).map_err(|_| SocialError::PrivateKey)?;
    let mut header = Header::new(Algorithm::ES256);
    header.kid = Some(app.key_id.clone());
    let now = Utc::now().timestamp();
    let claims = json!({
        "iss": app.team_id, "iat": now, "exp": now + SECRET_SECONDS, "aud": APPLE,
        "sub": app.client_id,
    });
    encode(&header, &claims, &key).map_err(|_| SocialError::PrivateKey)
}

/// Whether these can be used at all, before anyone saves them.
pub(crate) fn can_sign(app: &App) -> bool {
    client_secret(app).is_ok()
}

async fn answer(request: reqwest::RequestBuilder) -> Answer<Value> {
    let response = request.send().await.map_err(|_| SocialError::Unreachable)?;
    let status = response.status();
    let body = response.bytes().await.map_err(|_| SocialError::Unreachable)?;
    let body: Value = serde_json::from_slice(&body).unwrap_or_default();
    // Naver answers 200 with an error in it.
    match body["error"].as_str() {
        Some(error) => Err(SocialError::Refused(error.chars().take(100).collect())),
        None if status.is_success() => Ok(body),
        None => Err(SocialError::Refused(status.as_u16().to_string())),
    }
}

async fn ask_token(app: &App, endpoints: &Endpoints, more: &[(&str, &str)]) -> Answer<Value> {
    let secret = client_secret(app)?;
    let mut fields = vec![("client_id", app.client_id.as_str()), ("client_secret", &secret)];
    fields.extend(more);
    let request = CLIENT.post(&endpoints.token);
    answer(
        request
            .header(CONTENT_TYPE, "application/x-www-form-urlencoded")
            .body(form(&fields)),
    )
    .await
}

fn text(value: &Value) -> Option<String> {
    value.as_str().map(str::to_string)
}

/// Who has come back with this code.
pub(crate) async fn person(
    app: &App,
    endpoints: &Endpoints,
    code: &str,
    state: &str,
    nonce: &str,
) -> Answer<Person> {
    let fields = [
        ("grant_type", "authorization_code"),
        ("redirect_uri", app.callback.as_str()),
        ("code", code),
        ("state", state),
    ];
    // Only Naver wants the state once more.
    let count = if app.service == Service::Naver { 4 } else { 3 };
    let tokens = ask_token(app, endpoints, &fields[..count]).await?;
    let person = match app.service {
        Service::Kakao | Service::Naver => {
            let token = tokens["access_token"].as_str().ok_or(SocialError::Unexpected)?;
            let own = answer(CLIENT.get(&endpoints.person).bearer_auth(token)).await?;
            if app.service == Service::Kakao { of_kakao(&own) } else { of_naver(&own) }
        }
        Service::Google | Service::Apple => {
            let claims = claims(tokens["id_token"].as_str().unwrap_or_default());
            claims.and_then(|own| of_id_token(app, &own, nonce, Utc::now().timestamp()))
        }
    };
    let person = person.ok_or(SocialError::Unexpected)?;
    let tokens =
        Tokens { access: text(&tokens["access_token"]), refresh: text(&tokens["refresh_token"]) };
    Ok(Person { tokens, ..person })
}

/// Some send `"true"` instead of `true`.
fn is_true(value: &Value) -> bool {
    value.as_bool().unwrap_or(value.as_str() == Some("true"))
}

/// Without an email or a name that the site could not have either.
fn known(subject: String, email: Option<&str>, name: Option<&str>) -> Option<Person> {
    (!subject.is_empty()).then(|| Person {
        subject,
        email: email.and_then(|email| rules::email(email).ok()),
        name: name.and_then(|name| rules::name(name).ok()),
        tokens: Tokens::default(),
    })
}

fn of_kakao(own: &Value) -> Option<Person> {
    let account = &own["kakao_account"];
    let confirmed = is_true(&account["is_email_valid"]) && is_true(&account["is_email_verified"]);
    let name = account["name"].as_str().or(account["profile"]["nickname"].as_str());
    let email = account["email"].as_str().filter(|_| confirmed);
    known(own["id"].as_i64()?.to_string(), email, name)
}

/// Naver does not tell whether anyone has confirmed the email.
fn of_naver(own: &Value) -> Option<Person> {
    let own = &own["response"];
    known(text(&own["id"])?, own["email"].as_str(), own["name"].as_str())
}

fn claims(token: &str) -> Option<Value> {
    let payload = token.split('.').nth(1)?;
    serde_json::from_slice(&BASE64URL_NOPAD.decode(payload.as_bytes()).ok()?).ok()
}

fn of_id_token(app: &App, own: &Value, nonce: &str, now: i64) -> Option<Person> {
    let issuer = own["iss"].as_str()?;
    let is_theirs = match app.service {
        Service::Google => GOOGLE.contains(&issuer),
        _ => issuer == APPLE,
    };
    let is_for_us = own["aud"].as_str() == Some(&app.client_id)
        && own["nonce"].as_str() == Some(nonce)
        && own["exp"].as_i64()? > now;
    if !is_theirs || !is_for_us {
        return None;
    }
    let email = own["email"].as_str().filter(|_| is_true(&own["email_verified"]));
    known(text(&own["sub"])?, email, own["name"].as_str())
}

/// The name that Apple sends beside the code, the first time only.
pub(crate) fn name_from_apple(user: &str) -> Option<String> {
    let user: Value = serde_json::from_str(user).ok()?;
    let part = |key: &str| user["name"][key].as_str().unwrap_or_default().trim().to_string();
    let (first, last) = (part("firstName"), part("lastName"));
    // Korean names begin with the family name, without a space.
    let is_korean = |name: &str| name.chars().any(|letter| ('가'..='힣').contains(&letter));
    let name = if is_korean(&last) || is_korean(&first) {
        format!("{last}{first}")
    } else {
        format!("{first} {last}")
    };
    rules::name(&name).ok()
}

async fn renew(app: &App, endpoints: &Endpoints, refresh_token: &str) -> Answer<String> {
    let fields = [("grant_type", "refresh_token"), ("refresh_token", refresh_token)];
    text(&ask_token(app, endpoints, &fields).await?["access_token"]).ok_or(SocialError::Unexpected)
}

/// Use a token, as Google forgets those that nobody has used for six months.
pub(crate) async fn keep(app: &App, endpoints: &Endpoints, refresh_token: &str) {
    if let Err(error) = renew(app, endpoints, refresh_token).await {
        tracing::debug!(%error, service = app.service.name(), "Could not keep a token");
    }
}

/// End the connection between the person and the site at the service.
pub(crate) async fn end(app: &App, endpoints: &Endpoints, tokens: &Tokens) -> Answer<()> {
    let post = |fields: &[(&str, &str)]| {
        let request = CLIENT.post(&endpoints.end);
        request.header(CONTENT_TYPE, "application/x-www-form-urlencoded").body(form(fields))
    };
    let refresh = tokens.refresh.as_deref();
    let any = refresh.or(tokens.access.as_deref()).ok_or(SocialError::Unexpected)?;
    let fresh = async || match (&tokens.access, refresh) {
        (Some(token), _) => Ok(token.clone()),
        (None, Some(token)) => renew(app, endpoints, token).await,
        (None, None) => Err(SocialError::Unexpected),
    };
    match app.service {
        Service::Kakao => {
            answer(post(&[]).bearer_auth(fresh().await?)).await?;
        }
        Service::Google => {
            answer(post(&[("token", any)])).await?;
        }
        // Both answer without a body, also for a token that they do not know anymore.
        Service::Naver | Service::Apple => {
            let secret = client_secret(app)?;
            answer(post(&[
                ("client_id", &app.client_id),
                ("client_secret", &secret),
                ("token", any),
                ("token_type_hint", if refresh.is_some() { "refresh_token" } else { "access_token" }),
            ]))
            .await?;
        }
    }
    Ok(())
}

/// A service that believes what it is told: the code is what it says about the person.
#[cfg(test)]
pub(crate) mod pretend {
    use std::{
        collections::HashMap,
        sync::{Mutex, OnceLock},
    };

    use axum::{http::StatusCode, routing, Form, Json, Router};
    use data_encoding::HEXLOWER;

    use super::*;

    static ADDRESS: OnceLock<String> = OnceLock::new();
    static ENDED: Mutex<Vec<String>> = Mutex::new(vec![]);

    pub(crate) fn code(own: &Value) -> String {
        HEXLOWER.encode(own.to_string().as_bytes())
    }

    fn told(code: &str) -> Value {
        let code = code.strip_prefix("r-").unwrap_or(code);
        serde_json::from_slice(&HEXLOWER.decode(code.as_bytes()).unwrap()).unwrap()
    }

    /// Whether someone has asked to end this connection.
    pub(crate) fn has_ended(own: &Value) -> bool {
        ENDED.lock().unwrap().contains(&code(own))
    }

    fn end(token: &str) -> (StatusCode, Json<Value>) {
        if told(token)["stuck"] == true {
            return (StatusCode::BAD_REQUEST, Json(json!({ "error": "stuck" })));
        }
        ENDED.lock().unwrap().push(token.trim_start_matches("r-").to_string());
        (StatusCode::OK, Json(json!({})))
    }

    fn bearer(headers: &axum::http::HeaderMap) -> String {
        headers["authorization"].to_str().unwrap().replace("Bearer ", "")
    }

    async fn token(Form(asked): Form<HashMap<String, String>>) -> (StatusCode, Json<Value>) {
        match asked["grant_type"].as_str() {
            "authorization_code" => {
                let code = &asked["code"];
                let own = BASE64URL_NOPAD.encode(told(code).to_string().as_bytes());
                let answer = json!({
                    "access_token": code, "refresh_token": format!("r-{code}"),
                    "id_token": format!("head.{own}.sign"),
                });
                (StatusCode::OK, Json(answer))
            }
            "refresh_token" => {
                let token = asked["refresh_token"].strip_prefix("r-").unwrap();
                (StatusCode::OK, Json(json!({ "access_token": token })))
            }
            other => panic!("nobody asks for {other}"),
        }
    }

    fn serve() -> String {
        let (tell, address) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let runtime = tokio::runtime::Runtime::new().unwrap();
            runtime.block_on(async move {
                let person = |headers: axum::http::HeaderMap| async move { Json(told(&bearer(&headers))) };
                let ended = |headers: axum::http::HeaderMap, Form(asked): Form<HashMap<String, String>>| async move {
                    match asked.get("token") {
                        Some(token) => end(token),
                        None => end(&bearer(&headers)),
                    }
                };
                let router = Router::new()
                    .route("/token", routing::post(token))
                    .route("/me", routing::get(person))
                    .route("/end", routing::post(ended));
                let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
                tell.send(listener.local_addr().unwrap().to_string()).unwrap();
                axum::serve(listener, router).await.unwrap();
            });
        });
        format!("http://{}", address.recv().unwrap())
    }

    pub(crate) fn endpoints() -> Endpoints {
        let base = ADDRESS.get_or_init(serve);
        Endpoints {
            authorize: format!("{base}/authorize"),
            token: format!("{base}/token"),
            person: format!("{base}/me"),
            end: format!("{base}/end"),
        }
    }
}

#[cfg(test)]
mod tests {
    use rstest::rstest;

    use super::*;

    fn app(service: Service) -> App {
        App {
            service,
            client_id: "our-id".to_string(),
            secret: "our-secret".to_string(),
            team_id: "TEAM123456".to_string(),
            key_id: "KEY1234567".to_string(),
            callback: "https://cms.example.com/api/members/oauth/x".to_string(),
        }
    }

    type Known<'a> = Option<(&'a str, Option<&'a str>, Option<&'a str>)>;

    fn told(person: Option<&Person>) -> Known<'_> {
        person.map(|own| (own.subject.as_str(), own.email.as_deref(), own.name.as_deref()))
    }

    #[rstest]
    #[case::everything(json!({ "id": 12, "kakao_account": { "email": "sky@example.com", "is_email_valid": true, "is_email_verified": true, "name": "김하늘", "profile": { "nickname": "하늘" } } }), Some(("12", Some("sky@example.com"), Some("김하늘"))))]
    #[case::nobody_has_confirmed_it(json!({ "id": 12, "kakao_account": { "email": "sky@example.com", "is_email_valid": true, "is_email_verified": false, "profile": { "nickname": "하늘" } } }), Some(("12", None, Some("하늘"))))]
    #[case::only_who_it_is(json!({ "id": 12 }), Some(("12", None, None)))]
    #[case::nobody(json!({ "kakao_account": {} }), None)]
    fn people_of_kakao(#[case] own: Value, #[case] expected: Known<'_>) {
        assert_eq!(told(of_kakao(&own).as_ref()), expected);
    }

    #[rstest]
    #[case::everything(json!({ "response": { "id": "abc", "email": "sky@example.com", "name": "김하늘" } }), Some(("abc", Some("sky@example.com"), Some("김하늘"))))]
    #[case::no_address(json!({ "response": { "id": "abc", "email": "nothing" } }), Some(("abc", None, None)))]
    #[case::nobody(json!({ "response": { "id": "" } }), None)]
    fn people_of_naver(#[case] own: Value, #[case] expected: Known<'_>) {
        assert_eq!(told(of_naver(&own).as_ref()), expected);
    }

    #[rstest]
    #[case::google(Service::Google, json!({ "iss": "https://accounts.google.com" }), true)]
    #[case::google_without_https(Service::Google, json!({ "iss": "accounts.google.com" }), true)]
    #[case::apple(Service::Apple, json!({ "iss": "https://appleid.apple.com", "email_verified": "true" }), true)]
    #[case::the_other_one(Service::Apple, json!({ "iss": "https://accounts.google.com" }), false)]
    #[case::for_another_site(Service::Google, json!({ "iss": "accounts.google.com", "aud": "their-id" }), false)]
    #[case::of_another_visit(Service::Google, json!({ "iss": "accounts.google.com", "nonce": "old" }), false)]
    #[case::too_old(Service::Google, json!({ "iss": "accounts.google.com", "exp": 99 }), false)]
    fn id_tokens(#[case] service: Service, #[case] different: Value, #[case] is_right: bool) {
        let mut own = json!({
            "aud": "our-id", "nonce": "now", "exp": 200, "sub": "1.a", "email": "sky@example.com",
            "email_verified": true,
        });
        own.as_object_mut().unwrap().extend(different.as_object().unwrap().clone());
        let token = format!("head.{}.sign", BASE64URL_NOPAD.encode(own.to_string().as_bytes()));
        let person = of_id_token(&app(service), &claims(&token).unwrap(), "now", 100);
        assert_eq!(told(person.as_ref()), is_right.then_some(("1.a", Some("sky@example.com"), None)));
    }

    #[rstest]
    #[case::korean(r#"{"name":{"firstName":"하늘","lastName":"김"}}"#, Some("김하늘"))]
    #[case::english(r#"{"name":{"firstName":"Sky","lastName":"Kim"}}"#, Some("Sky Kim"))]
    #[case::only_one(r#"{"name":{"firstName":"Sky"}}"#, Some("Sky"))]
    #[case::hidden(r#"{"email":"sky@example.com"}"#, None)]
    #[case::broken("{", None)]
    fn names_from_apple(#[case] user: &str, #[case] expected: Option<&str>) {
        assert_eq!(name_from_apple(user).as_deref(), expected);
    }

    #[rstest]
    #[case::kakao(Service::Kakao, false, &[], &["scope", "prompt"])]
    #[case::kakao_again(Service::Kakao, true, &["prompt=login"], &[])]
    #[case::naver_again(Service::Naver, true, &["auth_type=reauthenticate"], &[])]
    #[case::google(Service::Google, false, &["scope=openid+email+profile", "nonce=n-1", "access_type=offline"], &[])]
    #[case::apple(Service::Apple, false, &["response_mode=form_post", "scope=name+email"], &[])]
    fn addresses_to_sign_in(
        #[case] service: Service,
        #[case] again: bool,
        #[case] has: &[&str],
        #[case] has_not: &[&str],
    ) {
        let url = authorize_url(&app(service), &service.endpoints(), "s&1", "n-1", again);
        assert!(url.starts_with("https://"));
        assert!(url.contains("state=s%261"), "{url}");
        assert!(url.contains("redirect_uri=https%3A%2F%2Fcms.example.com%2Fapi%2Fmembers%2Foauth%2Fx"));
        assert!(!url.contains("our-secret"));
        assert!(has.iter().all(|part| url.contains(part)), "{url}");
        assert!(!has_not.iter().any(|part| url.contains(part)), "{url}");
    }

    #[test]
    fn a_private_key_of_apple_has_to_sign() {
        assert!(!can_sign(&app(Service::Apple)));
        assert!(can_sign(&app(Service::Kakao)));
    }
}
