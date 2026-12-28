//! Boots the real binary and drives it over HTTP.
//!
//! Unit tests cover each rule in isolation; this exercises the assembled system:
//! plugin registration, migrations, the auth middleware, and the auth
//! routes all have to agree for these to pass.

use std::collections::{BTreeSet, HashMap};
use std::fmt::Write;
use std::fs::File;
use std::net::TcpListener;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use axum::{
    body::Bytes,
    extract::State,
    http::{HeaderMap, StatusCode},
    routing::post,
    Router,
};
use hmac::{Hmac, KeyInit, Mac};
use sea_orm::{ConnectionTrait, Database, DbBackend, Statement};
use serde_json::Value;
use sha2::Sha256;
use tempfile::TempDir;
use tokio::{
    process::{Child, Command},
    sync::mpsc,
    task::JoinHandle,
};

const ADMIN: &str = "admin";
const PASSWORD: &str = "system-test-password";
const SECRET: &str = "0123456789abcdef0123456789abcdef0123456789abcdef";

/// Kills the server even when an assertion unwinds the test.
struct Server {
    child: Child,
    base: String,
    _workdir: Arc<TempDir>,
}

#[derive(Debug)]
struct CapturedWebhook {
    headers: HeaderMap,
    body: Vec<u8>,
}

#[derive(Clone)]
struct WebhookReceiverState {
    captured: mpsc::UnboundedSender<CapturedWebhook>,
}

struct WebhookReceiver {
    url: String,
    captured: mpsc::UnboundedReceiver<CapturedWebhook>,
    task: JoinHandle<()>,
}

impl Drop for WebhookReceiver {
    fn drop(&mut self) {
        self.task.abort();
    }
}

async fn capture_webhook(
    State(state): State<WebhookReceiverState>,
    headers: HeaderMap,
    body: Bytes,
) -> StatusCode {
    let _ = state.captured.send(CapturedWebhook {
        headers,
        body: body.to_vec(),
    });
    StatusCode::NO_CONTENT
}

async fn start_webhook_receiver() -> WebhookReceiver {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
        .await
        .expect("bind webhook receiver");
    let address = listener.local_addr().expect("webhook receiver address");
    let (captured, receiver) = mpsc::unbounded_channel();
    let state = WebhookReceiverState { captured };
    let task = tokio::spawn(async move {
        axum::serve(
            listener,
            Router::new()
                .route("/hook", post(capture_webhook))
                .with_state(state),
        )
        .await
        .expect("serve webhook receiver");
    });
    WebhookReceiver {
        url: format!("http://{address}/hook"),
        captured: receiver,
        task,
    }
}

fn webhook_signature(secret: &str, body: &[u8]) -> String {
    let mut mac = Hmac::<Sha256>::new_from_slice(secret.as_bytes()).expect("HMAC key");
    mac.update(body);
    mac.finalize()
        .into_bytes()
        .iter()
        .fold(String::with_capacity(64), |mut output, byte| {
            let _ = write!(output, "{byte:02x}");
            output
        })
}

impl Drop for Server {
    fn drop(&mut self) {
        let _ = self.child.start_kill();
    }
}

/// Ports already handed to a server in this run.
static CLAIMED_PORTS: Mutex<BTreeSet<u16>> = Mutex::new(BTreeSet::new());

/// A free port no other test in this run was given.
///
/// The probe closes before the server binds, so the system may offer the same
/// port again in between. Two tests would then share one server.
fn free_port() -> u16 {
    loop {
        let listener = TcpListener::bind("127.0.0.1:0").expect("bind ephemeral port");
        let port = listener.local_addr().expect("read bound port").port();
        if CLAIMED_PORTS.lock().expect("claimed ports").insert(port) {
            return port;
        }
    }
}

async fn start() -> Server {
    start_with(&[
        ("YEOLLIN_ADMIN_USERNAME", ADMIN),
        ("YEOLLIN_ADMIN_PASSWORD", PASSWORD),
    ])
    .await
}

async fn start_with(environment: &[(&str, &str)]) -> Server {
    let workdir = TempDir::new().expect("temp working directory");
    start_in(Arc::new(workdir), environment).await
}

async fn start_in(workdir: Arc<TempDir>, environment: &[(&str, &str)]) -> Server {
    for _ in 0..3 {
        if let Some(server) = try_start(workdir.clone(), environment).await {
            return server;
        }
    }

    panic!("server exited before it became ready");
}

/// Stop a server, change its database, and start it again on the same files.
async fn restart_after(server: Server, statements: &[&str]) -> Server {
    restart_with(server, statements, &[]).await
}

/// The same with another environment.
async fn restart_with(
    mut server: Server,
    statements: &[&str],
    environment: &[(&str, &str)],
) -> Server {
    server.child.kill().await.expect("stop server");
    let database = Database::connect(server.writable_database_url())
        .await
        .unwrap();
    for statement in statements {
        database.execute_unprepared(statement).await.unwrap();
    }
    database.close().await.unwrap();
    start_in(server._workdir.clone(), environment).await
}

/// Start a server, or return `None` when it exits early, as it does when
/// something else took its port first.
async fn try_start(workdir: Arc<TempDir>, environment: &[(&str, &str)]) -> Option<Server> {
    let port = free_port();
    let log = File::create(workdir.path().join("server.log")).expect("server log");

    let child = Command::new(env!("CARGO_BIN_EXE_example-app"))
        .current_dir(workdir.path())
        .env("PORT", port.to_string())
        .env("JWT_SECRET", SECRET)
        .env("NO_COLOR", "1")
        .env_remove("RUST_LOG")
        .env_remove("YEOLLIN_ADMIN_USERNAME")
        .env_remove("YEOLLIN_ADMIN_PASSWORD")
        .env_remove("YEOLLIN_SETUP_KEY")
        .env_remove("YEOLLIN_DEV_PROXY")
        .env_remove("YEOLLIN_TRUSTED_PROXIES")
        .envs(environment.iter().copied())
        .stdout(log.try_clone().expect("server log"))
        .stderr(log)
        .kill_on_drop(true)
        .spawn()
        .expect("spawn example-app");

    let mut server = Server {
        child,
        base: format!("http://127.0.0.1:{port}"),
        _workdir: workdir,
    };

    // Whatever else holds the port may accept the connection and never answer.
    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(2))
        .build()
        .expect("health client");
    for _ in 0..120 {
        if server.child.try_wait().expect("server status").is_some() {
            return None;
        }
        if let Ok(response) = client.get(server.url("/health")).send().await {
            if response.status().is_success() {
                return Some(server);
            }
        }
        tokio::time::sleep(Duration::from_millis(250)).await;
    }

    panic!("server did not become ready");
}

impl Server {
    fn url(&self, path: &str) -> String {
        format!("{}{path}", self.base)
    }

    /// Everything the server has logged since it started.
    fn log(&self) -> String {
        std::fs::read_to_string(self._workdir.path().join("server.log")).expect("server log")
    }

    fn database_url(&self) -> String {
        let path = self
            ._workdir
            .path()
            .join("db.sqlite")
            .to_string_lossy()
            .replace('\\', "/");
        format!("sqlite://{path}?mode=ro")
    }

    fn writable_database_url(&self) -> String {
        self.database_url().replace("mode=ro", "mode=rw")
    }
}

async fn login_as(
    client: &reqwest::Client,
    server: &Server,
    username: &str,
    password: &str,
) -> reqwest::Response {
    client
        .post(server.url("/api/auth/login"))
        .json(&serde_json::json!({ "username": username, "password": password }))
        .send()
        .await
        .expect("login request")
}

async fn login(client: &reqwest::Client, server: &Server, password: &str) -> reqwest::Response {
    login_as(client, server, ADMIN, password).await
}

async fn admin_token(client: &reqwest::Client, server: &Server) -> String {
    let tokens: Value = login(client, server, PASSWORD).await.json().await.unwrap();
    tokens["access_token"]
        .as_str()
        .expect("access token")
        .to_string()
}

#[tokio::test]
async fn assembled_system_enforces_authentication() {
    let server = start().await;
    // Not followed: once the frontend is built, the sign-in page answers 200.
    let client = reqwest::Client::builder()
        .redirect(reqwest::redirect::Policy::none())
        .build()
        .unwrap();

    let health = client.get(server.url("/health")).send().await.unwrap();
    assert!(health.status().is_success(), "health must be public");

    let protected = client.get(server.url("/api/menus")).send().await.unwrap();
    assert_eq!(protected.status(), 401, "API must reject anonymous callers");

    // The suffix that previously reached a handler without authentication.
    let bypass = client
        .get(server.url("/api/example-memo-plugin/1.ico"))
        .send()
        .await
        .unwrap();
    assert_ne!(
        bypass.status(),
        400,
        "`.ico` suffix must not reach a route handler"
    );

    // Dev-only Vite paths must not be exempt outside dev mode.
    let dev_asset = client
        .get(server.url("/src/app/page.tsx"))
        .send()
        .await
        .unwrap();
    assert_ne!(
        dev_asset.status(),
        200,
        "dev asset paths must not bypass auth"
    );

    // Prefix widening: /health is public, /healthz is not.
    let widened = client.get(server.url("/healthz")).send().await.unwrap();
    assert_ne!(widened.status(), 200, "prefix must not widen public access");
}

#[tokio::test]
async fn assembled_system_rotates_and_revokes_refresh_tokens() {
    let server = start().await;
    let client = reqwest::Client::new();

    let rejected = login(&client, &server, "not-the-password").await;
    assert_eq!(rejected.status(), 401);

    let accepted = login(&client, &server, PASSWORD).await;
    assert_eq!(accepted.status(), 200);
    let tokens: Value = accepted.json().await.unwrap();

    let access = tokens["access_token"].as_str().expect("access token");
    let refresh = tokens["refresh_token"].as_str().expect("refresh token");
    assert!(
        !refresh.contains('.'),
        "refresh token must be opaque, not a JWT"
    );

    let me = client
        .get(server.url("/api/auth/me"))
        .bearer_auth(access)
        .send()
        .await
        .unwrap();
    assert_eq!(me.status(), 200);
    let identity: Value = me.json().await.unwrap();
    assert_eq!(identity["username"], ADMIN);

    let rotated: Value = client
        .post(server.url("/api/auth/refresh"))
        .json(&serde_json::json!({ "refresh_token": refresh }))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    let next = rotated["refresh_token"].as_str().expect("rotated token");
    assert_ne!(next, refresh, "refresh must rotate");

    let replayed = client
        .post(server.url("/api/auth/refresh"))
        .json(&serde_json::json!({ "refresh_token": refresh }))
        .send()
        .await
        .unwrap();
    assert_eq!(
        replayed.status(),
        401,
        "a spent refresh token must not work"
    );

    let logout = client
        .post(server.url("/api/auth/logout"))
        .json(&serde_json::json!({ "refresh_token": next }))
        .send()
        .await
        .unwrap();
    assert_eq!(logout.status(), 200);

    let after_logout = client
        .post(server.url("/api/auth/refresh"))
        .json(&serde_json::json!({ "refresh_token": next }))
        .send()
        .await
        .unwrap();
    assert_eq!(after_logout.status(), 401, "logout must revoke the session");
}

/// What a browser sends back after an answer with a session.
fn kept_cookies(answer: &reqwest::Response) -> String {
    let cookies = answer.headers().get_all("set-cookie").iter().map(|own| own.to_str().unwrap());
    let cookies: Vec<_> = cookies.collect();
    assert_eq!(cookies.len(), 2, "{cookies:?}");
    for cookie in &cookies {
        assert!(cookie.contains("; HttpOnly; SameSite=Lax; Secure"), "{cookie}");
    }
    cookies.iter().filter_map(|own| own.split(';').next()).collect::<Vec<_>>().join("; ")
}

/// A script that gets into a page of the admin finds no token there.
#[tokio::test]
async fn assembled_system_keeps_the_tokens_of_browsers_in_cookies() {
    let server = start().await;
    let client = reqwest::Client::new();
    let send = |path: &str, cookies: &str, body: Value| {
        let request = client.post(server.url(path)).header("origin", "https://admin.example.com");
        request.header("yeollin-session", "cookie").header("cookie", cookies).json(&body).send()
    };
    let me = |cookies: &str| client.get(server.url("/api/auth/me")).header("cookie", cookies).send();
    let nothing = || serde_json::json!({});

    let credentials = serde_json::json!({ "username": ADMIN, "password": PASSWORD });
    let accepted = send("/api/auth/login", "", credentials).await.unwrap();
    assert_eq!(accepted.status(), 200);
    let first = kept_cookies(&accepted);
    let told: Value = accepted.json().await.unwrap();
    assert!(told.get("access_token").is_none() && told.get("refresh_token").is_none(), "{told}");
    assert_eq!(me(&first).await.unwrap().status(), 200);

    let renewed = send("/api/auth/refresh", &first, nothing()).await.unwrap();
    assert_eq!(renewed.status(), 200);
    let second = kept_cookies(&renewed);
    assert_ne!(first, second);
    let told: Value = renewed.json().await.unwrap();
    assert!(told.get("access_token").is_none() && told.get("refresh_token").is_none(), "{told}");
    assert_eq!(send("/api/auth/refresh", &first, nothing()).await.unwrap().status(), 401);

    let change = serde_json::json!({ "currentPassword": PASSWORD, "newPassword": "another-secret-7" });
    let changed = send("/api/auth/password", &second, change).await.unwrap();
    assert_eq!(changed.status(), 200);
    let third = kept_cookies(&changed);

    let left = send("/api/auth/logout", &third, nothing()).await.unwrap();
    assert_eq!(left.status(), 200);
    assert_eq!(kept_cookies(&left), "access_token=; refresh_token=");
    assert_eq!(me(&third).await.unwrap().status(), 401);
    assert_eq!(send("/api/auth/refresh", "", nothing()).await.unwrap().status(), 401);
}

#[tokio::test]
async fn assembled_system_enforces_role_on_admin_routes() {
    let server = start().await;
    let client = reqwest::Client::new();

    let anonymous = client
        .get(server.url("/api/auth/users"))
        .send()
        .await
        .unwrap();
    assert_eq!(anonymous.status(), 401, "the roster must not be public");

    let tokens: Value = login(&client, &server, PASSWORD)
        .await
        .json()
        .await
        .unwrap();
    let access = tokens["access_token"].as_str().expect("access token");

    let admin = client
        .get(server.url("/api/auth/users"))
        .bearer_auth(access)
        .send()
        .await
        .unwrap();
    assert_eq!(admin.status(), 200, "the seeded administrator may read it");

    let roster: Value = admin.json().await.unwrap();
    assert_eq!(roster["total"], 1);
    assert_eq!(roster["users"][0]["username"], ADMIN);
    assert_eq!(roster["users"][0]["role"], "admin");
    assert!(
        roster["users"][0].get("passwordHash").is_none(),
        "a password hash must never leave the server"
    );
}

#[tokio::test]
async fn assembled_system_validates_and_persists_plugin_settings() {
    let server = start().await;
    let client = reqwest::Client::new();

    let anonymous = client
        .get(server.url("/api/example-plugin/settings"))
        .send()
        .await
        .unwrap();
    assert_eq!(anonymous.status(), 401, "settings must not be public");

    let token = admin_token(&client, &server).await;
    let defaults: Value = client
        .get(server.url("/api/example-plugin/settings"))
        .bearer_auth(&token)
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(defaults["homepageMessage"], "");
    assert_eq!(defaults["maintenanceMode"], false);

    let updated = serde_json::json!({
        "homepageMessage": "Configured",
        "maintenanceMode": true,
    });
    let saved = client
        .patch(server.url("/api/example-plugin/settings"))
        .bearer_auth(&token)
        .json(&updated)
        .send()
        .await
        .unwrap();
    assert_eq!(saved.status(), 200);
    assert_eq!(saved.json::<Value>().await.unwrap(), updated);

    let persisted: Value = client
        .get(server.url("/api/example-plugin/settings"))
        .bearer_auth(&token)
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(persisted, updated);

    add_user(&client, &server, &token, "settingsreader").await;

    let user_tokens: Value = login_as(&client, &server, "settingsreader", PASSWORD)
    .await
    .json()
    .await
    .unwrap();
    let denied = client
        .get(server.url("/api/example-plugin/settings"))
        .bearer_auth(user_tokens["access_token"].as_str().unwrap())
        .send()
        .await
        .unwrap();
    assert_eq!(denied.status(), 403, "settings require the admin role");
}

#[tokio::test]
async fn assembled_system_commits_memo_events_to_the_outbox() {
    let server = start().await;
    let client = reqwest::Client::new();
    let token = admin_token(&client, &server).await;

    let created = client
        .post(server.url("/api/example-memo-plugin"))
        .bearer_auth(&token)
        .json(&serde_json::json!({
            "title": "Transactional event",
            "content": "The event must commit with this memo",
        }))
        .send()
        .await
        .unwrap();
    assert_eq!(created.status(), 200);
    let memo: Value = created.json().await.unwrap();

    let db = Database::connect(server.database_url()).await.unwrap();
    let row = db
        .query_one_raw(Statement::from_string(
            DbBackend::Sqlite,
            "SELECT name, payload FROM events ORDER BY id DESC LIMIT 1",
        ))
        .await
        .unwrap()
        .expect("memo write must leave an outbox event");
    let name: String = row.try_get("", "name").unwrap();
    let payload: Value = row.try_get("", "payload").unwrap();

    assert_eq!(name, "memo.created");
    assert_eq!(payload["memo"]["id"], memo["id"]);
    assert_eq!(payload["memo"]["title"], "Transactional event");
}

/// Only the answer may get lost, and someone presses the button again.
#[tokio::test]
async fn assembled_system_makes_a_memo_once() {
    let server = start().await;
    let client = reqwest::Client::new();
    let token = admin_token(&client, &server).await;
    let send = async |title: &str| {
        let request = client
            .post(server.url("/api/example-memo-plugin"))
            .bearer_auth(&token)
            .header("Idempotency-Key", "0123456789abcdef")
            .json(&serde_json::json!({ "title": title, "content": "Bring the notes" }));
        let response = request.send().await.unwrap();
        (response.status().as_u16(), response.json::<Value>().await.unwrap())
    };
    let (status, blank) = send("  ").await;
    assert_eq!((status, &blank["problems"]["title"]), (400, &"missing".into()));
    let (status, memo) = send(" Meeting ").await;
    assert_eq!((status, &memo["title"]), (200, &"Meeting".into()));
    let (status, again) = send("Meeting").await;
    assert_eq!((status, &again["code"]), (409, &"ALREADY_MADE".into()));
    assert_eq!(again["madeId"], memo["id"].to_string());
}

#[tokio::test]
async fn assembled_system_exposes_only_audited_events_to_admins() {
    let server = start().await;
    let client = reqwest::Client::new();

    let anonymous = client
        .get(server.url("/api/audit-log"))
        .send()
        .await
        .unwrap();
    assert_eq!(anonymous.status(), 401, "audit history must not be public");

    let token = admin_token(&client, &server).await;
    let created: Value = client
        .post(server.url("/api/example-memo-plugin"))
        .bearer_auth(&token)
        .json(&serde_json::json!({
            "title": "Audited memo",
            "content": "Only explicitly audited events belong in this view",
        }))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();

    let listed: Value = client
        .get(server.url("/api/audit-log?eventName=memo.created"))
        .bearer_auth(&token)
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(listed["total"], 1);
    assert_eq!((&listed["accessYears"], &listed["changeYears"]), (&1.into(), &3.into()));
    assert_eq!(listed["events"][0]["name"], "memo.created");
    assert_eq!(listed["events"][0]["payload"]["memo"]["id"], created["id"]);
    // The activity log has no entry for this plugin and goes by the last word of the name.
    assert_eq!(listed["events"][0]["action"], "created");
    for (action, found) in [("created", true), ("deleted", false)] {
        let path = format!("/api/audit-log?kind=change&action={action}");
        let log = client.get(server.url(&path)).bearer_auth(&token).send().await.unwrap();
        let log: Value = log.json().await.unwrap();
        let mut names = log["events"].as_array().unwrap().iter().map(|event| &event["name"]);
        assert_eq!(names.any(|name| name == "memo.created"), found, "{action}: {log}");
    }

    let exact_filter: Value = client
        .get(server.url("/api/audit-log?eventName=memo"))
        .bearer_auth(&token)
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(exact_filter["total"], 0, "event filters must match exactly");

    let invalid_settings = client
        .patch(server.url("/api/audit-log/settings"))
        .bearer_auth(&token)
        .json(&serde_json::json!({ "accessYears": 1, "changeYears": 1 }))
        .send()
        .await
        .unwrap();
    assert_eq!(invalid_settings.status(), 400);

    add_user(&client, &server, &token, "auditreader").await;

    let user_tokens: Value = login_as(&client, &server, "auditreader", PASSWORD)
        .await
        .json()
        .await
        .unwrap();
    let denied = client
        .get(server.url("/api/audit-log"))
        .bearer_auth(user_tokens["access_token"].as_str().unwrap())
        .send()
        .await
        .unwrap();
    assert_eq!(
        denied.status(),
        403,
        "audit payloads require the admin role"
    );
}

#[tokio::test]
async fn assembled_system_uploads_serves_and_deletes_runtime_media() {
    let server = start().await;
    let client = reqwest::Client::new();

    let anonymous_list = client.get(server.url("/api/media")).send().await.unwrap();
    assert_eq!(anonymous_list.status(), 401, "the media index is protected");

    let invalid_reference = client
        .get(server.url("/api/media/file?reference=media:not-valid"))
        .send()
        .await
        .unwrap();
    assert_eq!(
        invalid_reference.status(),
        404,
        "the fixed serving route must be public"
    );
    let widened = client
        .get(server.url("/api/media/file/extra?reference=media:not-valid"))
        .send()
        .await
        .unwrap();
    assert_eq!(
        widened.status(),
        401,
        "public API declarations must match the whole path"
    );

    let token = admin_token(&client, &server).await;
    let rejected = client
        .post(server.url("/api/media"))
        .bearer_auth(&token)
        .multipart(
            reqwest::multipart::Form::new().part(
                "file",
                reqwest::multipart::Part::bytes(b"plain text".to_vec())
                    .file_name("notes.txt")
                    .mime_str("text/plain")
                    .unwrap(),
            ),
        )
        .send()
        .await
        .unwrap();
    assert_eq!(
        rejected.status(),
        415,
        "MIME is determined from the file signature"
    );

    let png = b"\x89PNG\r\n\x1a\nmedia-system-test".to_vec();
    let uploaded = client
        .post(server.url("/api/media"))
        .bearer_auth(&token)
        .multipart(
            reqwest::multipart::Form::new().part(
                "file",
                reqwest::multipart::Part::bytes(png.clone())
                    .file_name("qa-image.png")
                    .mime_str("image/png")
                    .unwrap(),
            ),
        )
        .send()
        .await
        .unwrap();
    assert_eq!(uploaded.status(), 200);
    let media: Value = uploaded.json().await.unwrap();
    let id = media["id"].as_str().expect("media id");
    let reference = media["reference"].as_str().expect("media reference");
    let url = media["url"].as_str().expect("public media URL");
    assert_eq!(reference, format!("media:{id}"));
    assert_eq!(id.len(), 32);
    assert!(id.chars().all(|character| character.is_ascii_hexdigit()));
    assert_eq!(media["mimeType"], "image/png");
    assert_eq!(media["originalName"], "qa-image.png");

    let object_path = server
        ._workdir
        .path()
        .join("storage")
        .join("media")
        .join("objects")
        .join(&id[..2])
        .join(id);
    assert!(
        object_path.is_file(),
        "upload bytes must live outside the bundle"
    );

    let served = client.get(server.url(url)).send().await.unwrap();
    assert_eq!(served.status(), 200);
    assert_eq!(served.headers()["content-type"], "image/png");
    assert_eq!(served.headers()["x-content-type-options"], "nosniff");
    assert_eq!(served.bytes().await.unwrap().as_ref(), png.as_slice());

    let listed: Value = client
        .get(server.url("/api/media"))
        .bearer_auth(&token)
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(listed["total"], 1);
    assert_eq!(listed["media"][0]["reference"], reference);

    let saved_limit = client
        .patch(server.url("/api/media/settings"))
        .bearer_auth(&token)
        .json(&serde_json::json!({ "maxUploadMegabytes": 1 }))
        .send()
        .await
        .unwrap();
    assert_eq!(saved_limit.status(), 200);
    let mut oversized_png = vec![0_u8; 1024 * 1024 + 1];
    oversized_png[..8].copy_from_slice(b"\x89PNG\r\n\x1a\n");
    let oversized = client
        .post(server.url("/api/media"))
        .bearer_auth(&token)
        .multipart(
            reqwest::multipart::Form::new().part(
                "file",
                reqwest::multipart::Part::bytes(oversized_png)
                    .file_name("oversized.png")
                    .mime_str("image/png")
                    .unwrap(),
            ),
        )
        .send()
        .await
        .unwrap();
    assert_eq!(oversized.status(), 413, "the typed setting lowers the cap");

    let audit: Value = client
        .get(server.url("/api/audit-log?eventName=media.uploaded"))
        .bearer_auth(&token)
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(audit["total"], 1);
    assert_eq!(
        audit["events"][0]["payload"]["media"]["reference"],
        reference
    );

    let known: Value = client
        .get(server.url(&format!("/api/media/{id}")))
        .bearer_auth(&token)
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(known["id"], id);
    assert!(known["sizeBytes"].as_i64().unwrap() > 0);

    let deleted = client
        .delete(server.url(&format!("/api/media/{id}")))
        .bearer_auth(&token)
        .send()
        .await
        .unwrap();
    assert_eq!(deleted.status(), 200);
    let gone = client.get(server.url(url)).send().await.unwrap();
    assert_eq!(gone.status(), 404);
    assert!(object_path.is_file(), "the file may come back from the trash");

    let purged = client
        .post(server.url("/api/trash/purge"))
        .bearer_auth(&token)
        .json(&serde_json::json!({ "ids": [id] }))
        .send()
        .await
        .unwrap();
    assert_eq!(purged.status(), 200);
    assert!(!object_path.exists(), "purging must reclaim the runtime object");
}

#[tokio::test]
async fn assembled_system_shows_the_logos_of_the_site() {
    use reqwest::Method;

    let server = start().await;
    let client = reqwest::Client::new();
    let admin = admin_token(&client, &server).await;
    let png = |height: u32| {
        let mut file = b"\x89PNG\r\n\x1a\n\0\0\0\x0dIHDR".to_vec();
        file.extend(320_u32.to_be_bytes());
        file.extend(height.to_be_bytes());
        file
    };
    let upload = async |background: &str, name: &str, bytes: Vec<u8>, token: &str| {
        let part = reqwest::multipart::Part::bytes(bytes).file_name(name.to_string());
        let response = client
            .put(server.url(&format!("/api/site/logos/{background}")))
            .multipart(reqwest::multipart::Form::new().part("file", part))
            .bearer_auth(token)
            .send()
            .await
            .unwrap();
        (response.status().as_u16(), response.json::<Value>().await.unwrap_or_default())
    };
    let public_site = async || {
        let answer = client.get(server.url("/api/site/public")).send().await.unwrap();
        answer.json::<Value>().await.unwrap()
    };
    assert_eq!(public_site().await["logoLight"], Value::Null);

    // Only what fits is taken, and only from administrators of the settings.
    for (file, code) in [
        (b"GIF89a".to_vec(), "LOGO_NOT_PNG"),
        (png(79), "LOGO_TOO_LOW"),
        ([png(80), vec![0; 2 * 1024 * 1024]].concat(), "LOGO_TOO_LARGE"),
    ] {
        assert_eq!(upload("light", "logo.png", file, &admin).await.1["code"], code);
    }
    add_user(&client, &server, &admin, "haneul").await;
    let (member, _) = sign_in(&client, &server, "haneul").await;
    assert_eq!(upload("light", "logo.png", png(80), &member).await.0, 403);
    assert_eq!(upload("blue", "logo.png", png(80), &admin).await.0, 400);

    let (code, logos) = upload("light", "logo-light.png", png(80), &admin).await;
    assert_eq!((code, &logos["light"]["fileName"]), (200, &"logo-light.png".into()), "{logos}");
    let site = public_site().await;
    assert_eq!((&site["logoLight"]["width"], &site["logoLight"]["height"]), (&320.into(), &80.into()));
    assert_eq!(site["logoDark"], Value::Null, "the browser decides what stands in for it");
    let first = server.url(site["logoLight"]["url"].as_str().unwrap());

    // Anyone can see it, until another one takes its place.
    let shown = client.get(&first).send().await.unwrap();
    assert_eq!(shown.status(), 200);
    assert_eq!(shown.headers()["content-type"], "image/png");
    assert!(shown.headers()["cache-control"].to_str().unwrap().contains("immutable"));
    assert_eq!(shown.bytes().await.unwrap(), png(80));
    assert_eq!(upload("light", "logo-2027.png", png(160), &admin).await.0, 200);
    assert_eq!(client.get(&first).send().await.unwrap().status(), 404);

    let delete = client
        .request(Method::DELETE, server.url("/api/site/logos/light"))
        .bearer_auth(&admin)
        .send()
        .await
        .unwrap();
    assert_eq!(delete.status(), 200);
    assert_eq!(public_site().await["logoLight"], Value::Null);

    // The activity log tells each step, but not what was refused.
    let log = client
        .get(server.url("/api/audit-log?kind=change&action=settingsChanged"))
        .bearer_auth(&admin)
        .send()
        .await
        .unwrap()
        .json::<Value>()
        .await
        .unwrap();
    let changes: Vec<_> = log["events"]
        .as_array()
        .unwrap()
        .iter()
        .map(|event| &event["payload"]["changes"][0])
        .filter(|change| change["key"] == "logoLight")
        .map(|change| (change["before"].as_str().unwrap(), change["after"].as_str().unwrap()))
        .collect();
    assert_eq!(
        changes,
        [("logo-2027.png", ""), ("logo-light.png", "logo-2027.png"), ("", "logo-light.png")]
    );
}

#[tokio::test]
async fn assembled_system_keeps_documents_and_tells_where_files_are_used() {
    let server = start().await;
    let client = reqwest::Client::new();
    let token = admin_token(&client, &server).await;
    let answer = async |request: reqwest::RequestBuilder| {
        let response = request.bearer_auth(&token).send().await.unwrap();
        (response.status().as_u16(), response.json::<Value>().await.unwrap_or_default())
    };
    let upload = async |name: &str, mime: &str, bytes: &[u8]| {
        let file = reqwest::multipart::Part::bytes(bytes.to_vec())
            .file_name(name.to_string())
            .mime_str(mime)
            .unwrap();
        let form = reqwest::multipart::Form::new().part("file", file);
        answer(client.post(server.url("/api/media")).multipart(form)).await
    };
    let png = b"\x89PNG\r\n\x1a\nimage";
    let pdf = b"%PDF-1.7 document";
    let (code, image) = upload("본관 전경.png", "image/png", png).await;
    assert_eq!(code, 200, "{image}");
    let (code, document) = upload("사업계획서.pdf", "application/x-pdf", pdf).await;
    assert_eq!(code, 200, "computers name the type of a document differently: {document}");
    assert_eq!(document["mimeType"], "application/pdf");
    assert_eq!(upload("본관.png", "image/png", pdf).await.0, 415);

    for (query, names, bytes) in [
        ("", vec!["사업계획서.pdf", "본관 전경.png"], png.len() + pdf.len()),
        ("?kind=image", vec!["본관 전경.png"], png.len()),
        ("?kind=document", vec!["사업계획서.pdf"], pdf.len()),
        ("?kind=document&search=본관", vec![], 0),
    ] {
        let (_, list) = answer(client.get(server.url(&format!("/api/media{query}")))).await;
        let found: Vec<_> = list["media"]
            .as_array()
            .unwrap()
            .iter()
            .map(|file| file["originalName"].as_str().unwrap())
            .collect();
        assert_eq!(found, names, "{query}");
        assert_eq!(list["total"], names.len(), "{query}");
        assert_eq!(list["totalBytes"], bytes, "{query}");
    }

    let limits = async |image: u32, document: u32| {
        let body = serde_json::json!({
            "maxUploadMegabytes": image, "maxDocumentMegabytes": document,
        });
        answer(client.patch(server.url("/api/media/settings")).json(&body)).await.0
    };
    assert_ne!(limits(5, 51).await, 200);
    assert_eq!(limits(1, 2).await, 200);
    let of_size = |start: &[u8], megabytes: usize| {
        let mut bytes = start.to_vec();
        bytes.resize(megabytes * 1024 * 1024 + 1, 0);
        bytes
    };
    assert_eq!(upload("큰 그림.png", "image/png", &of_size(png, 1)).await.0, 413);
    assert_eq!(upload("큰 문서.pdf", "application/pdf", &of_size(pdf, 2)).await.0, 413);
    let (code, large) = upload("문서.pdf", "application/pdf", &of_size(pdf, 1)).await;
    assert_eq!(code, 200, "documents may be larger than images: {large}");
    let (_, list) = answer(client.get(server.url("/api/media"))).await;
    assert_eq!((&list["maxUploadMegabytes"], &list["maxDocumentMegabytes"]), (&1.into(), &2.into()));

    let served = client
        .get(server.url(document["url"].as_str().unwrap()))
        .send()
        .await
        .unwrap();
    let disposition = served.headers()["content-disposition"].to_str().unwrap();
    assert!(disposition.starts_with("inline; filename*=UTF-8''%EC%82%AC"), "{disposition}");
    assert_eq!(served.headers()["cache-control"], "public, no-cache");

    // A kept copy is asked about every time, and is worth nothing once the file
    // is deleted.
    let (_, short) = upload("잠깐.pdf", "application/pdf", pdf).await;
    let open = async |tag: Option<&str>| {
        let mut request = client.get(server.url(short["url"].as_str().unwrap()));
        if let Some(tag) = tag {
            request = request.header("if-none-match", tag);
        }
        request.send().await.unwrap()
    };
    let tag = open(None).await.headers()["etag"].to_str().unwrap().to_string();
    let kept = open(Some(&tag)).await;
    assert_eq!((kept.status().as_u16(), &kept.headers()["etag"]), (304, &tag.parse().unwrap()));
    assert!(kept.bytes().await.unwrap().is_empty());
    let address = format!("/api/media/{}", short["id"].as_str().unwrap());
    assert_eq!(answer(client.delete(server.url(&address))).await.0, 200);
    assert_eq!(open(Some(&tag)).await.status(), 404);

    let path = |file: &Value| server.url(&format!("/api/media/{}", file["id"].as_str().unwrap()));
    let describe = async |file: &Value, text: &str| {
        let body = serde_json::json!({ "altText": text });
        answer(client.patch(path(file)).json(&body)).await
    };
    let (code, described) = describe(&image, "  본관 건물 정면 ").await;
    assert_eq!((code, &described["altText"]), (200, &"본관 건물 정면".into()));
    assert_eq!(describe(&image, &"가".repeat(241)).await.0, 400);
    assert_eq!(describe(&document, "사업계획서").await.0, 400);
    let (_, audit) = answer(client.get(server.url("/api/audit-log?eventName=media.updated"))).await;
    assert_eq!(audit["total"], 1);

    let uses = async |file: &Value| {
        let (code, found) = answer(client.get(format!("{}/uses", path(file)))).await;
        assert_eq!(code, 200, "{found}");
        found["uses"].clone()
    };
    assert_eq!(uses(&image).await, serde_json::json!([]));
    let body = format!(r#"<p><img src="{}" alt="본관"></p>"#, image["reference"].as_str().unwrap());
    let page = serde_json::json!({
        "title": "오시는 길", "slug": "map",
        "fields": { "excerpt": "", "body": { "html": body }, "heroImage": null },
    });
    let (code, page) = answer(client.post(server.url("/api/content/pages")).json(&page)).await;
    assert_eq!(code, 200, "{page}");
    assert_eq!(
        uses(&image).await,
        serde_json::json!([{ "collection": "pages", "id": page["id"], "title": "오시는 길" }])
    );
    assert_eq!(uses(&document).await, serde_json::json!([]));
}

#[tokio::test]
async fn assembled_system_manages_typed_content_publication() {
    let server = start().await;
    let client = reqwest::Client::new();

    let protected = client
        .get(server.url("/api/content/pages"))
        .send()
        .await
        .unwrap();
    assert_eq!(
        protected.status(),
        401,
        "collection management is protected"
    );

    let absent_public = client
        .get(server.url("/api/content/pages/published?slug=first-page"))
        .send()
        .await
        .unwrap();
    assert_eq!(
        absent_public.status(),
        404,
        "the fixed published endpoint is public even before content exists"
    );
    let widened = client
        .get(server.url("/api/content/pages/published/extra?slug=first-page"))
        .send()
        .await
        .unwrap();
    assert_eq!(
        widened.status(),
        401,
        "the public content path must match exactly"
    );

    let token = admin_token(&client, &server).await;
    let invalid = client
        .post(server.url("/api/content/pages"))
        .bearer_auth(&token)
        .json(&serde_json::json!({
            "title": "Invalid page",
            "slug": "invalid-page",
            "fields": {
                "excerpt": "Bad media reference",
                "body": "This should be rejected.",
                "heroImage": "../../secrets",
            },
        }))
        .send()
        .await
        .unwrap();
    assert_eq!(invalid.status(), 400, "typed field validation must run");

    let created = client
        .post(server.url("/api/content/pages"))
        .bearer_auth(&token)
        .json(&serde_json::json!({
            "title": "First page",
            "slug": "First_page",
            "fields": {
                "excerpt": "A typed first page",
                "body": "Draft body",
                "heroImage": null,
            },
        }))
        .send()
        .await
        .unwrap();
    assert_eq!(created.status(), 200);
    let first: Value = created.json().await.unwrap();
    let first_id = first["id"].as_str().expect("content id");
    assert_eq!(first_id.len(), 32);
    assert_eq!(first["slug"], "first-page");
    assert_eq!(first["status"], "draft");
    assert_eq!(first["author"], ADMIN);
    assert!(first["createdAt"].as_str().is_some());
    assert!(first["updatedAt"].as_str().is_some());
    assert!(first["publishedAt"].is_null());

    let hidden_draft = client
        .get(server.url("/api/content/pages/published?slug=first-page"))
        .send()
        .await
        .unwrap();
    assert_eq!(hidden_draft.status(), 404, "drafts must never be public");

    let duplicate = client
        .post(server.url("/api/content/pages"))
        .bearer_auth(&token)
        .json(&serde_json::json!({
            "title": "Duplicate",
            "slug": "first-page",
            "fields": {
                "excerpt": "Duplicate",
                "body": "Duplicate body",
                "heroImage": null,
            },
        }))
        .send()
        .await
        .unwrap();
    assert_eq!(duplicate.status(), 409, "slugs are unique per collection");

    let second = client
        .post(server.url("/api/content/pages"))
        .bearer_auth(&token)
        .json(&serde_json::json!({
            "title": "Second page",
            "slug": "second-page",
            "fields": {
                "excerpt": "Second",
                "body": "Second body",
                "heroImage": null,
            },
        }))
        .send()
        .await
        .unwrap();
    assert_eq!(second.status(), 200);

    let second_page: Value = client
        .get(server.url("/api/content/pages?page=2&pageSize=1"))
        .bearer_auth(&token)
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(second_page["total"], 2);
    assert_eq!(second_page["page"], 2);
    assert_eq!(second_page["pageSize"], 1);
    assert_eq!(second_page["entries"].as_array().unwrap().len(), 1);

    let published = client
        .post(server.url(&format!("/api/content/pages/{first_id}/publish")))
        .bearer_auth(&token)
        .send()
        .await
        .unwrap();
    assert_eq!(published.status(), 200);
    let published: Value = published.json().await.unwrap();
    assert_eq!(published["status"], "published");
    assert!(published["publishedAt"].as_str().is_some());

    let public: Value = client
        .get(server.url("/api/content/pages/published?slug=first-page"))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(public["slug"], "first-page");
    assert!(public.get("author").is_none(), "the public API names no accounts");
    assert_eq!(
        public["fields"]["body"],
        serde_json::json!({ "html": "<p>Draft body</p>" })
    );

    let updated = client
        .put(server.url(&format!("/api/content/pages/{first_id}")))
        .bearer_auth(&token)
        .json(&serde_json::json!({
            "title": "Renamed page",
            "slug": "renamed-page",
            "fields": {
                "excerpt": "Updated",
                "body": { "html": "<h2>Published</h2><p onclick=\"x()\">body</p><script>alert(1)</script>" },
                "heroImage": "media:0123456789abcdef0123456789abcdef",
                "heroAlt": "The main building",
            },
        }))
        .send()
        .await
        .unwrap();
    assert_eq!(updated.status(), 200);
    let updated: Value = updated.json().await.unwrap();
    assert_eq!(updated["status"], "published");
    assert_eq!(
        updated["fields"]["body"]["html"], "<h2>Published</h2><p>body</p>",
        "scripts never reach the site"
    );
    assert_eq!(
        updated["fields"]["heroImage"],
        "media:0123456789abcdef0123456789abcdef"
    );

    // The slug was not to be remembered, so the first one is simply gone.
    let old = client
        .get(server.url("/api/content/pages/published?slug=first-page"))
        .send()
        .await
        .unwrap();
    assert_eq!(old.status(), 404);
    let moved = client
        .put(server.url(&format!("/api/content/pages/{first_id}")))
        .bearer_auth(&token)
        .json(&serde_json::json!({ "slug": "moved-page", "rememberOldSlug": true }))
        .send()
        .await
        .unwrap();
    let moved: Value = moved.json().await.unwrap();
    assert_eq!(moved["oldSlugs"][0]["slug"], "renamed-page");
    assert!(moved["oldSlugs"][0]["usedUntil"].is_string());
    let old = client
        .get(server.url("/api/content/pages/published?slug=renamed-page"))
        .send()
        .await
        .unwrap();
    assert_eq!(old.status(), 410, "a moved page is not a missing one");
    let old: Value = old.json().await.unwrap();
    assert_eq!((&old["code"], &old["movedTo"]), (&"MOVED".into(), &"moved-page".into()));
    assert!(old.get("fields").is_none(), "only the new slug is public here");
    let taken = client
        .post(server.url("/api/content/pages"))
        .bearer_auth(&token)
        .json(&serde_json::json!({
            "title": "Another", "slug": "renamed-page",
            "fields": { "excerpt": "", "body": "Body", "heroImage": null },
        }))
        .send()
        .await
        .unwrap();
    assert_eq!(taken.status(), 409);
    let taken: Value = taken.json().await.unwrap();
    assert_eq!((&taken["code"], &taken["usedBy"]), (&"OLD_SLUG".into(), &"Renamed page".into()));

    let unpublished = client
        .post(server.url(&format!("/api/content/pages/{first_id}/unpublish")))
        .bearer_auth(&token)
        .send()
        .await
        .unwrap();
    assert_eq!(unpublished.status(), 200);
    let unpublished: Value = unpublished.json().await.unwrap();
    assert_eq!(unpublished["status"], "draft");
    assert!(unpublished["publishedAt"].is_null());
    let hidden_again = client
        .get(server.url("/api/content/pages/published?slug=renamed-page"))
        .send()
        .await
        .unwrap();
    assert_eq!(hidden_again.status(), 404);

    add_user(&client, &server, &token, "contentreader").await;
    let user_tokens: Value = login_as(&client, &server, "contentreader", PASSWORD)
    .await
    .json()
    .await
    .unwrap();
    let refused = client
        .get(server.url("/api/content/pages"))
        .bearer_auth(user_tokens["access_token"].as_str().unwrap())
        .send()
        .await
        .unwrap();
    assert_eq!(refused.status(), 200, "standard administrators run the content");

    let audit: Value = client
        .get(server.url("/api/audit-log?eventName=content.created"))
        .bearer_auth(&token)
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(audit["total"], 2);
    assert_eq!(
        audit["events"][0]["payload"]["content"]["collection"],
        "pages"
    );

    let list = |query: &'static str| {
        client
            .get(server.url(&format!("/api/content/pages?{query}")))
            .bearer_auth(&token)
            .send()
    };
    let everything: Value = list("sort=title&order=asc&pageSize=100")
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert!(everything["total"].as_u64().unwrap() > 0);
    let languages: Value = client
        .get(server.url("/api/site/languages"))
        .bearer_auth(&token)
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(languages, serde_json::json!(["ko"]));
    let nothing: Value = list("search=no-such-page&status=draft&incomplete=ko")
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(nothing["total"], 0);
    assert_eq!(list("incomplete=fr").await.unwrap().status(), 404);

    let entry = server.url(&format!("/api/content/pages/{first_id}"));
    let opened: Value = client
        .get(&entry)
        .bearer_auth(&token)
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    let base = serde_json::json!({
        "content": opened["contentEdit"]["revision"],
        "slug": opened["slugEdit"]["revision"],
    });
    let save = |title: &'static str| {
        client
            .put(&entry)
            .bearer_auth(&token)
            .json(&serde_json::json!({ "title": title, "base": base }))
            .send()
    };
    assert_eq!(save("First edit").await.unwrap().status(), 200);
    let refused = save("Second edit").await.unwrap();
    assert_eq!(refused.status(), 409);
    let refused: Value = refused.json().await.unwrap();
    assert_eq!(refused["code"], "EDIT_CONFLICT");
    assert_eq!(refused["conflicts"][0]["part"], "content");
    assert_eq!(refused["conflicts"][0]["edit"]["editedBy"], "admin");

    let deleted = client
        .delete(server.url(&format!("/api/content/pages/{first_id}")))
        .bearer_auth(&token)
        .send()
        .await
        .unwrap();
    assert_eq!(deleted.status(), 200);
    let gone = client
        .get(server.url(&format!("/api/content/pages/{first_id}")))
        .bearer_auth(&token)
        .send()
        .await
        .unwrap();
    assert_eq!(gone.status(), 410);
    let gone: Value = gone.json().await.unwrap();
    assert_eq!(gone["code"], "DELETED");
    assert_eq!(gone["deletedBy"], "admin");
    assert!(gone["deletedAt"].is_string());
}

#[tokio::test]
async fn assembled_system_indexes_and_searches_content_on_every_write() {
    let server = start().await;
    let client = reqwest::Client::new();

    let anonymous = client
        .get(server.url("/api/search?q=handbook"))
        .send()
        .await
        .unwrap();
    assert_eq!(anonymous.status(), 401, "search is authenticated");

    let token = admin_token(&client, &server).await;
    for path in ["/api/search", "/api/search?q=c", "/api/search?q=%20c%20"] {
        let invalid = client
            .get(server.url(path))
            .bearer_auth(&token)
            .send()
            .await
            .unwrap();
        assert_eq!(invalid.status(), 400, "invalid search input is refused");
    }

    let first = client
        .post(server.url("/api/content/pages"))
        .bearer_auth(&token)
        .json(&serde_json::json!({
            "title": "Constellation handbook",
            "slug": "constellation-handbook",
            "fields": {
                "excerpt": "A guide for stargazers",
                "body": "Observe the northern sky and record each sighting.",
                "heroImage": null,
            },
        }))
        .send()
        .await
        .unwrap();
    assert_eq!(first.status(), 200);
    let first: Value = first.json().await.unwrap();
    let first_id = first["id"].as_str().unwrap();

    let second = client
        .post(server.url("/api/content/pages"))
        .bearer_auth(&token)
        .json(&serde_json::json!({
            "title": "Routine guide",
            "slug": "routine-guide",
            "fields": {
                "excerpt": "Reference material",
                "body": "The constellation appears here only in the body.",
                "heroImage": null,
            },
        }))
        .send()
        .await
        .unwrap();
    assert_eq!(second.status(), 200);
    let second: Value = second.json().await.unwrap();

    let ranked: Value = client
        .get(server.url("/api/search?q=constell&pageSize=1"))
        .bearer_auth(&token)
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(ranked["total"], 2);
    assert_eq!(ranked["page"], 1);
    assert_eq!(ranked["pageSize"], 1);
    assert_eq!(ranked["results"][0]["id"], first_id);
    assert_eq!(ranked["results"][0]["languages"], serde_json::json!(["ko"]));
    assert_eq!(ranked["results"][0]["collection"], "pages");
    assert_eq!(ranked["results"][0]["status"], "draft");
    assert_eq!(
        ranked["results"][0]["excerpt"],
        "A guide for stargazers Observe the northern sky and record each sighting."
    );

    let second_page: Value = client
        .get(server.url("/api/search?q=constell&page=2&pageSize=1"))
        .bearer_auth(&token)
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(second_page["total"], 2);
    assert_eq!(second_page["results"][0]["id"], second["id"]);

    let part_of_a_word: Value = client
        .get(server.url("/api/search?q=STELLA"))
        .bearer_auth(&token)
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(part_of_a_word["total"], 2);
    let unknown_language = client
        .get(server.url("/api/search?q=constell&language=xx"))
        .bearer_auth(&token)
        .send()
        .await
        .unwrap();
    assert_eq!(unknown_language.status(), 404);

    let updated = client
        .put(server.url(&format!("/api/content/pages/{first_id}")))
        .bearer_auth(&token)
        .json(&serde_json::json!({
            "title": "Telemetry handbook",
            "slug": "telemetry-handbook",
            "fields": {
                "excerpt": "Instrumentation reference",
                "body": "Trace every request and inspect service metrics.",
                "heroImage": null,
            },
        }))
        .send()
        .await
        .unwrap();
    assert_eq!(updated.status(), 200);

    let old_term: Value = client
        .get(server.url("/api/search?q=constell"))
        .bearer_auth(&token)
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(old_term["total"], 1, "nobody finds what an entry no longer says");
    assert_eq!(old_term["results"][0]["id"], second["id"]);

    let new_term: Value = client
        .get(server.url("/api/search?q=telemet&status=draft"))
        .bearer_auth(&token)
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(new_term["total"], 1, "updates are searchable immediately");
    assert_eq!(new_term["results"][0]["id"], first_id);

    let published = client
        .post(server.url(&format!("/api/content/pages/{first_id}/publish")))
        .bearer_auth(&token)
        .send()
        .await
        .unwrap();
    assert_eq!(published.status(), 200);
    let published_only: Value = client
        .get(server.url("/api/search?q=telemet&status=published"))
        .bearer_auth(&token)
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(published_only["total"], 1);
    let draft_only: Value = client
        .get(server.url("/api/search?q=telemet&status=draft"))
        .bearer_auth(&token)
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(draft_only["total"], 0);

    add_user(&client, &server, &token, "searchreader").await;
    let user_tokens: Value = login_as(&client, &server, "searchreader", PASSWORD)
        .await
        .json()
        .await
        .unwrap();
    let forbidden = client
        .get(server.url("/api/search?q=telemet"))
        .bearer_auth(user_tokens["access_token"].as_str().unwrap())
        .send()
        .await
        .unwrap();
    assert_eq!(forbidden.status(), 200, "they search it as well");

    let deleted = client
        .delete(server.url(&format!("/api/content/pages/{first_id}")))
        .bearer_auth(&token)
        .send()
        .await
        .unwrap();
    assert_eq!(deleted.status(), 200);
    let removed: Value = client
        .get(server.url("/api/search?q=telemet"))
        .bearer_auth(&token)
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(removed["total"], 0, "the trash is not searched");
}

#[tokio::test]
async fn assembled_system_configures_signs_and_retries_webhooks() {
    let server = start().await;
    let client = reqwest::Client::new();
    let mut receiver = start_webhook_receiver().await;

    let anonymous = client
        .get(server.url("/api/webhooks"))
        .send()
        .await
        .unwrap();
    assert_eq!(
        anonymous.status(),
        401,
        "webhook configuration is protected"
    );

    let token = admin_token(&client, &server).await;
    add_user(&client, &server, &token, "webhookreader").await;
    let user_tokens: Value = login_as(&client, &server, "webhookreader", PASSWORD)
    .await
    .json()
    .await
    .unwrap();
    let forbidden = client
        .get(server.url("/api/webhooks"))
        .bearer_auth(user_tokens["access_token"].as_str().unwrap())
        .send()
        .await
        .unwrap();
    assert_eq!(
        forbidden.status(),
        403,
        "webhook secrets require admin access"
    );

    let short_secret = client
        .post(server.url("/api/webhooks"))
        .bearer_auth(&token)
        .json(&serde_json::json!({
            "name": "Invalid",
            "url": receiver.url,
            "secret": "too-short",
            "eventNames": ["content.published"],
            "allowPrivateNetworks": true,
        }))
        .send()
        .await
        .unwrap();
    assert_eq!(short_secret.status(), 400);

    let signing_secret = "0123456789abcdef0123456789abcdef";
    let created = client
        .post(server.url("/api/webhooks"))
        .bearer_auth(&token)
        .json(&serde_json::json!({
            "name": "  Local receiver  ",
            "url": receiver.url,
            "secret": signing_secret,
            "eventNames": ["content.published"],
            "allowPrivateNetworks": true,
            "timeoutSeconds": 2,
            "enabled": true,
        }))
        .send()
        .await
        .unwrap();
    assert_eq!(created.status(), 200);
    let webhook: Value = created.json().await.unwrap();
    let webhook_id = webhook["id"].as_str().unwrap();
    assert_eq!(webhook["name"], "Local receiver");
    assert_eq!(webhook["deliveries"], 0);
    let listed = client.get(server.url("/api/webhooks")).bearer_auth(&token);
    let listed: Value = listed.send().await.unwrap().json().await.unwrap();
    assert_eq!(listed["webhooks"][0], webhook);
    assert!(!listed.to_string().contains(&receiver.url), "{listed}");
    let whole = client.get(server.url(&format!("/api/webhooks/{webhook_id}")));
    let whole: Value = whole.bearer_auth(&token).send().await.unwrap().json().await.unwrap();
    assert_eq!(whole["url"], receiver.url, "only the page that changes it needs all of it");
    for answer in [&listed, &whole] {
        assert!(!answer.to_string().contains(signing_secret), "signing secrets are write-only");
    }

    let duplicate = client
        .post(server.url("/api/webhooks"))
        .bearer_auth(&token)
        .json(&serde_json::json!({
            "name": "Local receiver",
            "url": "https://example.com/hook",
            "secret": signing_secret,
            "eventNames": ["content.published"],
        }))
        .send()
        .await
        .unwrap();
    assert_eq!(duplicate.status(), 409, "endpoint names remain unique");

    let page: Value = client
        .post(server.url("/api/content/pages"))
        .bearer_auth(&token)
        .json(&serde_json::json!({
            "title": "Webhook source", "slug": "webhook-source",
            "fields": { "excerpt": "", "body": "Signed after commit", "heroImage": null },
        }))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    let page_id = page["id"]
        .as_str()
        .unwrap_or_else(|| panic!("page creation failed: {page}"));
    let published = client
        .post(server.url(&format!("/api/content/pages/{page_id}/publish")))
        .bearer_auth(&token)
        .send()
        .await
        .unwrap();
    assert_eq!(published.status(), 200);
    let captured = tokio::time::timeout(Duration::from_secs(3), receiver.captured.recv())
        .await
        .expect("webhook delivery timeout")
        .expect("webhook receiver closed");
    assert_eq!(captured.headers["x-yeollin-event"], "content.published");
    assert_eq!(
        captured.headers["x-yeollin-signature"],
        format!(
            "sha256={}",
            webhook_signature(signing_secret, &captured.body)
        )
    );
    let envelope: Value = serde_json::from_slice(&captured.body).unwrap();
    assert_eq!(envelope["name"], "content.published");
    assert_eq!(envelope["payload"]["content"]["id"], page["id"]);

    let updated = client
        .put(server.url(&format!("/api/content/pages/{page_id}")))
        .bearer_auth(&token)
        .json(&serde_json::json!({ "title": "The exact filter excludes this event" }))
        .send()
        .await
        .unwrap();
    assert_eq!(updated.status(), 200);
    assert!(
        tokio::time::timeout(Duration::from_millis(500), receiver.captured.recv())
            .await
            .is_err(),
        "content.updated must not pass the content.published filter"
    );

    let listed: Value = client
        .get(server.url("/api/webhooks/deliveries"))
        .bearer_auth(&token)
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(listed["total"], 1);
    assert_eq!(listed["deliveries"][0]["status"], "delivered");
    assert_eq!(listed["deliveries"][0]["attempts"], 1);
    let delivery_id = listed["deliveries"][0]["id"].as_str().unwrap();

    let db = Database::connect(server.writable_database_url())
        .await
        .unwrap();
    db.execute_raw(Statement::from_sql_and_values(
        DbBackend::Sqlite,
        "UPDATE webhook_deliveries SET status = ?, attempts = ? WHERE id = ?",
        [
            "dead_letter".into(),
            5_i32.into(),
            delivery_id.to_string().into(),
        ],
    ))
    .await
    .unwrap();
    db.close().await.unwrap();

    let retried = client
        .post(server.url(&format!("/api/webhooks/deliveries/{delivery_id}/retry")))
        .bearer_auth(&token)
        .send()
        .await
        .unwrap();
    assert_eq!(retried.status(), 200);
    let retried: Value = retried.json().await.unwrap();
    assert_eq!(retried["status"], "pending");
    assert_eq!(retried["attempts"], 0);
    tokio::time::timeout(Duration::from_secs(3), receiver.captured.recv())
        .await
        .expect("manual retry delivery timeout")
        .expect("webhook receiver closed");

    let change = async |body: Value| {
        let request = client.patch(server.url(&format!("/api/webhooks/{webhook_id}")));
        let answer = request.bearer_auth(&token).json(&body).send().await.unwrap();
        (answer.status().as_u16(), answer.json::<Value>().await.unwrap())
    };
    let (status, replaced) = change(serde_json::json!({
        "eventNames": ["content.deleted"], "timeoutSeconds": 3, "enabled": false,
    }))
    .await;
    assert_eq!(status, 200, "{replaced}");
    assert_eq!(replaced["enabled"], false);
    assert_eq!(replaced["deliveries"], 1);
    assert_eq!(replaced["latestDelivery"]["id"], delivery_id);
    for (body, code) in [
        (serde_json::json!({ "eventNames": [] }), "EVENTS_REQUIRED"),
        (serde_json::json!({ "eventNames": ["auth.user.created"] }), "EVENT_UNKNOWN"),
        (serde_json::json!({ "name": " " }), "NAME_INVALID"),
        (serde_json::json!({ "url": "example.com" }), "ADDRESS_INVALID"),
        (serde_json::json!({ "allowPrivateNetworks": false }), "PRIVATE_ADDRESS"),
        (serde_json::json!({ "secret": "too-short" }), "SECRET_INVALID"),
        (serde_json::json!({ "timeoutSeconds": 31 }), "TIMEOUT_INVALID"),
    ] {
        let (status, refused) = change(body.clone()).await;
        assert_eq!((status, &refused["code"]), (400, &code.into()), "{body}");
    }
    // Sending again needs the webhook to be on, and to ask for the event.
    let db = Database::connect(server.writable_database_url()).await.unwrap();
    db.execute_unprepared("UPDATE webhook_deliveries SET status = 'dead_letter'").await.unwrap();
    let again = async || {
        let request = client.post(server.url(&format!("/api/webhooks/deliveries/{delivery_id}/retry")));
        let answer = request.bearer_auth(&token).send().await.unwrap();
        answer.json::<Value>().await.unwrap()["code"].clone()
    };
    assert_eq!(again().await, "WEBHOOK_OFF");
    assert_eq!(change(serde_json::json!({ "enabled": true })).await.0, 200);
    assert_eq!(again().await, "EVENT_NOT_CHOSEN");
    assert_eq!(change(serde_json::json!({ "enabled": false })).await.0, 200);
    let new_secret = "fedcba9876543210fedcba9876543210";
    for _ in 0..2 {
        assert_eq!(change(serde_json::json!({ "secret": new_secret })).await.0, 200);
    }

    let deleted = client
        .delete(server.url(&format!("/api/webhooks/{webhook_id}")))
        .bearer_auth(&token)
        .send()
        .await
        .unwrap();
    assert_eq!(deleted.status(), 200);
    let after_delete: Value = client
        .get(server.url("/api/webhooks/deliveries"))
        .bearer_auth(&token)
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(after_delete["total"], 0, "delete removes delivery history");

    let log = client.get(server.url("/api/audit-log?kind=change&search=receiver"));
    let log: Value = log.bearer_auth(&token).send().await.unwrap().json().await.unwrap();
    let told: Vec<_> = log["events"]
        .as_array()
        .unwrap()
        .iter()
        .map(|event| (event["action"].as_str().unwrap(), &event["payload"]["changes"]))
        .collect();
    let secret = serde_json::json!([{ "key": "secret", "before": null, "after": null }]);
    let on = serde_json::json!([{ "key": "enabled", "before": false, "after": true }]);
    let off = serde_json::json!([{ "key": "enabled", "before": true, "after": false }]);
    let changes = serde_json::json!([
        { "key": "enabled", "before": true, "after": false },
        { "key": "eventNames", "before": ["content.published"], "after": ["content.deleted"] },
        { "key": "timeoutSeconds", "before": 2, "after": 3 },
    ]);
    assert_eq!(
        told,
        [
            ("deleted", &Value::Null),
            // Saving the same again changes nothing.
            ("edited", &secret),
            ("edited", &off),
            ("edited", &on),
            ("edited", &changes),
            ("created", &Value::Null),
        ]
    );
    let host = receiver.url.strip_prefix("http://").unwrap().strip_suffix("hook").unwrap();
    let short = format!("{host}…");
    assert_eq!(log["events"][5]["payload"]["webhook"]["url"], short);
    for hidden in [signing_secret, new_secret, receiver.url.as_str()] {
        assert!(!log.to_string().contains(hidden), "{log}");
    }
}

/// Anyone who knows the address of a messenger can post there. A failure must not
/// write it down anywhere.
#[tokio::test]
async fn assembled_system_keeps_the_address_of_a_failing_webhook_to_itself() {
    let server = start().await;
    let client = reqwest::Client::new();
    let token = admin_token(&client, &server).await;
    let post = async |path: &str, body: Value| {
        let request = client.post(server.url(path)).bearer_auth(&token);
        let answer = request.json(&body).send().await.unwrap();
        assert_eq!(answer.status(), 200, "{path}");
        answer.json::<Value>().await.unwrap()
    };
    // Nothing listens on a port that was free a moment ago.
    let url = format!("http://127.0.0.1:{}/services/T0/secret-token", free_port());
    let webhook = serde_json::json!({
        "name": "알림 메신저", "url": url, "secret": "0123456789abcdef0123456789abcdef",
        "eventNames": ["content.published"], "allowPrivateNetworks": true, "timeoutSeconds": 1,
    });
    post("/api/webhooks", webhook).await;
    let page = serde_json::json!({
        "title": "기관 소개", "slug": "about",
        "fields": { "excerpt": "", "body": "본문", "heroImage": null },
    });
    let page = post("/api/content/pages", page).await;
    let page = page["id"].as_str().unwrap();
    post(&format!("/api/content/pages/{page}/publish"), Value::Null).await;

    let db = Database::connect(server.writable_database_url()).await.unwrap();
    let kept = async |query: &str| {
        let found = db.query_all_raw(Statement::from_string(DbBackend::Sqlite, query)).await;
        let found = found.unwrap().into_iter();
        found.map(|row| row.try_get::<String>("", "last_error").unwrap()).collect::<Vec<_>>()
    };
    // The first attempts follow one another within seconds.
    let outbox = "SELECT last_error FROM events WHERE last_error IS NOT NULL AND delivery_attempts > 1";
    for _ in 0..60 {
        if !kept(outbox).await.is_empty() {
            break;
        }
        tokio::time::sleep(Duration::from_millis(250)).await;
    }
    let outbox = kept(outbox).await.join("\n");
    assert!(outbox.contains("알림 메신저: unreachable"), "{outbox}");
    let history = kept("SELECT last_error FROM webhook_deliveries").await.join("\n");
    assert_eq!(history, "unreachable");
    let log = server.log();
    assert!(log.contains("Webhook delivery failed"), "{log}");
    assert!(log.contains("Deferred event subscriber failed"), "{log}");
    for told in [&outbox, &history, &log] {
        assert!(!told.contains("secret-token") && !told.contains("/services"), "{told}");
    }
}

/// Everything that the CMS does passes by the webhooks. What leaves must be public
/// and must not say who did it.
#[tokio::test]
async fn assembled_system_tells_webhooks_nothing_internal() {
    use reqwest::Method;

    let server = start().await;
    let client = reqwest::Client::new();
    let mut receiver = start_webhook_receiver().await;
    let (admin, _) = sign_in(&client, &server, ADMIN).await;
    add_user(&client, &server, &admin, "haneul").await;
    let (member, _) = sign_in(&client, &server, "haneul").await;
    let send = async |method: Method, path: &str, token: &str, body: Value| {
        let request = client.request(method, server.url(path)).bearer_auth(token);
        let response = request.json(&body).send().await.unwrap();
        (response.status().as_u16(), response.json::<Value>().await.unwrap_or_default())
    };
    let done = async |method: Method, path: &str, body: Value| {
        let (code, answer) = send(method, path, &member, body).await;
        assert_eq!(code, 200, "{path}: {answer}");
        answer
    };

    let site = serde_json::json!({
        "name": "한빛문화재단", "defaultLocale": "ko", "timeZone": "Asia/Seoul",
        "languages": [{ "code": "en", "public": true }],
    });
    assert_eq!(send(Method::PATCH, "/api/site/settings", &admin, site).await.0, 200);
    let webhook = |events: &[&str]| {
        serde_json::json!({
            "name": "홈페이지", "url": receiver.url, "secret": "0123456789abcdef0123456789abcdef",
            "eventNames": events, "allowPrivateNetworks": true,
        })
    };
    for refused in [&[][..], &["content.published", "auth.user.created"], &["content.created"]] {
        let (code, _) = send(Method::POST, "/api/webhooks", &admin, webhook(refused)).await;
        assert_eq!(code, 400, "{refused:?}");
    }
    let all = webhook(&[
        "content.published", "content.unpublished", "content.updated", "content.deleted",
        "forms.submitted", "media.uploaded", "media.deleted",
    ]);
    let (code, saved) = send(Method::POST, "/api/webhooks", &admin, all).await;
    assert_eq!(code, 200, "{saved}");

    add_user(&client, &server, &admin, "minji").await;
    let page = |title: &str, slug: &str| {
        serde_json::json!({
            "title": title, "slug": slug,
            "fields": { "excerpt": "", "body": "본문", "heroImage": null },
        })
    };
    let entry = async |title: &str, slug: &str| {
        let created = done(Method::POST, "/api/content/pages", page(title, slug)).await;
        format!("/api/content/pages/{}", created["id"].as_str().unwrap())
    };
    let about = entry("비공개 초안", "about").await;
    done(Method::PUT, &about, page("기관 소개", "about")).await;
    done(Method::POST, &format!("{about}/publish"), Value::Null).await;
    done(Method::PUT, &about, page("기관 소개", "about-us")).await;
    let english = |complete: bool| {
        serde_json::json!({
            "title": "Unfinished words", "complete": complete,
            "fields": { "excerpt": "", "body": "Body", "heroImage": null },
        })
    };
    done(Method::PUT, &format!("{about}/translations/en"), english(false)).await;
    done(Method::PUT, &format!("{about}/translations/en"), english(true)).await;
    done(Method::POST, &format!("{about}/unpublish"), Value::Null).await;
    done(Method::PUT, &about, page("비공개 수정", "about-us")).await;
    done(Method::DELETE, &about, Value::Null).await;
    let map = entry("오시는 길", "map").await;
    done(Method::POST, &format!("{map}/publish"), Value::Null).await;
    done(Method::DELETE, &map, Value::Null).await;

    let form = serde_json::json!({
        "name": "문의하기",
        "fields": [{ "id": "email", "label": "이메일", "kind": "email", "required": true }],
    });
    let form = done(Method::POST, "/api/forms", form).await;
    let answers = serde_json::json!({
        "formId": form["id"], "values": { "email": "ada@example.com" },
    });
    let response = done(Method::POST, "/api/forms/submit", answers).await;
    let response = response["submissionId"].as_str().unwrap();
    done(Method::GET, &format!("/api/forms/submissions/{response}"), Value::Null).await;

    let file = reqwest::multipart::Part::bytes(b"%PDF-1.7 document".to_vec())
        .file_name("안내문.pdf")
        .mime_str("application/pdf")
        .unwrap();
    let uploaded: Value = client
        .post(server.url("/api/media"))
        .bearer_auth(&member)
        .multipart(reqwest::multipart::Form::new().part("file", file))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    let file = format!("/api/media/{}", uploaded["id"].as_str().unwrap());
    done(Method::DELETE, &file, Value::Null).await;

    let expected = [
        "content.published",
        "content.updated",
        "content.updated",
        "content.unpublished",
        "content.published",
        "content.deleted",
        "forms.submitted",
        "media.uploaded",
        "media.deleted",
    ];
    let mut told = Vec::new();
    for name in expected {
        let captured = tokio::time::timeout(Duration::from_secs(5), receiver.captured.recv())
            .await
            .unwrap_or_else(|_| panic!("{name} was not sent after {told:?}"))
            .unwrap();
        let body = String::from_utf8(captured.body).unwrap();
        for private in ["haneul", "minji", "비공개", "Unfinished", "ada@example.com"] {
            assert!(!body.contains(private), "{private} left the server: {body}");
        }
        let message: Value = serde_json::from_str(&body).unwrap();
        assert_eq!((&message["name"], &captured.headers["x-yeollin-event"]), (&name.into(), &name.parse().unwrap()));
        told.push(message);
    }
    let more = tokio::time::timeout(Duration::from_millis(1500), receiver.captured.recv()).await;
    assert!(more.is_err(), "something else was sent: {more:?}");

    let mut keys: Vec<_> = told[0].as_object().unwrap().keys().map(String::as_str).collect();
    keys.sort_unstable();
    assert_eq!(keys, ["createdAt", "id", "name", "payload"]);
    assert_eq!(told[1]["payload"]["content"]["slug"], "about-us");
    assert_eq!(told[2]["payload"]["locale"], "en");
    assert_eq!(told[2]["payload"]["content"]["title"], "기관 소개");
    assert_eq!(told[6]["payload"], serde_json::json!({ "formName": "문의하기", "number": 1 }));
    assert_eq!(told[7]["payload"]["media"]["reference"], uploaded["reference"]);
}

#[tokio::test]
async fn assembled_system_manages_accounts() {
    let server = start().await;
    let client = reqwest::Client::new();
    let token = admin_token(&client, &server).await;
    let create = async |username: &str, name: &str, role: &str| {
        let body = serde_json::json!({ "username": username, "name": name, "role": role });
        let request = client.post(server.url("/api/auth/users")).bearer_auth(&token).json(&body);
        let response = request.send().await.unwrap();
        (response.status().as_u16(), response.json::<Value>().await.unwrap())
    };

    let (status, created) = create("  Editor ", " 이도윤 ", "user").await;
    assert_eq!(status, 200);
    let account = &created["user"];
    assert_eq!(account["username"], "editor", "username must be normalised");
    assert_eq!(account["name"], "이도윤");
    assert_eq!(account["lastSignInAt"], Value::Null);
    assert!(account["temporaryPasswordUntil"].is_string());
    assert!(
        !created.to_string().contains("argon2"),
        "a password hash must never leave the server"
    );
    let editor_id = account["id"].as_i64().expect("new account id");

    let (status, taken) = create("editor", "박서준", "user").await;
    assert_eq!((status, &taken["code"]), (409, &"USERNAME_TAKEN".into()));
    for (username, name, role) in
        [("someone", "박서준", "superuser"), ("someone", "  ", "user"), (" ", "박서준", "user")]
    {
        assert_eq!(create(username, name, role).await.0, 400, "{username} {name} {role}");
    }
    for username in ["abc", "some-one", "some one", "박서준서준"] {
        let (status, body) = create(username, "박서준", "user").await;
        assert_eq!((status, &body["code"]), (400, &"USERNAME_INVALID".into()), "{username}");
    }

    let temporary = created["temporaryPassword"].as_str().unwrap();
    let asked: Value = login_as(&client, &server, "editor", temporary).await.json().await.unwrap();
    assert_eq!(asked["code"], "PASSWORD_CHANGE_REQUIRED");
    replace_temporary_password(&client, &server, &created).await;
    let users = client.get(server.url("/api/auth/users")).bearer_auth(&token).send().await;
    let users: Value = users.unwrap().json().await.unwrap();
    for account in users["users"].as_array().unwrap() {
        assert!(account["lastSignInAt"].is_string(), "{account}");
        assert_eq!(account["temporaryPasswordUntil"], Value::Null);
    }

    // The 403 branch of the role guard, which could not be reached before there
    // was a way to create a second account.
    let editor: Value = login_as(&client, &server, "editor", PASSWORD)
        .await
        .json()
        .await
        .unwrap();
    let editor_token = editor["access_token"].as_str().expect("editor token");

    for (username, name) in [("admin", Value::Null), ("editor", "이도윤".into()), ("nobody", Value::Null)] {
        let answer: Value = client
            .get(server.url(&format!("/api/auth/names/{username}")))
            .bearer_auth(editor_token)
            .send()
            .await
            .unwrap()
            .json()
            .await
            .unwrap();
        assert_eq!(answer, serde_json::json!({ "name": name }));
    }
    let anonymous = client
        .get(server.url("/api/auth/names/admin"))
        .send()
        .await
        .unwrap();
    assert_eq!(anonymous.status(), 401, "names are for administrators");

    let refused = client
        .get(server.url("/api/auth/users"))
        .bearer_auth(editor_token)
        .send()
        .await
        .unwrap();
    assert_eq!(refused.status(), 403, "an ordinary account may not read it");

    let escalation = client
        .patch(server.url(&format!("/api/auth/users/{editor_id}")))
        .bearer_auth(editor_token)
        .json(&serde_json::json!({ "role": "admin" }))
        .send()
        .await
        .unwrap();
    assert_eq!(escalation.status(), 403, "nobody may promote themselves");

    let deleted = client
        .delete(server.url(&format!("/api/auth/users/{editor_id}")))
        .bearer_auth(&token)
        .send()
        .await
        .unwrap();
    assert_eq!(deleted.status(), 200);

    let gone = login_as(&client, &server, "editor", PASSWORD).await;
    assert_eq!(gone.status(), 401, "a deleted account must not sign in");
    let (status, retired) = create("editor", "박서준", "user").await;
    assert_eq!((status, &retired["code"]), (409, &"USERNAME_RETIRED".into()));

}

/// Years go by for the accounts that were deleted, until their usernames are free.
async fn forget_deleted_accounts(server: Server) -> Server {
    let long_ago = "UPDATE auth_retired_usernames SET retired_at = '2020-01-01 00:00:00 +00:00'";
    let server = restart_after(server, &[long_ago]).await;
    let database = Database::connect(server.database_url()).await.unwrap();
    for attempt in 0.. {
        let sql = "SELECT COUNT(*) FROM auth_retired_usernames";
        let left = database.query_one_raw(Statement::from_string(DbBackend::Sqlite, sql)).await;
        if left.unwrap().unwrap().try_get_by_index::<i64>(0).unwrap() == 0 {
            break;
        }
        assert!(attempt < 100, "the usernames are still kept");
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    database.close().await.unwrap();
    server
}

#[tokio::test]
async fn assembled_system_takes_nobody_for_someone_long_gone() {
    use reqwest::Method;
    use serde_json::json;

    async fn done(server: &Server, token: &str, method: Method, path: &str, body: Value) -> Value {
        let request = reqwest::Client::new().request(method, server.url(path)).bearer_auth(token);
        let response = request.json(&body).send().await.unwrap();
        let status = response.status();
        let answer = response.json().await.unwrap_or_default();
        assert_eq!(status, 200, "{path}: {answer}");
        answer
    }

    let server = start().await;
    let client = reqwest::Client::new();
    let admin = admin_token(&client, &server).await;
    let id = add_user(&client, &server, &admin, "haneul").await;
    let (haneul, _) = sign_in(&client, &server, "haneul").await;
    let mut pages = vec![];
    for slug in ["stays", "comes-back", "gone"] {
        let fields = json!({ "excerpt": "haneul", "body": "본문", "heroImage": null });
        let page = json!({ "title": "haneul", "slug": slug, "fields": fields });
        let page = done(&server, &haneul, Method::POST, "/api/content/pages", page).await;
        pages.push(format!("/api/content/pages/{}", page["id"].as_str().unwrap()));
    }
    done(&server, &admin, Method::DELETE, &pages[1], Value::Null).await;
    done(&server, &haneul, Method::DELETE, &pages[2], Value::Null).await;
    let field = |label: &str| {
        let field = json!({ "id": "email", "label": label, "kind": "email", "required": true });
        json!({ "name": "문의", "fields": [field] })
    };
    let form = done(&server, &haneul, Method::POST, "/api/forms", field("이메일")).await;
    let form = format!("/api/forms/{}", form["id"].as_str().unwrap());
    let edited = done(&server, &haneul, Method::PUT, &form, field("메일")).await;
    assert!(edited["edits"].to_string().contains("haneul"), "{edited}");
    let account = format!("/api/auth/users/{id}");
    done(&server, &admin, Method::DELETE, &account, Value::Null).await;
    // The activity log keeps it for as long as the site wants.
    let title = json!({ "title": "하늘", "slug": "stays" });
    done(&server, &admin, Method::PUT, &pages[0], title).await;

    let server = forget_deleted_accounts(server).await;
    let admin = admin_token(&client, &server).await;
    let again = json!({ "username": "haneul", "name": "박새봄", "role": "user" });
    done(&server, &admin, Method::POST, "/api/auth/users", again).await;
    let trash = done(&server, &admin, Method::GET, "/api/trash", Value::Null).await;
    let mut who: Vec<_> =
        trash["items"].as_array().unwrap().iter().map(|item| &item["deletedBy"]).collect();
    who.sort_by_key(|who| who.to_string());
    assert_eq!(who, ["", ADMIN]);
    let ids = json!({ "ids": [pages[1].rsplit('/').next().unwrap()] });
    done(&server, &admin, Method::POST, "/api/trash/restore", ids).await;
    for page in &pages[..2] {
        let page = done(&server, &admin, Method::GET, page, Value::Null).await;
        assert_eq!(page["author"], "");
        assert_eq!(page["fields"]["excerpt"], "haneul", "that is what someone wrote");
    }

    let form = done(&server, &admin, Method::GET, &form, Value::Null).await;
    assert_eq!(form["createdBy"], "");
    assert!(!form["edits"].to_string().contains("haneul"), "{form}");

    // Only the new account has it.
    let database = Database::connect(server.database_url()).await.unwrap();
    let sql = "SELECT COUNT(*) FROM events, json_tree(payload) AS part
        WHERE part.atom = 'haneul' AND part.key NOT IN ('title', 'excerpt')
        AND events.name != 'auth.user.created'
        AND events.created_at > (SELECT MAX(created_at) FROM events WHERE name = 'auth.user.deleted')";
    let left = database.query_one_raw(Statement::from_string(DbBackend::Sqlite, sql)).await;
    assert_eq!(left.unwrap().unwrap().try_get_by_index::<i64>(0).unwrap(), 0);
}

/// Whoever adds a column with a username has to list it in `accounts` of the plugin.
#[tokio::test]
async fn every_username_in_the_database_can_be_forgotten() {
    let plugins = [
        dashboard::metadata(), content::metadata(), faq::metadata(), boards::metadata(),
        banners::metadata(), popups::metadata(), media::metadata(), search::metadata(),
        forms::metadata(), inquiries::metadata(), mail::metadata(), site::metadata(),
        policies::metadata(), members::metadata(), audit_log::metadata(), redirects::metadata(),
        auth::metadata(), webhooks::metadata(), example_memo_plugin::metadata(),
        example_plugin::metadata(), trash::metadata(), disposal::metadata(),
    ];
    let places = plugins.into_iter().flat_map(|plugin| plugin.accounts).collect();
    let places = yeollin::AccountPlaces::new(places);
    // Requests are only remembered for days.
    let short_lived = [("made_records", "actor")];

    let server = start().await;
    let database = Database::connect(server.database_url()).await.unwrap();
    let sql = "SELECT tables.name, columns.name
        FROM sqlite_master AS tables, pragma_table_info(tables.name) AS columns
        WHERE tables.type = 'table' AND (columns.name IN ('actor', 'assignee', 'author')
            OR columns.name LIKE '%by')";
    let found = database.query_all_raw(Statement::from_string(DbBackend::Sqlite, sql)).await;
    let found: Vec<(String, String)> = found
        .unwrap()
        .iter()
        .map(|row| (row.try_get_by_index(0).unwrap(), row.try_get_by_index(1).unwrap()))
        .collect();
    assert!(found.len() > 30, "{found:?}");
    let unknown: Vec<_> = found
        .iter()
        .map(|(table, column)| (table.as_str(), column.as_str()))
        .filter(|(table, column)| !places.has(table, column))
        .filter(|place| !short_lived.contains(place))
        .collect();
    assert!(unknown.is_empty(), "nobody forgets the usernames in {unknown:?}");
}

#[tokio::test]
async fn assembled_system_refuses_to_lock_itself_out() {
    let server = start().await;
    let client = reqwest::Client::new();
    let token = admin_token(&client, &server).await;

    let roster: Value = client
        .get(server.url("/api/auth/users"))
        .bearer_auth(&token)
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    let admin_id = roster["users"][0]["id"].as_i64().expect("administrator id");

    let demoted = client
        .patch(server.url(&format!("/api/auth/users/{admin_id}")))
        .bearer_auth(&token)
        .json(&serde_json::json!({ "role": "user" }))
        .send()
        .await
        .unwrap();
    assert_eq!(
        demoted.status(),
        409,
        "demoting the only administrator would need hand-editing the database to undo"
    );

    let self_deleted = client
        .delete(server.url(&format!("/api/auth/users/{admin_id}")))
        .bearer_auth(&token)
        .send()
        .await
        .unwrap();
    assert_eq!(self_deleted.status(), 409);

    let identity: Value = client
        .get(server.url("/api/auth/me"))
        .bearer_auth(&token)
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(
        identity["role"], "admin",
        "the refusals must not half-apply"
    );
}

#[tokio::test]
async fn assembled_system_ends_sessions_when_a_password_changes() {
    let server = start().await;
    let client = reqwest::Client::new();

    let tokens: Value = login(&client, &server, PASSWORD)
        .await
        .json()
        .await
        .unwrap();
    let access = tokens["access_token"].as_str().expect("access token");
    let refresh = tokens["refresh_token"].as_str().expect("refresh token");

    let wrong_current = client
        .post(server.url("/api/auth/password"))
        .bearer_auth(access)
        .json(&serde_json::json!({
            "currentPassword": "not-the-password",
            "newPassword": "a-replacement-password",
        }))
        .send()
        .await
        .unwrap();
    assert_eq!(
        wrong_current.status(),
        401,
        "a stolen access token alone must not change the password"
    );

    let changed = client
        .post(server.url("/api/auth/password"))
        .bearer_auth(access)
        .json(&serde_json::json!({
            "currentPassword": PASSWORD,
            "newPassword": "a-replacement-password",
        }))
        .send()
        .await
        .unwrap();
    assert_eq!(changed.status(), 200);
    let renewed: Value = changed.json().await.unwrap();
    let kept = client
        .post(server.url("/api/auth/refresh"))
        .json(&serde_json::json!({ "refresh_token": renewed["refresh_token"] }))
        .send()
        .await
        .unwrap();
    assert_eq!(kept.status(), 200, "the device that changed it stays signed in");

    let stale = client
        .post(server.url("/api/auth/refresh"))
        .json(&serde_json::json!({ "refresh_token": refresh }))
        .send()
        .await
        .unwrap();
    assert_eq!(
        stale.status(),
        401,
        "a refresh token minted before the change must stop working"
    );

    assert_eq!(login(&client, &server, PASSWORD).await.status(), 401);
    assert_eq!(
        login(&client, &server, "a-replacement-password")
            .await
            .status(),
        200
    );
}

#[tokio::test]
async fn assembled_system_throttles_repeated_failures() {
    let server = start().await;
    let client = reqwest::Client::new();

    for attempt in 1..=5 {
        let response = login(&client, &server, "wrong").await;
        assert_eq!(response.status(), 401, "attempt {attempt} must be rejected");
    }

    let throttled = login(&client, &server, "wrong").await;
    assert_eq!(throttled.status(), 429, "the 6th attempt must be throttled");

    // Throttling must hold even for the correct password, or it would be
    // trivially bypassed by guessing until the right one is tried.
    let correct = login(&client, &server, PASSWORD).await;
    assert_eq!(correct.status(), 429);
}

/// Everything here goes through a proxy on this computer that tells the address.
#[tokio::test]
async fn assembled_system_limits_the_admin_to_allowed_addresses() {
    use reqwest::Method;

    const OFFICE: &str = "203.0.113.24";
    const HOME: &str = "198.51.100.17";

    let server = start_with(&[
        ("YEOLLIN_ADMIN_USERNAME", ADMIN),
        ("YEOLLIN_ADMIN_PASSWORD", PASSWORD),
        ("YEOLLIN_TRUSTED_PROXIES", "127.0.0.1, ::1"),
    ])
    .await;
    let client = reqwest::Client::builder()
        .redirect(reqwest::redirect::Policy::none())
        .build()
        .unwrap();
    let send = async |method: Method, path: &str, from: &str, token: &str, body: Value| {
        let mut request = client.request(method, server.url(path)).header("x-forwarded-for", from);
        if !token.is_empty() {
            request = request.bearer_auth(token);
        }
        let response = request.json(&body).send().await.unwrap();
        (response.status().as_u16(), response.json::<Value>().await.unwrap_or_default())
    };
    let sign_in = async |from: &str| {
        let body = serde_json::json!({ "username": ADMIN, "password": PASSWORD });
        send(Method::POST, "/api/auth/login", from, "", body).await
    };
    let (_, office) = sign_in(OFFICE).await;
    let (_, home) = sign_in(HOME).await;
    let office = office["access_token"].as_str().unwrap();
    let refresh = serde_json::json!({ "refresh_token": home["refresh_token"] });
    let home = home["access_token"].as_str().unwrap();

    let security = "/api/auth/security";
    let (code, first) = send(Method::GET, security, OFFICE, office, Value::Null).await;
    assert_eq!((code, &first["yourAddress"]), (200, &OFFICE.into()));
    assert_eq!(first["settings"]["limitAddresses"], false);
    let limited = |ranges: &[&str], lock_me_out: bool| {
        let ranges: Vec<_> = ranges
            .iter()
            .map(|range| serde_json::json!({ "range": range, "note": "본사" }))
            .collect();
        serde_json::json!({
            "settings": {
                "limitAddresses": true, "allowedAddresses": ranges,
                "maxFailures": 5, "lockMinutes": 5, "idleMinutes": 30,
            },
            "lockMeOut": lock_me_out,
        })
    };
    let (code, answer) = send(Method::PATCH, security, OFFICE, office, limited(&[], true)).await;
    assert_eq!((code, &answer["code"]), (400, &"NO_ALLOWED_ADDRESS".into()));
    let (code, answer) = send(Method::PATCH, security, OFFICE, office, limited(&[HOME], false)).await;
    assert_eq!((code, &answer["code"]), (409, &"OWN_ADDRESS_NOT_ALLOWED".into()));
    let (code, answer) = send(Method::GET, "/api/auth/me", HOME, home, Value::Null).await;
    assert_eq!(code, 200, "a refused change applies to nobody: {answer}");

    let office_only = limited(&["203.0.113.0/24"], false);
    assert_eq!(send(Method::PATCH, security, OFFICE, office, office_only).await.0, 200);
    assert_eq!(send(Method::GET, "/api/auth/me", OFFICE, office, Value::Null).await.0, 200);
    for (method, path, token, body) in [
        (Method::GET, "/api/auth/me", home, Value::Null),
        (Method::GET, "/api/content/pages", home, Value::Null),
        (Method::POST, "/api/auth/refresh", "", refresh.clone()),
    ] {
        let (code, answer) = send(method, path, HOME, token, body).await;
        assert_eq!((code, &answer["code"]), (403, &"ADDRESS_NOT_ALLOWED".into()), "{path}");
        assert_eq!(answer["address"], HOME, "{path}");
    }
    let (code, answer) = sign_in(HOME).await;
    assert_eq!((code, &answer["code"]), (403, &"ADDRESS_NOT_ALLOWED".into()));
    assert_eq!(answer["address"], HOME);
    let page = client
        .get(server.url("/"))
        .header("x-forwarded-for", HOME)
        .bearer_auth(home)
        .send()
        .await
        .unwrap();
    assert_eq!(page.headers()["location"], "/signin?reason=address&address=198.51.100.17");
    let site = send(Method::GET, "/api/site/public", HOME, "", Value::Null).await;
    assert_eq!(site.0, 200, "the site itself stays open to everyone");

    // Nobody can sign in from the only address that is left.
    let nowhere = limited(&["192.0.2.45"], true);
    assert_eq!(send(Method::PATCH, security, OFFICE, office, nowhere).await.0, 200);
    assert_eq!(sign_in(OFFICE).await.0, 403);
    let recovered = run_command(&server, &["auth", "recover-admin"]).await;
    assert!(recovered.status.success(), "{recovered:?}");
    assert_eq!(sign_in(OFFICE).await.0, 403, "a lost password opens no addresses");
    let opened = run_command(&server, &["auth", "allow-every-address"]).await;
    assert!(opened.status.success(), "{opened:?}");
    let (code, _) = sign_in(HOME).await;
    assert_eq!(code, 401, "the address may try, and the old password is gone");

    let db = Database::connect(server.database_url()).await.unwrap();
    let query = |sql: &str| Statement::from_string(DbBackend::Sqlite, sql);
    let kept = query("SELECT value FROM settings WHERE plugin_name = 'auth'");
    let kept: Value = db.query_one_raw(kept).await.unwrap().unwrap().try_get("", "value").unwrap();
    assert_eq!(kept["limitAddresses"], false);
    assert_eq!(kept["allowedAddresses"][0]["range"], "192.0.2.45");
    let names = query(
        "SELECT name || ' ' || COALESCE(address, 'server') AS name FROM events \
         WHERE audit AND name LIKE 'auth.%' ORDER BY id",
    );
    let names: Vec<String> = db
        .query_all_raw(names)
        .await
        .unwrap()
        .iter()
        .map(|row| row.try_get("", "name").unwrap())
        .collect();
    assert_eq!(
        names,
        [
            format!("auth.signed_in {OFFICE}"),
            format!("auth.signed_in {HOME}"),
            format!("auth.security.changed {OFFICE}"),
            format!("auth.address_refused {HOME}"),
            format!("auth.security.changed {OFFICE}"),
            // Once in five minutes, although the second try came after the command.
            format!("auth.address_refused {OFFICE}"),
            "auth.admin.recovered server".to_string(),
            "auth.address_limit.turned_off server".to_string(),
            format!("auth.sign_in_failed {HOME}"),
        ]
    );
}

#[tokio::test]
async fn assembled_system_locks_and_signs_out_as_the_settings_say() {
    let server = start().await;
    let client = reqwest::Client::new();
    let token = admin_token(&client, &server).await;
    let save = async |max_failures: u32, lock_minutes: u32, idle_minutes: u32| {
        let response = client
            .patch(server.url("/api/auth/security"))
            .bearer_auth(&token)
            .json(&serde_json::json!({ "settings": {
                "limitAddresses": false, "allowedAddresses": [], "maxFailures": max_failures,
                "lockMinutes": lock_minutes, "idleMinutes": idle_minutes,
            }}))
            .send()
            .await
            .unwrap();
        response.status().as_u16()
    };
    assert_eq!(save(2, 5, 30).await, 400);
    assert_eq!(save(3, 10, 120).await, 400);
    assert_eq!(save(3, 10, 20).await, 200);
    let me: Value = me(&client, &server, &token).await.json().await.unwrap();
    assert_eq!(me["idleTimeoutSeconds"], 1200);

    for _ in 0..3 {
        assert_eq!(login(&client, &server, "wrong").await.status(), 401);
    }
    let locked = login(&client, &server, PASSWORD).await;
    assert_eq!(locked.status(), 429);
    let locked: Value = locked.json().await.unwrap();
    assert_eq!((&locked["maxAttempts"], &locked["lockMinutes"]), (&3.into(), &10.into()));

    add_user(&client, &server, &token, "haneul").await;
    let (member, _) = sign_in(&client, &server, "haneul").await;
    let refused = client
        .get(server.url("/api/auth/security"))
        .bearer_auth(&member)
        .send()
        .await
        .unwrap();
    assert_eq!(refused.status(), 403);
}

/// Fail to sign in from this address, as a proxy on this computer reports it.
async fn fail_from(client: &reqwest::Client, server: &Server, forwarded: &str) -> u16 {
    client
        .post(server.url("/api/auth/login"))
        .header("x-forwarded-for", forwarded)
        .json(&serde_json::json!({ "username": ADMIN, "password": "wrong" }))
        .send()
        .await
        .unwrap()
        .status()
        .as_u16()
}

#[tokio::test]
async fn assembled_system_counts_people_behind_a_trusted_proxy_apart() {
    let server = start_with(&[
        ("YEOLLIN_ADMIN_USERNAME", ADMIN),
        ("YEOLLIN_ADMIN_PASSWORD", PASSWORD),
        ("YEOLLIN_TRUSTED_PROXIES", "127.0.0.1, ::1"),
    ])
    .await;
    let client = reqwest::Client::new();
    for attempt in 1..=5 {
        // The proxy adds the address at the end of what the client made up.
        let made_up = format!("198.51.100.{attempt}, 203.0.113.7");
        assert_eq!(fail_from(&client, &server, &made_up).await, 401);
    }
    assert_eq!(fail_from(&client, &server, "203.0.113.7").await, 429);
    assert_eq!(fail_from(&client, &server, "203.0.113.8").await, 401);
}

#[tokio::test]
async fn assembled_system_does_not_believe_addresses_from_anyone() {
    let server = start().await;
    let client = reqwest::Client::new();
    for attempt in 1..=5 {
        let made_up = format!("203.0.113.{attempt}");
        assert_eq!(fail_from(&client, &server, &made_up).await, 401);
    }
    assert_eq!(fail_from(&client, &server, "203.0.113.6").await, 429);
}

#[tokio::test]
async fn assembled_system_refuses_a_proxy_that_is_not_an_address() {
    let environment = [("YEOLLIN_TRUSTED_PROXIES", "nginx")];
    let workdir = Arc::new(TempDir::new().unwrap());
    assert!(try_start(workdir, &environment).await.is_none());
}

#[tokio::test]
async fn assembled_system_validates_private_form_submissions() {
    let server = start().await;
    let client = reqwest::Client::new();

    let anonymous = client.get(server.url("/api/forms")).send().await.unwrap();
    assert_eq!(anonymous.status(), 401, "form management is protected");

    let token = admin_token(&client, &server).await;
    let created = client
        .post(server.url("/api/forms"))
        .bearer_auth(&token)
        .json(&serde_json::json!({
            "name": "  Contact us  ",
            "description": "Ask a question",
            "fields": [
                {
                    "id": "email",
                    "label": "Email address",
                    "kind": "email",
                    "required": true,
                    "options": [],
                    "placeholder": "you@example.com",
                },
                {
                    "id": "terms",
                    "label": "Accept terms",
                    "kind": "consent",
                    "required": true,
                    "details": "We keep your address until we have answered.",
                }
            ],
            "successMessage": "Thank you for getting in touch.",
            "maxSubmissionsPerHour": 1,
        }))
        .send()
        .await
        .unwrap();
    assert_eq!(created.status(), 200);
    let form: Value = created.json().await.unwrap();
    assert_eq!(form["name"], "Contact us");
    let form_id = form["id"].as_str().expect("form id");

    let protected = client
        .get(server.url(&format!("/api/forms/{form_id}")))
        .send()
        .await
        .unwrap();
    assert_eq!(
        protected.status(),
        401,
        "only the exact public route is open"
    );

    let public: Value = client
        .get(server.url(&format!("/api/forms/public?id={form_id}")))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(public["id"], form_id);
    assert!(public.get("createdBy").is_none());
    assert!(public.get("maxSubmissionsPerHour").is_none());

    let unknown = client
        .post(server.url("/api/forms/submit"))
        .json(&serde_json::json!({
            "formId": form_id,
            "values": { "email": "ada@example.com", "terms": true, "unknown": "no" },
        }))
        .send()
        .await
        .unwrap();
    assert_eq!(unknown.status(), 400, "unknown fields must be rejected");

    let submitted = client
        .post(server.url("/api/forms/submit"))
        .json(&serde_json::json!({
            "formId": form_id,
            "values": { "email": "  ada@example.com ", "terms": true },
        }))
        .send()
        .await
        .unwrap();
    assert_eq!(submitted.status(), 200);
    let submitted: Value = submitted.json().await.unwrap();
    assert_eq!(
        submitted["successMessage"],
        "Thank you for getting in touch."
    );
    assert!(submitted["submissionId"].as_str().is_some());

    let quota = client
        .post(server.url("/api/forms/submit"))
        .json(&serde_json::json!({
            "formId": form_id,
            "values": { "email": "another@example.com", "terms": true },
        }))
        .send()
        .await
        .unwrap();
    assert_eq!(quota.status(), 429, "the form's public quota is enforced");

    let inbox: Value = client
        .get(server.url(&format!("/api/forms/submissions?formId={form_id}")))
        .bearer_auth(&token)
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(inbox["total"], 1);
    let answers = &inbox["submissions"][0]["answers"];
    assert_eq!(answers[0]["value"], "ada@example.com");
    assert_eq!(answers[1]["value"], true);

    let db = Database::connect(server.database_url()).await.unwrap();
    let event = db
        .query_one_raw(Statement::from_string(
            DbBackend::Sqlite,
            "SELECT audit, payload FROM events WHERE name = 'forms.submitted' ORDER BY id DESC LIMIT 1",
        ))
        .await
        .unwrap()
        .expect("submission must emit an outbox event");
    let audit: bool = event.try_get("", "audit").unwrap();
    let payload: Value = event.try_get("", "payload").unwrap();
    assert!(!audit, "form values must not become audit history");
    assert!(
        payload.get("email").is_none(),
        "event payload must omit values"
    );
    assert_eq!(payload["formId"], form_id);
}

#[tokio::test]
async fn assembled_system_keeps_an_inbox_of_form_responses() {
    use serde_json::json;

    let server = start().await;
    let client = reqwest::Client::new();
    let token = admin_token(&client, &server).await;
    let send = |method: reqwest::Method, path: String, body: Option<Value>| {
        let mut request = client.request(method, server.url(&path)).bearer_auth(&token);
        if let Some(body) = body {
            request = request.json(&body);
        }
        async move {
            let response = request.send().await.unwrap();
            let status = response.status().as_u16();
            (status, response.json::<Value>().await.unwrap_or_default())
        }
    };
    let get = |path: String| send(reqwest::Method::GET, path, None);
    let post = |path: &str, body: Value| send(reqwest::Method::POST, path.to_string(), Some(body));

    let event = json!({
        "name": "행사 참가 신청",
        "fields": [
            { "id": "name", "label": "이름", "kind": "text", "required": true },
            { "id": "days", "label": "참가 일자", "kind": "multiselect", "options": ["토", "일"] },
            { "id": "news", "label": "소식을 받습니다.", "kind": "consent", "details": "행사가 끝나면 지웁니다." },
        ],
        "successMessage": "접수했습니다.",
    });
    let (status, form) = post("/api/forms", event.clone()).await;
    assert_eq!((status, &form["submissionCount"]), (200, &json!(0)), "{form}");
    let id = form["id"].as_str().unwrap();
    let (status, taken) = post("/api/forms", event.clone()).await;
    assert_eq!((status, &taken["code"]), (409, &json!("FORM_NAME_IN_USE")));
    let (status, _) = post(
        "/api/forms",
        json!({ "name": "예전", "fields": [{ "id": "ok", "label": "확인", "kind": "checkbox" }] }),
    )
    .await;
    assert_eq!(status, 400, "checkboxes make way for consent");
    let (_, letters) = post(
        "/api/forms",
        json!({ "name": "뉴스레터", "fields": [{ "id": "email", "label": "이메일", "kind": "email" }] }),
    )
    .await;

    for (form, values) in [
        (id, json!({ "name": "김하늘", "days": ["일", "토"], "news": true })),
        (id, json!({ "name": "이도윤" })),
        (letters["id"].as_str().unwrap(), json!({ "email": "Sky@example.com" })),
    ] {
        let body = json!({ "formId": form, "values": values });
        let (status, answer) = post("/api/forms/submit", body).await;
        assert_eq!(status, 200, "{answer}");
    }

    // Every form counts for itself, and a row has only the first answers.
    let (_, all) = get("/api/forms/submissions?days=1".into()).await;
    let rows = all["submissions"].as_array().unwrap();
    let shown: Vec<_> = rows
        .iter()
        .map(|row| (row["formName"].as_str().unwrap(), row["number"].as_i64().unwrap()))
        .collect();
    assert_eq!(
        shown,
        [("뉴스레터", 1), ("행사 참가 신청", 2), ("행사 참가 신청", 1)]
    );
    assert_eq!(rows[1]["answers"], json!([{ "kind": "text", "value": "이도윤" }]));
    assert!(!all.to_string().contains("news"));

    let (_, one) = get(format!("/api/forms/submissions?formId={id}")).await;
    assert_eq!(one["columns"][1]["label"], "참가 일자");
    assert_eq!(one["submissions"][1]["answers"][1]["value"], json!(["토", "일"]));
    assert_eq!(one["submissions"][0]["answers"][1]["value"], Value::Null);

    for (search, count) in [("하늘", 1), ("sky@", 1), ("토", 1), ("email", 0), ("%", 0)] {
        let search = search.replace('%', "%25");
        let (_, found) = get(format!("/api/forms/submissions?search={search}")).await;
        assert_eq!(found["total"], count, "{search}");
    }
    for (period, status) in [
        ("from=2020-01-01&to=2020-01-31", 200),
        ("from=2020-01-31&to=2020-01-01", 400),
        ("days=0", 400),
    ] {
        let (answered, found) = get(format!("/api/forms/submissions?{period}")).await;
        assert_eq!(answered, status, "{period}");
        assert_ne!(found["total"], 3, "{period}");
    }

    // Reading, exporting, and deleting leave a record without the answers.
    let second = one["submissions"][0]["id"].as_str().unwrap();
    let path = format!("/api/forms/submissions/{second}");
    let (status, whole) = get(path.clone()).await;
    assert_eq!((status, &whole["values"]["news"]), (200, &json!(false)));
    assert_eq!(whole["fields"][2]["details"], "행사가 끝나면 지웁니다.");

    let export = |body: Value| post("/api/forms/submissions/export", body);
    for (reason, detail, status) in [
        ("other", "", 400),
        ("fun", "", 422),
        ("other", "축제 명단", 200),
        ("work", "", 200),
    ] {
        let body = json!({ "formId": id, "reason": reason, "reasonDetail": detail, "search": "하늘" });
        let (answered, file) = export(body).await;
        assert_eq!(answered, status, "{reason} {detail}: {file}");
        if status == 200 {
            assert_eq!(file["columns"].as_array().unwrap().len(), 3);
            assert_eq!(file["submissions"].as_array().unwrap().len(), 1);
        }
    }

    let (status, _) = send(reqwest::Method::DELETE, path.clone(), None).await;
    assert_eq!(status, 200);
    assert_eq!(get(path).await.0, 404);
    post("/api/forms/submit", json!({ "formId": id, "values": { "name": "박서준" } })).await;
    let (_, one) = get(format!("/api/forms/submissions?formId={id}")).await;
    assert_eq!(one["submissions"][0]["number"], 3, "2 stays unused");
    let (_, form) = get(format!("/api/forms/{id}")).await;
    assert_eq!(form["submissionCount"], 2);

    let (_, log) = get("/api/audit-log?pageSize=100".into()).await;
    let recorded = |name: &str| {
        let events = log["events"].as_array().unwrap();
        let of_name = events.iter().filter(|event| event["name"] == name);
        of_name.cloned().collect::<Vec<_>>()
    };
    assert_eq!(recorded("forms.submission-viewed").len(), 1);
    assert_eq!(recorded("forms.submission-deleted").len(), 1);
    let exported = recorded("forms.submissions-exported");
    assert_eq!(exported.len(), 2, "refused exports are not on record");
    let latest = exported[0].to_string();
    assert!(latest.contains(r#""reason":"work""#) && latest.contains(r#""count":1"#), "{latest}");
    assert!(latest.contains(r#""searched":true"#) && latest.contains(r#""numbers":"1""#));
    for private in ["하늘", "도윤", "Sky"] {
        assert!(!log.to_string().contains(private), "{private} is in the log");
    }

    let (status, _) = send(reqwest::Method::DELETE, format!("/api/forms/{id}"), None).await;
    assert_eq!(status, 200);
    let (_, left) = get("/api/forms/submissions".into()).await;
    assert_eq!(left["total"], 1);
    let anonymous = client.get(server.url("/api/forms/submissions")).send().await.unwrap();
    assert_eq!(anonymous.status(), 401);
}

#[tokio::test]
async fn assembled_system_keeps_edits_of_forms_that_someone_else_made() {
    use reqwest::Method;
    use serde_json::json;

    let server = start().await;
    let client = reqwest::Client::new();
    let (admin, _) = sign_in(&client, &server, ADMIN).await;
    add_user(&client, &server, &admin, "haneul").await;
    let (haneul, _) = sign_in(&client, &server, "haneul").await;
    let send = async |method: Method, path: &str, token: &str, body: Value| {
        let request = client.request(method, server.url(path)).bearer_auth(token);
        let response = request.json(&body).send().await.unwrap();
        (response.status().as_u16(), response.json::<Value>().await.unwrap_or_default())
    };

    let form = json!({
        "name": "문의",
        "fields": [{ "id": "email", "label": "이메일", "kind": "email" }],
    });
    let (code, form) = send(Method::POST, "/api/forms", &admin, form).await;
    assert_eq!((code, &form["edits"]), (200, &json!({})), "{form}");
    let id = form["id"].as_str().unwrap();
    let path = format!("/api/forms/{id}");

    let renamed = json!({ "name": "문의하기", "base": { "name": 0 } });
    let (code, form) = send(Method::PUT, &path, &haneul, renamed).await;
    assert_eq!(code, 200, "{form}");
    let edit = &form["edits"]["name"];
    assert_eq!((&edit["revision"], &edit["editedBy"]), (&1.into(), &"haneul".into()));

    // Someone who still has the first version on screen changes something else.
    let described = json!({ "description": "답을 드립니다.", "base": { "description": 0 } });
    let (code, form) = send(Method::PUT, &path, &admin, described).await;
    assert_eq!((code, &form["name"]), (200, &"문의하기".into()));

    let mine = |seen: i32| json!({ "name": "질문", "base": { "name": seen } });
    let (code, refused) = send(Method::PUT, &path, &admin, mine(0)).await;
    assert_eq!((code, &refused["code"]), (409, &"EDIT_CONFLICT".into()));
    assert_eq!(refused["conflicts"].as_array().unwrap().len(), 1);
    assert_eq!(refused["conflicts"][0]["part"], "name");
    assert_eq!(refused["conflicts"][0]["edit"]["editedBy"], "haneul");
    let (_, kept) = send(Method::GET, &path, &admin, Value::Null).await;
    assert_eq!(kept["name"], "문의하기");
    assert_eq!(send(Method::PUT, &path, &admin, mine(1)).await.0, 200);
    let (code, same) = send(Method::PUT, &path, &haneul, mine(1)).await;
    assert_eq!((code, &same["edits"]["name"]["revision"]), (200, &2.into()));

    assert_eq!(send(Method::DELETE, &path, &haneul, Value::Null).await.0, 200);
    for method in [Method::GET, Method::PUT, Method::DELETE] {
        let (code, gone) = send(method, &path, &admin, json!({ "name": "질문" })).await;
        assert_eq!((code, &gone["code"]), (410, &"DELETED".into()));
        assert_eq!(gone["deletedBy"], "haneul");
        assert!(gone["deletedAt"].is_string());
    }
    let public = client.get(server.url(&format!("/api/forms/public?id={id}")));
    let public = public.send().await.unwrap();
    assert_eq!(public.status(), 404);
    assert!(!public.text().await.unwrap().contains("haneul"));
}

/// How many files of responses are on the disk.
fn stored_response_files(server: &Server) -> usize {
    fn count(directory: &std::path::Path) -> usize {
        let Ok(entries) = std::fs::read_dir(directory) else {
            return 0;
        };
        entries
            .map(|entry| entry.unwrap().path())
            .map(|path| if path.is_dir() { count(&path) } else { 1 })
            .sum()
    }
    count(&server._workdir.path().join("storage").join("forms"))
}

#[tokio::test]
async fn assembled_system_keeps_files_of_form_responses_private() {
    use reqwest::multipart::{Form, Part};
    use serde_json::json;

    let server = start().await;
    let client = reqwest::Client::new();
    let token = admin_token(&client, &server).await;
    let admin = async |request: reqwest::RequestBuilder| {
        let response = request.bearer_auth(&token).send().await.unwrap();
        let status = response.status().as_u16();
        (status, response.json::<Value>().await.unwrap_or_default())
    };
    let form = json!({
        "name": "참가 신청",
        "fields": [
            { "id": "list", "label": "명단", "kind": "file", "required": true, "maxFiles": 2 },
            { "id": "name", "label": "이름", "kind": "text" },
        ],
    });
    let (status, form) = admin(client.post(server.url("/api/forms")).json(&form)).await;
    assert_eq!((status, &form["fields"][0]["maxFiles"]), (200, &json!(2)), "{form}");
    let id = form["id"].as_str().unwrap();

    let pdf: &[u8] = b"%PDF-1.7 names of people";
    let large = [pdf, &vec![0; 10 * 1024 * 1024]].concat();
    let submit = async |files: &[(&'static str, &'static str, &[u8])], answers_first: bool| {
        let answers = json!({ "formId": id, "values": { "name": "김하늘" } }).to_string();
        let mut body = Form::new();
        if answers_first {
            body = body.text("response", answers.clone());
        }
        for (field, name, bytes) in files {
            body = body.part(*field, Part::bytes(bytes.to_vec()).file_name(*name));
        }
        if !answers_first {
            body = body.text("response", answers);
        }
        let request = client.post(server.url("/api/forms/submit-files")).multipart(body);
        // The server may answer before it has read a body that is too large.
        request.send().await.map_or(0, |response| response.status().as_u16())
    };
    for (files, answers_first, expected) in [
        (vec![("list", "명단.html", b"<script>".as_slice())], true, 415),
        (vec![("list", "명단.pdf", pdf); 3], true, 400),
        (vec![("list", "명단.pdf", b"".as_slice())], true, 400),
        (vec![("name", "명단.pdf", pdf)], true, 400),
        (vec![("list", "명단.pdf", pdf)], false, 400),
        (vec![], true, 400),
    ] {
        assert_eq!(submit(&files, answers_first).await, expected, "{files:?}");
    }
    assert_ne!(submit(&[("list", "명단.pdf", &large)], true).await, 200);
    let without = json!({ "formId": id, "values": { "name": "김하늘" } });
    let without = client.post(server.url("/api/forms/submit")).json(&without);
    assert_eq!(without.send().await.unwrap().status(), 400);
    let (_, inbox) = admin(client.get(server.url("/api/forms/submissions"))).await;
    assert_eq!(inbox["total"], 0);
    assert_eq!(stored_response_files(&server), 0, "refused files are gone");

    let two = [("list", "참가자 명단.pdf", pdf), ("list", "notice.exe", pdf)];
    assert_eq!(submit(&two, true).await, 200);
    assert_eq!(stored_response_files(&server), 2);

    // Lists leave files out, although their names can be searched.
    let found = client.get(server.url("/api/forms/submissions?search=참가자"));
    let (_, found) = admin(found).await;
    assert_eq!(found["submissions"][0]["answers"], json!([{ "kind": "text", "value": "김하늘" }]));
    let response = found["submissions"][0]["id"].as_str().unwrap();
    let response = server.url(&format!("/api/forms/submissions/{response}"));
    let (_, whole) = admin(client.get(&response)).await;
    assert_eq!(whole["values"]["list"], json!(["참가자 명단.pdf", "notice.exe.pdf"]));
    let files = whole["files"].as_array().unwrap();
    assert_eq!((files.len(), &files[0]["sizeBytes"]), (2, &json!(pdf.len())));

    let first = files.iter().find(|file| file["name"] == "참가자 명단.pdf").unwrap();
    let address = server.url(&format!("/api/forms/files/{}", first["id"].as_str().unwrap()));
    let stranger = client.get(&address).send().await.unwrap();
    assert_eq!(stranger.status(), 401, "files have no public address");
    let served = client.get(&address).bearer_auth(&token).send().await.unwrap();
    assert_eq!(served.status(), 200);
    let header = |name: &str| served.headers()[name].to_str().unwrap().to_string();
    assert!(header("content-disposition").starts_with("attachment; filename*=UTF-8''%EC%B0%B8"));
    assert_eq!(header("cache-control"), "private, no-store");
    assert_eq!(served.bytes().await.unwrap(), pdf);

    let export = json!({ "formId": id, "reason": "work" });
    let export = client.post(server.url("/api/forms/submissions/export")).json(&export);
    let (_, export) = admin(export).await;
    assert_eq!(
        export["submissions"][0]["answers"][0]["value"],
        json!(["참가자 명단.pdf", "notice.exe.pdf"])
    );
    let (_, log) = admin(client.get(server.url("/api/audit-log?pageSize=100"))).await;
    let log = log.to_string();
    assert_eq!(log.matches(r#""forms.file-downloaded""#).count(), 1);
    assert!(!log.contains("참가자"), "names of files stay out of the log");

    assert_eq!(admin(client.delete(&response)).await.0, 200);
    assert_eq!(stored_response_files(&server), 0, "files go with their response");
    assert_eq!(admin(client.get(&address)).await.0, 404);
    assert_eq!(submit(&two, true).await, 200);
    let form = server.url(&format!("/api/forms/{id}"));
    assert_eq!(admin(client.delete(&form)).await.0, 200);
    assert_eq!(stored_response_files(&server), 0, "and with their form");
}

#[tokio::test]
async fn assembled_system_redirects_legacy_pages_before_authentication() {
    let server = start().await;
    let client = reqwest::Client::new();

    let anonymous = client
        .get(server.url("/api/redirects"))
        .send()
        .await
        .unwrap();
    assert_eq!(anonymous.status(), 401, "redirect management is protected");

    let token = admin_token(&client, &server).await;
    let created = client
        .post(server.url("/api/redirects"))
        .bearer_auth(&token)
        .json(&serde_json::json!({
            "sourcePath": "/legacy-pricing",
            "destinationPath": "/pricing",
            "enabled": true,
        }))
        .send()
        .await
        .unwrap();
    assert_eq!(created.status(), 200);
    let redirect: Value = created.json().await.unwrap();
    assert_eq!(redirect["sourcePath"], "/legacy-pricing");

    let no_follow = reqwest::Client::builder()
        .redirect(reqwest::redirect::Policy::none())
        .build()
        .unwrap();
    let legacy_page = no_follow
        .get(server.url("/legacy-pricing?campaign=spring"))
        .send()
        .await
        .unwrap();
    assert_eq!(
        legacy_page.status(),
        StatusCode::PERMANENT_REDIRECT,
        "a redirect must run before page authentication"
    );
    assert_eq!(legacy_page.headers()["location"], "/pricing");
    assert_eq!(
        legacy_page.headers()["cache-control"],
        "no-store",
        "a browser must ask again once the rule has changed"
    );

    let disabled = client
        .post(server.url("/api/redirects"))
        .bearer_auth(&token)
        .json(&serde_json::json!({
            "sourcePath": "/paused-legacy-page",
            "destinationPath": "https://example.com/new-home",
            "enabled": false,
        }))
        .send()
        .await
        .unwrap();
    assert_eq!(disabled.status(), 200);
    let paused_page = no_follow
        .get(server.url("/paused-legacy-page"))
        .send()
        .await
        .unwrap();
    assert_eq!(
        paused_page.status(),
        StatusCode::TEMPORARY_REDIRECT,
        "a disabled rule must fall through to normal page authentication"
    );

    let reserved = client
        .post(server.url("/api/redirects"))
        .bearer_auth(&token)
        .json(&serde_json::json!({
            "sourcePath": "/api/legacy",
            "destinationPath": "/pricing",
        }))
        .send()
        .await
        .unwrap();
    assert_eq!(
        reserved.status(),
        400,
        "API routes cannot be redirect sources"
    );

    // Pages of the template, of a plugin, of a collection, and of settings.
    for page in ["/signin", "/media", "/content/pages", "/media/settings"] {
        let refused = client
            .post(server.url("/api/redirects"))
            .bearer_auth(&token)
            .json(&serde_json::json!({ "sourcePath": page, "destinationPath": "/pricing" }))
            .send()
            .await
            .unwrap();
        assert_eq!(refused.status(), 400, "{page} belongs to the admin");
    }

    let db = Database::connect(server.writable_database_url())
        .await
        .unwrap();
    // Earlier versions accepted such a rule, which locked everyone out.
    db.execute_raw(Statement::from_string(
        DbBackend::Sqlite,
        "UPDATE redirects_rules SET source_path = '/signin' WHERE source_path = '/legacy-pricing'",
    ))
    .await
    .unwrap();
    let sign_in = no_follow.get(server.url("/signin")).send().await.unwrap();
    assert!(!sign_in.status().is_redirection(), "{}", sign_in.status());

    let event = db
        .query_one_raw(Statement::from_string(
            DbBackend::Sqlite,
            "SELECT audit, payload FROM events WHERE name = 'redirects.created' ORDER BY id DESC LIMIT 1",
        ))
        .await
        .unwrap()
        .expect("a new redirect must be audited");
    let audit: bool = event.try_get("", "audit").unwrap();
    let payload: Value = event.try_get("", "payload").unwrap();
    assert!(audit);
    assert_eq!(payload["sourcePath"], "/paused-legacy-page");
    assert!(payload.get("destinationPath").is_some());
}

/// Browsers send every letter outside of ASCII in its percent-encoded form.
#[tokio::test]
async fn assembled_system_redirects_addresses_as_browsers_send_them() {
    let server = start().await;
    let client = reqwest::Client::builder()
        .redirect(reqwest::redirect::Policy::none())
        .build()
        .unwrap();
    let token = admin_token(&client, &server).await;
    for (typed, kept, visited) in [
        ("/공지/여름", "/공지/여름", "/%EA%B3%B5%EC%A7%80/%EC%97%AC%EB%A6%84"),
        // As it is copied from the address bar.
        ("/%EA%B3%B5%EC%A7%80", "/공지", "/%EA%B3%B5%EC%A7%80"),
        ("/old%20page", "/old%20page", "/old%20page"),
        ("/old-gallery/", "/old-gallery", "/old-gallery"),
        ("/old-news", "/old-news", "/old-news/"),
    ] {
        let created: Value = client
            .post(server.url("/api/redirects"))
            .bearer_auth(&token)
            .json(&serde_json::json!({ "sourcePath": typed, "destinationPath": "/새-주소" }))
            .send()
            .await
            .unwrap()
            .json()
            .await
            .unwrap();
        assert_eq!(created["sourcePath"], kept, "{typed}: {created}");

        let answer = client.get(server.url(visited)).send().await.unwrap();
        assert_eq!(answer.status(), StatusCode::PERMANENT_REDIRECT, "{visited}");
        assert_eq!(answer.headers()["location"], "/%EC%83%88-%EC%A3%BC%EC%86%8C");
    }
}

/// Sends a request about redirects, and gives the status and the answer.
async fn redirects(
    client: &reqwest::Client,
    server: &Server,
    token: &str,
    method: reqwest::Method,
    path: &str,
    body: Value,
) -> (StatusCode, Value) {
    let answer = client
        .request(method, server.url(&format!("/api/redirects{path}")))
        .bearer_auth(token)
        .json(&body)
        .send()
        .await
        .unwrap();
    (answer.status(), answer.json().await.unwrap())
}

#[tokio::test]
async fn assembled_system_finds_and_changes_redirects() {
    use reqwest::Method;

    let server = start().await;
    let client = reqwest::Client::new();
    let token = admin_token(&client, &server).await;
    let send = |method, path: String, body| {
        let (client, server, token) = (&client, &server, &token);
        async move { redirects(client, server, token, method, &path, body).await }
    };
    let rule = |source: &str, destination: &str| {
        serde_json::json!({ "sourcePath": source, "destinationPath": destination })
    };
    let mut ids = HashMap::new();
    for (source, destination) in [
        ("/b", "/c"),
        ("/a", "/b"),
        ("/공지", "https://example.com/news"),
        ("/100%25", "/sale"),
    ] {
        let (status, created) = send(Method::POST, String::new(), rule(source, destination)).await;
        assert_eq!(status, 200, "{created}");
        ids.insert(source, created["id"].as_str().unwrap().to_string());
    }

    // By the old address, in both addresses, and with letters that mean themselves.
    for (query, total, expected) in [
        ("", 4, vec!["/100%25", "/a", "/b", "/공지"]),
        ("?pageSize=3&page=2", 4, vec!["/공지"]),
        ("?search=EXAMPLE.com", 1, vec!["/공지"]),
        ("?search=%2FB", 2, vec!["/a", "/b"]),
        // As it is copied from the address bar.
        ("?search=%252F%25EA%25B3%25B5", 0, vec![]),
        ("?search=%2F%25EA%25B3%25B5", 1, vec!["/공지"]),
        ("?search=_", 0, vec![]),
    ] {
        let (_, found) = send(Method::GET, query.to_string(), Value::Null).await;
        let sources: Vec<_> = found["redirects"]
            .as_array()
            .unwrap()
            .iter()
            .map(|rule| rule["sourcePath"].as_str().unwrap())
            .collect();
        assert_eq!((found["total"].as_i64(), sources), (Some(total), expected), "{query}");
    }

    // Each reason has a code, so the page can say it at the field it is about.
    for (source, destination, status, code) in [
        ("old", "/new", 400, "SOURCE_INVALID"),
        ("/", "/new", 400, "SOURCE_HOME"),
        ("/api/old", "/new", 400, "SOURCE_RESERVED"),
        // The old address first, whatever is wrong with the new one.
        ("/signin", "example.com", 400, "SOURCE_ADMIN_PAGE"),
        ("/%EA%B3%B5%EC%A7%80/", "/new", 409, "SOURCE_TAKEN"),
        ("/%73ignin", "/new", 400, "SOURCE_ADMIN_PAGE"),
        ("/old", "example.com", 400, "DESTINATION_INVALID"),
        ("/old", "/old/?x=1", 400, "SAME_ADDRESS"),
        ("/c", "/a", 409, "REDIRECT_LOOP"),
    ] {
        let (refused, body) = send(Method::POST, String::new(), rule(source, destination)).await;
        assert_eq!((refused.as_u16(), &body["code"]), (status, &code.into()), "{source}");
        if code == "SOURCE_TAKEN" {
            assert_eq!(body["usedBy"], "/공지");
        }
    }

    // What is off sends nobody around in circles, until someone turns it on.
    let mut idle = rule("/c", "/a");
    idle["enabled"] = false.into();
    let (status, created) = send(Method::POST, String::new(), idle).await;
    assert_eq!(status, 200, "{created}");
    let idle = format!("/{}", created["id"].as_str().unwrap());
    let on = serde_json::json!({ "enabled": true });
    let off = serde_json::json!({ "enabled": false });
    let (status, body) = send(Method::PATCH, idle.clone(), on.clone()).await;
    assert_eq!((status.as_u16(), &body["code"]), (409, &"REDIRECT_LOOP".into()));

    // Turning a rule off keeps what someone else has changed in the meantime.
    let first = format!("/{}", ids["/a"]);
    let moved = serde_json::json!({ "destinationPath": "/elsewhere" });
    assert_eq!(send(Method::PATCH, first.clone(), moved).await.0, 200);
    let (_, changed) = send(Method::PATCH, first.clone(), off.clone()).await;
    assert_eq!(changed["destinationPath"], "/elsewhere");
    assert_eq!(changed["enabled"], false);
    assert_eq!(send(Method::PATCH, idle, on).await.0, 200, "the way round is open");

    let db = Database::connect(server.writable_database_url()).await.unwrap();
    let kept = db
        .query_all_raw(Statement::from_string(
            DbBackend::Sqlite,
            "SELECT payload FROM events WHERE name = 'redirects.changed' ORDER BY id",
        ))
        .await
        .unwrap();
    let kept: Vec<Value> = kept.iter().map(|row| row.try_get("", "payload").unwrap()).collect();
    assert_eq!(
        kept[1]["changes"],
        serde_json::json!([{ "key": "enabled", "before": true, "after": false }])
    );

    // A rule from an earlier version for a page of the admin can be turned off.
    db.execute_raw(Statement::from_string(
        DbBackend::Sqlite,
        "UPDATE redirects_rules SET source_path = '/signin' WHERE source_path = '/b'",
    ))
    .await
    .unwrap();
    let second = format!("/{}", ids["/b"]);
    assert_eq!(send(Method::PATCH, second.clone(), off).await.0, 200);
    assert_eq!(send(Method::DELETE, second.clone(), Value::Null).await.0, 200);
    assert_eq!(send(Method::DELETE, second, Value::Null).await.0, 404);
}

/// Whoever runs the server has to learn from its log what an upgrade has changed.
#[tokio::test]
async fn assembled_system_tells_which_redirects_an_upgrade_changed() {
    let rule = |id: &str, source: &str, destination: &str| {
        format!(
            "INSERT INTO redirects_rules (id, source_path, destination_path, enabled, created_by, created_at, updated_at) VALUES ('{id}', '{source}', '{destination}', TRUE, 'admin', '2026-01-0{id}T00:00:00+00:00', '2026-01-0{id}T00:00:00+00:00')"
        )
    };
    let rules = [
        rule("1", "/공지", "/typed"),
        rule("2", "/%EA%B3%B5%EC%A7%80", "/new"),
        rule("3", "/a", "/b"),
        rule("4", "/b", "/a"),
    ];
    let server = restart_after(start().await, &rules.each_ref().map(String::as_str)).await;
    let log = server.log();
    let line = |text: &str| {
        let found = log.lines().find(|line| line.contains(text));
        found.unwrap_or_else(|| panic!("{text} is not in the log: {log}"))
    };
    assert!(line("Removed a redirect").contains("/typed"));
    let turned_off = line("Turned off a redirect");
    assert!(turned_off.contains("source=\"/b\""), "{turned_off}");
}

const SETUP_KEY: &str = "7F3K-92QX-LM4D";

fn setup_request(key: &str) -> Value {
    serde_json::json!({
        "setupKey": key,
        "username": "firstadmin",
        "name": "김하늘",
        "email": "sky@example.com",
        "password": PASSWORD,
    })
}

#[tokio::test]
async fn assembled_system_creates_the_first_administrator_once() {
    let server = start_with(&[("YEOLLIN_SETUP_KEY", SETUP_KEY)]).await;
    let client = reqwest::Client::new();
    let setup = server.url("/api/auth/setup");

    let status: Value = client.get(&setup).send().await.unwrap().json().await.unwrap();
    assert_eq!(status["required"], true);

    // The address alone must not be enough.
    let refused = client
        .post(&setup)
        .json(&setup_request("AAAA-AAAA-AAAA"))
        .send()
        .await
        .unwrap();
    assert_eq!(refused.status(), 401);

    let checked: Value = client
        .post(server.url("/api/auth/setup/verify"))
        .json(&serde_json::json!({ "setupKey": "7f3k92qxlm4d" }))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(checked["accepted"], true, "separators and case do not matter");
    assert_eq!(checked["remainingAttempts"], 4);

    // A rejected form must leave the key usable.
    let mut weak = setup_request(SETUP_KEY);
    weak["password"] = "short".into();
    let weak = client.post(&setup).json(&weak).send().await.unwrap();
    assert_eq!(weak.status(), 400);

    // Two people finishing at the same moment must not both become the owner.
    let body = setup_request(SETUP_KEY);
    let mut rival = setup_request(SETUP_KEY);
    rival["username"] = "rivaladmin".into();
    let (first, second) = tokio::join!(
        client.post(&setup).json(&body).send(),
        client.post(&setup).json(&rival).send(),
    );
    let mut statuses = [first.unwrap(), second.unwrap()];
    statuses.sort_by_key(|response| response.status());
    let [created, lost] = statuses;
    assert_eq!(created.status(), 200);
    assert!(lost.status().is_client_error(), "{}", lost.status());

    let tokens: Value = created.json().await.unwrap();
    let token = tokens["access_token"].as_str().unwrap();
    let me: Value = client
        .get(server.url("/api/auth/me"))
        .bearer_auth(token)
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(me["role"], "admin");
    assert_eq!(me["name"], "김하늘");

    // Exactly one account exists, and the door is shut behind it.
    let users: Value = client
        .get(server.url("/api/auth/users"))
        .bearer_auth(token)
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(users["total"], 1);
    let status: Value = client.get(&setup).send().await.unwrap().json().await.unwrap();
    assert_eq!(status["required"], false);
    let replay = client
        .post(&setup)
        .json(&setup_request(SETUP_KEY))
        .send()
        .await
        .unwrap();
    assert_eq!(replay.status(), 404);

    // The site name set during setup is public; changing it is not.
    let site = serde_json::json!({
        "name": "한빛문화재단", "defaultLocale": "ko", "timeZone": "Asia/Seoul"
    });
    let anonymous = client
        .patch(server.url("/api/site/settings"))
        .json(&site)
        .send()
        .await
        .unwrap();
    assert_eq!(anonymous.status(), 401);
    let saved = client
        .patch(server.url("/api/site/settings"))
        .bearer_auth(token)
        .json(&site)
        .send()
        .await
        .unwrap();
    assert_eq!(saved.status(), 200);
    let public: Value = client
        .get(server.url("/api/site/public"))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(public["name"], "한빛문화재단");
}

#[tokio::test]
async fn assembled_system_tells_who_is_behind_the_site() {
    use reqwest::Method;
    use serde_json::json;

    let server = start().await;
    let client = reqwest::Client::new();
    let (admin, _) = sign_in(&client, &server, ADMIN).await;
    add_user(&client, &server, &admin, "member").await;
    let (member, _) = sign_in(&client, &server, "member").await;
    let change = async |token: &str, changes: Value| {
        let request = client.request(Method::PATCH, server.url("/api/site/settings"));
        let response = request.bearer_auth(token).json(&changes).send().await.unwrap();
        (response.status().as_u16(), response.json::<Value>().await.unwrap_or_default())
    };
    // Without an account.
    let ask = async |query: &str| {
        let path = format!("/api/site/public{query}");
        let response = client.get(server.url(&path)).send().await.unwrap();
        response.json::<Value>().await.unwrap()
    };
    let blank = json!({
        "organization": "", "representative": "", "registrationNumber": "", "address": "",
        "phone": "", "fax": "", "email": "", "copyright": "", "note": "",
    });
    let empty = ask("").await;
    assert_eq!((&empty["name"], &empty["names"], &empty["info"]), (&"".into(), &json!({}), &blank));
    assert_eq!(empty["search"], json!({ "title": "", "description": "" }));

    // The first setup only knows one name.
    let setup = json!({
        "name": "한빛문화재단", "languages": [
            { "code": "en", "public": true }, { "code": "ja", "public": false },
        ],
    });
    let (code, saved) = change(&admin, setup).await;
    assert_eq!((code, &saved["texts"]["ko"]["name"]), (200, &"한빛문화재단".into()));
    let info = json!({
        "contact": { "phone": "02-123-4567~8", "registrationNumber": "1238212345" },
        "texts": {
            "ko": { "address": "서울시 종로구", "note": "평일 9시~18시\n주말 휴무" },
            "en": { "name": "Hanbit Foundation" },
        },
    });
    assert_eq!(change(&member, info.clone()).await.0, 403);
    assert_eq!(change(&admin, info).await.0, 200);

    // Two people write in the same language, and neither undoes what the other did.
    let address = json!({ "texts": { "en": { "address": "Jongno-gu, Seoul" } } });
    let (_, saved) = change(&admin, address).await;
    assert_eq!(saved["texts"]["en"]["name"], "Hanbit Foundation");
    let fax = json!({ "contact": { "fax": "02-123-4569" }, "texts": { "ja": { "name": "ハンビッ" } } });
    let (_, saved) = change(&admin, fax).await;
    assert_eq!(saved["contact"]["phone"], "02-123-4567~8");

    let english = ask("?locale=en").await;
    assert_eq!((&english["name"], &english["locale"]), (&"Hanbit Foundation".into(), &"en".into()));
    // Not Japanese, which is not public yet.
    assert_eq!(english["names"], json!({ "en": "Hanbit Foundation", "ko": "한빛문화재단" }));
    let told = &english["info"];
    assert_eq!(told["registrationNumber"], "123-82-12345");
    assert_eq!((&told["address"], &told["note"]), (&"Jongno-gu, Seoul".into(), &"평일 9시~18시\n주말 휴무".into()));
    assert_eq!(english["search"]["title"], "Hanbit Foundation");
    for query in ["", "?locale=ja", "?locale=fr"] {
        let site = ask(query).await;
        assert_eq!((&site["name"], &site["locale"]), (&"한빛문화재단".into(), &"ko".into()), "{query}");
    }

    for (changes, expected) in [
        (json!({ "name": " " }), "NAME_REQUIRED"),
        (json!({ "texts": { "ko": { "name": "" } } }), "NAME_REQUIRED"),
        (json!({ "texts": { "fr": { "name": "Hanbit" } } }), "BAD_REQUEST"),
        (json!({ "contact": { "email": "help" } }), "BAD_REQUEST"),
        (json!({ "contact": { "registrationNumber": "123" } }), "BAD_REQUEST"),
        (json!({ "contact": { "mobile": "010" } }), "BAD_REQUEST"),
    ] {
        let (code, answer) = change(&admin, changes.clone()).await;
        assert_eq!((code, &answer["code"]), (400, &expected.into()), "{changes}");
    }

    // Nothing disappears from the site when the default language is another one.
    let (code, saved) = change(&admin, json!({ "defaultLocale": "en" })).await;
    assert_eq!((code, &saved["name"]), (200, &"Hanbit Foundation".into()));
    let site = ask("").await;
    assert_eq!((&site["info"]["address"], &site["info"]["note"]), (&"Jongno-gu, Seoul".into(), &"평일 9시~18시\n주말 휴무".into()));
    assert_eq!(ask("?locale=ko").await["info"]["address"], "서울시 종로구");
}

#[tokio::test]
async fn assembled_system_keeps_names_in_another_default_language() {
    use reqwest::Method;
    use serde_json::json;

    let server = start().await;
    let client = reqwest::Client::new();
    let (admin, _) = sign_in(&client, &server, ADMIN).await;
    let done = async |method: Method, path: &str, body: Value| {
        let request = client.request(method, server.url(path)).bearer_auth(&admin).json(&body);
        let response = request.send().await.unwrap();
        let code = response.status().as_u16();
        let answer = response.json::<Value>().await.unwrap_or_default();
        assert_eq!(code, 200, "{path}: {answer}");
        answer
    };
    let lacking = async || {
        let progress = done(Method::GET, "/api/site/languages/progress", Value::Null).await;
        progress["lacking"].clone()
    };
    let settings = "/api/site/settings";
    let languages = json!([{ "code": "en", "public": true }, { "code": "ja", "public": true }]);
    done(Method::PATCH, settings, json!({ "languages": languages })).await;
    // Every site begins with these, in English and Korean.
    assert_eq!(lacking().await, json!(["ja"]));
    let policies = done(Method::GET, "/api/policies", Value::Null).await;
    for policy in policies["policies"].as_array().unwrap() {
        let path = format!("/api/policies/{}", policy["id"].as_str().unwrap());
        let names = json!({ "names": { "en": policy["names"]["en"], "ja": "規約" } });
        done(Method::PATCH, &path, names).await;
    }
    assert_eq!(lacking().await, json!([]));

    // Japanese comes before Korean, so that a guess by the order of the codes is wrong.
    let board = async |slug: &str, names: Value| {
        let board = json!({
            "slug": slug, "names": names, "categoriesEnabled": true,
            "addCategories": [{ "names": { "ja": "行事", "ko": "행사" } }],
        });
        let board = done(Method::POST, "/api/boards", board).await;
        format!("/api/boards/{}", board["id"].as_str().unwrap())
    };
    let notices = board("notices", json!({ "ja": "お知らせ", "ko": "공지" })).await;
    let news = board("news", json!({ "en": "News", "ja": "ニュース", "ko": "소식" })).await;
    let deleted = board("press", json!({ "ja": "報道", "ko": "보도자료" })).await;
    done(Method::DELETE, &deleted, Value::Null).await;
    let category = json!({ "names": { "ja": "会員", "ko": "회원" } });
    done(Method::POST, "/api/faq/categories", category).await;
    assert_eq!(lacking().await, json!(["en"]));

    done(Method::PATCH, settings, json!({ "defaultLocale": "en" })).await;
    let names = async |board: &str| {
        let board = done(Method::GET, board, Value::Null).await;
        json!([board["names"]["en"], board["categories"][0]["names"]["en"]])
    };
    assert_eq!(names(&notices).await, json!(["공지", "행사"]));
    assert_eq!(names(&news).await, json!(["News", "행사"]), "someone has written that name");
    let faq = client.get(server.url("/api/faq/public")).send().await.unwrap();
    assert_eq!(faq.json::<Value>().await.unwrap()["categories"][0]["name"], "회원");
    assert_eq!(lacking().await, json!([]), "Korean has every name");

    // It was in the trash when the language changed.
    let id = deleted.rsplit('/').next().unwrap();
    done(Method::POST, "/api/trash/restore", json!({ "ids": [id] })).await;
    assert_eq!(names(&deleted).await, json!(["보도자료", "행사"]));
}

#[tokio::test]
async fn assembled_system_throttles_setup_keys() {
    let server = start_with(&[("YEOLLIN_SETUP_KEY", SETUP_KEY)]).await;
    let client = reqwest::Client::new();
    let verify = server.url("/api/auth/setup/verify");

    for remaining in (0..5).rev() {
        let answer: Value = client
            .post(&verify)
            .json(&serde_json::json!({ "setupKey": "AAAA-AAAA-AAAA" }))
            .send()
            .await
            .unwrap()
            .json()
            .await
            .unwrap();
        assert_eq!(answer["accepted"], false);
        assert_eq!(answer["remainingAttempts"], remaining);
    }

    // Locked for the right key as well, and on both endpoints.
    let locked = client
        .post(&verify)
        .json(&serde_json::json!({ "setupKey": SETUP_KEY }))
        .send()
        .await
        .unwrap();
    assert_eq!(locked.status(), 429);
    let locked = client
        .post(server.url("/api/auth/setup"))
        .json(&setup_request(SETUP_KEY))
        .send()
        .await
        .unwrap();
    assert_eq!(locked.status(), 429);
}

#[tokio::test]
async fn setup_stays_closed_when_the_environment_names_an_administrator() {
    let server = start().await;
    let status: Value = reqwest::get(server.url("/api/auth/setup"))
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(status["required"], false);
}

#[tokio::test]
async fn assembled_system_limits_guesses_at_the_current_password() {
    let server = start().await;
    let client = reqwest::Client::new();
    let token = admin_token(&client, &server).await;
    let change = |current: &'static str| {
        client
            .post(server.url("/api/auth/password"))
            .bearer_auth(&token)
            .json(&serde_json::json!({
                "currentPassword": current,
                "newPassword": "a-replacement-password",
            }))
            .send()
    };

    for _ in 0..5 {
        assert_eq!(change("a-wrong-guess").await.unwrap().status(), 401);
    }
    assert_eq!(change(PASSWORD).await.unwrap().status(), 429);
    // Guessing here must not lock the owner out of signing in.
    assert_eq!(login(&client, &server, PASSWORD).await.status(), 200);
}

#[tokio::test]
async fn assembled_system_hides_plugins_from_the_menu() {
    let server = start().await;
    let client = reqwest::Client::new();
    let admin = admin_token(&client, &server).await;
    add_user(&client, &server, &admin, "haneul").await;
    let (member, _) = sign_in(&client, &server, "haneul").await;
    let show = async |token: &str, plugin: &str, shown: bool| {
        let path = format!("/api/plugins/{plugin}/menu");
        let request = client.put(server.url(&path)).bearer_auth(token);
        let request = request.json(&serde_json::json!({ "shown": shown }));
        let response = request.send().await.unwrap();
        (response.status().as_u16(), response.json::<Value>().await.unwrap())
    };
    let get = async |token: &str, path: &str| {
        let request = client.get(server.url(path)).bearer_auth(token);
        let response = request.send().await.unwrap();
        (response.status().as_u16(), response.json::<Value>().await.unwrap())
    };

    assert_eq!(show(&member, "media", false).await.0, 403);
    for (plugin, status) in [("audit-log", 409), ("auth", 409), ("dashboard", 404), ("nothing", 404)] {
        assert_eq!(show(&admin, plugin, false).await.0, status, "{plugin}");
    }
    for _ in 0..2 {
        assert_eq!(show(&admin, "media", false).await, (200, serde_json::json!(["media"])));
    }
    // For everyone, and only in the menu.
    assert_eq!(get(&member, "/api/menus/hidden").await.1, serde_json::json!(["media"]));
    assert_eq!(get(&member, "/api/media").await.0, 200);
    let anonymous = client.get(server.url("/api/menus/hidden")).send().await.unwrap();
    assert_eq!(anonymous.status(), 401);

    let (_, log) = get(&admin, "/api/audit-log?kind=change&search=미디어 설정").await;
    assert_eq!(log["total"], 1, "saving the same again changes nothing: {log}");
    assert_eq!(
        log["events"][0]["payload"],
        serde_json::json!({
            "plugin": "media", "by": ADMIN,
            "changes": [{ "key": "menu", "before": true, "after": false }],
        })
    );
    assert_eq!(show(&admin, "media", true).await.1, serde_json::json!([]));
}

#[tokio::test]
async fn assembled_system_keeps_who_came_from_where() {
    let server = start().await;
    let client = reqwest::Client::new();
    let chrome = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/143.0.0.0 Safari/537.36";
    let enter = async |username: &str, password: &str| {
        let body = serde_json::json!({ "username": username, "password": password });
        let request = client.post(server.url("/api/auth/login")).header("user-agent", chrome);
        let response = request.json(&body).send().await.unwrap();
        (response.status().as_u16(), response.json::<Value>().await.unwrap())
    };
    // People type their password into the wrong box.
    let slip = "my-own-password";
    for _ in 0..8 {
        enter(slip, "").await;
    }
    // Another name each time does not fill the log either.
    for name in ["root", "administrator", "test"] {
        assert_eq!(enter(name, "").await.0, 401);
    }
    assert_eq!(enter(ADMIN, "a-wrong-guess").await.0, 401);
    let (status, tokens) = enter(ADMIN, PASSWORD).await;
    assert_eq!(status, 200);
    let body = serde_json::json!({ "refresh_token": tokens["refresh_token"] });
    for _ in 0..2 {
        let request = client.post(server.url("/api/auth/logout")).header("user-agent", chrome);
        assert_eq!(request.json(&body).send().await.unwrap().status(), 200);
    }

    let token = admin_token(&client, &server).await;
    let get = async |path: &str| {
        let request = client.get(server.url(path)).bearer_auth(&token);
        let response = request.send().await.unwrap();
        (response.status().as_u16(), response.json::<Value>().await.unwrap())
    };
    let (_, visits) = get("/api/audit-log?kind=access").await;
    let seen = |event: &Value| {
        let text = |value: &Value| value.as_str().unwrap_or("-").to_string();
        (text(&event["action"]), text(&event["actor"]), text(&event["payload"]["browser"]))
    };
    let actual: Vec<_> = visits["events"].as_array().unwrap().iter().map(seen).collect();
    let on = |action: &str, actor: &str| {
        (action.to_string(), actor.to_string(), "Chrome · Windows".to_string())
    };
    let expected = [
        ("signedIn".to_string(), ADMIN.to_string(), "-".to_string()),
        on("signedOut", ADMIN),
        on("signedIn", ADMIN),
        on("signInFailed", ADMIN),
        // One each for all that nobody known tried from this address.
        on("locked", "-"),
        on("signInFailed", "-"),
    ];
    assert_eq!(actual, expected);
    assert!(!visits.to_string().contains(slip), "{visits}");
    assert_eq!(visits["events"][0]["address"], "127.0.0.1");
    assert_eq!(visits["people"][ADMIN], Value::Null);

    for (conditions, total) in [
        ("&action=signInFailed", 2),
        ("&action=signInFailed&actor=admin", 1),
        ("&from=2020-01-01&to=2020-12-31", 0),
        ("&from=2020-01-01", 6),
    ] {
        let (_, found) = get(&format!("/api/audit-log?kind=access{conditions}")).await;
        assert_eq!(found["total"], total, "{conditions}");
    }
    assert_eq!(get("/api/audit-log?from=2026-02-02&to=2026-02-01").await.0, 400);

    let export = async |reason: &str| {
        let body = serde_json::json!({ "kind": "access", "reason": reason, "actor": ADMIN });
        let request = client.post(server.url("/api/audit-log/export")).bearer_auth(&token);
        let response = request.json(&body).send().await.unwrap();
        (response.status().as_u16(), response.json::<Value>().await.unwrap())
    };
    assert_eq!(export("other").await.0, 400, "it needs words");
    let (status, exported) = export("audit").await;
    assert_eq!((status, exported["events"].as_array().unwrap().len()), (200, 4));
    let (_, log) = get("/api/audit-log?kind=personal&action=downloaded").await;
    assert_eq!(log["total"], 1);
    assert_eq!(log["events"][0]["payload"]["count"], 4);

    // Two years later, with records kept for three.
    let keep = serde_json::json!({ "accessYears": 3, "changeYears": 3 });
    let settings = client.patch(server.url("/api/audit-log/settings")).bearer_auth(&token);
    assert_eq!(settings.json(&keep).send().await.unwrap().status(), 200);
    let database = Database::connect(server.writable_database_url()).await.unwrap();
    let aged = "UPDATE events SET created_at = datetime('now', '-730 days') || ' +00:00' \
                WHERE audit_kind = 'access'";
    database.execute_unprepared(aged).await.unwrap();
    for (years, records) in [(1, 6), (3, 0)] {
        let path = format!("/api/audit-log/expiring?accessYears={years}&changeYears=3");
        assert_eq!(get(&path).await.1["records"], records);
    }
    assert_eq!(get("/api/audit-log/expiring?accessYears=0&changeYears=3").await.0, 400);
}

/// Before the upgrade, only the activity log remembered deleted accounts.
#[tokio::test]
async fn assembled_system_retires_accounts_deleted_before_the_upgrade() {
    let server = start().await;
    let client = reqwest::Client::new();
    let token = admin_token(&client, &server).await;
    let id = add_user(&client, &server, &token, "editor").await;
    let account = server.url(&format!("/api/auth/users/{id}"));
    let deleted = client.delete(account).bearer_auth(&token).send().await.unwrap();
    assert!(deleted.status().is_success());

    let server = restart_after(
        server,
        &[
            "DROP TABLE auth_retired_usernames",
            // Whatever came later is not there either.
            "ALTER TABLE auth_users DROP COLUMN otp_key",
            "DELETE FROM auth_vespertide_version WHERE version >= 8",
        ],
    )
    .await;
    let token = admin_token(&client, &server).await;
    for (username, expected) in [("editor", 409), ("someone", 200)] {
        let body = serde_json::json!({ "username": username, "name": "박서준", "role": "user" });
        let request = client.post(server.url("/api/auth/users")).bearer_auth(&token).json(&body);
        assert_eq!(request.send().await.unwrap().status(), expected, "{username}");
    }
}

#[tokio::test]
async fn assembled_system_lets_people_change_their_own_name() {
    let server = start().await;
    let client = reqwest::Client::new();
    let admin = admin_token(&client, &server).await;
    add_user(&client, &server, &admin, "haneul").await;
    let (member, _) = sign_in(&client, &server, "haneul").await;
    let rename = async |name: &str| {
        let request = client.patch(server.url("/api/auth/me")).bearer_auth(&member);
        let request = request.json(&serde_json::json!({ "name": name }));
        let response = request.send().await.unwrap();
        (response.status().as_u16(), response.json::<Value>().await.unwrap())
    };

    let (status, renamed) = rename(" 김하늘 ").await;
    assert_eq!((status, &renamed["name"]), (200, &"김하늘".into()));
    assert_eq!(renamed["locale"], Value::Null, "the rest stays as it was");
    assert_eq!(rename("김하늘").await.0, 200, "the same name again changes nothing");
    for refused in ["  ".to_string(), "가".repeat(51)] {
        assert_eq!(rename(&refused).await.0, 400);
    }

    let history = client
        .get(server.url("/api/audit-log?eventName=auth.user.renamed"))
        .bearer_auth(&admin)
        .send()
        .await;
    let history: Value = history.unwrap().json().await.unwrap();
    let payloads: Vec<_> = history["events"].as_array().unwrap().iter().map(|event| &event["payload"]).collect();
    assert_eq!(
        payloads,
        [&serde_json::json!({ "username": "haneul", "from": "haneul", "to": "김하늘" })]
    );
}

#[tokio::test]
async fn assembled_system_remembers_the_interface_language() {
    let server = start().await;
    let client = reqwest::Client::new();
    let token = admin_token(&client, &server).await;
    let me = server.url("/api/auth/me");
    let save = |locale: &'static str| {
        client
            .patch(&me)
            .bearer_auth(&token)
            .json(&serde_json::json!({ "locale": locale }))
            .send()
    };

    let fresh: Value = client
        .get(&me)
        .bearer_auth(&token)
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(fresh["locale"], Value::Null);

    assert_eq!(save("en").await.unwrap().status(), 200);
    assert_eq!(save("xx").await.unwrap().status(), 400);
    let saved: Value = client
        .get(&me)
        .bearer_auth(&token)
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(saved["locale"], "en");
}

/// Connect an authenticator app and return its secret and the recovery codes.
///
/// Confirms with the current code, which leaves the next one free for signing in.
async fn enable_otp(
    client: &reqwest::Client,
    server: &Server,
    token: &str,
) -> (Vec<u8>, Vec<String>) {
    let started: Value = client
        .post(server.url("/api/auth/otp/start"))
        .bearer_auth(token)
        .json(&serde_json::json!({}))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    let secret = data_encoding::BASE32_NOPAD
        .decode(started["secret"].as_str().unwrap().as_bytes())
        .unwrap();

    let enabled = client
        .post(server.url("/api/auth/otp"))
        .bearer_auth(token)
        .json(&serde_json::json!({
            "enrollment": started["enrollment"],
            "code": otp_code(&secret, 0),
        }))
        .send()
        .await
        .unwrap();
    assert_eq!(enabled.status(), 200);
    let body: Value = enabled.json().await.unwrap();
    let codes: Vec<String> = serde_json::from_value(body["recoveryCodes"].clone()).unwrap();
    assert_eq!(codes.len(), 10);
    (secret, codes)
}

/// Code of the current step, or of one after it.
///
/// Never ask for an earlier one. The step may end before the server looks, and a
/// code from two steps ago is refused.
fn otp_code(secret: &[u8], ahead: u8) -> String {
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs();
    auth::otp::code_at(secret, auth::otp::step_at(now as i64) + i64::from(ahead))
}

async fn login_with(
    client: &reqwest::Client,
    server: &Server,
    username: &str,
    second_step: Value,
) -> (u16, Value) {
    let mut body = serde_json::json!({ "username": username, "password": PASSWORD });
    body.as_object_mut()
        .unwrap()
        .extend(second_step.as_object().unwrap().clone());
    let response = client
        .post(server.url("/api/auth/login"))
        .json(&body)
        .send()
        .await
        .unwrap();
    (response.status().as_u16(), response.json().await.unwrap())
}

#[tokio::test]
async fn assembled_system_asks_for_the_second_step_once_it_is_on() {
    let server = start().await;
    let client = reqwest::Client::new();
    let token = admin_token(&client, &server).await;
    let (secret, codes) = enable_otp(&client, &server, &token).await;

    let (status, body) = login_with(&client, &server, ADMIN, serde_json::json!({})).await;
    assert_eq!((status, &body["code"]), (401, &"OTP_REQUIRED".into()));

    let code = serde_json::json!({ "otpCode": otp_code(&secret, 1) });
    let (status, body) = login_with(&client, &server, ADMIN, code.clone()).await;
    assert_eq!(status, 200);
    assert!(body["access_token"].is_string());

    let (status, body) = login_with(&client, &server, ADMIN, code).await;
    assert_eq!((status, &body["code"]), (401, &"OTP_INVALID".into()));
    assert_eq!(body["remainingAttempts"], 4, "a used code is a wrong code");

    let recovery = serde_json::json!({ "recoveryCode": codes[3].to_lowercase() });
    let (status, _) = login_with(&client, &server, ADMIN, recovery.clone()).await;
    assert_eq!(status, 200);
    let (status, body) = login_with(&client, &server, ADMIN, recovery).await;
    assert_eq!((status, &body["code"]), (401, &"OTP_INVALID".into()));

    // The database must not hold anything an authenticator app could use.
    let database = std::fs::read(server._workdir.path().join("db.sqlite")).unwrap();
    let encoded = data_encoding::BASE32_NOPAD.encode(&secret);
    let plain = codes[0].replace('-', "");
    for leaked in [encoded.as_bytes(), plain.as_bytes(), codes[0].as_bytes()] {
        assert!(!database.windows(leaked.len()).any(|part| part == leaked));
    }
}

#[tokio::test]
async fn assembled_system_locks_the_second_step_against_parallel_guesses() {
    let server = start().await;
    let client = reqwest::Client::new();
    let token = admin_token(&client, &server).await;
    let (secret, codes) = enable_otp(&client, &server, &token).await;

    let mut guesses = tokio::task::JoinSet::new();
    for _ in 0..12 {
        let client = client.clone();
        let url = server.url("/api/auth/login");
        guesses.spawn(async move {
            client
                .post(url)
                .json(&serde_json::json!({
                    "username": ADMIN,
                    "password": PASSWORD,
                    "otpCode": "not-a-code",
                }))
                .send()
                .await
                .unwrap()
                .status()
                .as_u16()
        });
    }
    let refused = guesses.join_all().await;
    let checked = refused.iter().filter(|status| **status == 401).count();
    assert_eq!(checked, 4, "the fifth guess locks: {refused:?}");

    // Neither factor gets through while it is locked, and the form can say so.
    for second_step in [
        serde_json::json!({ "otpCode": otp_code(&secret, 1) }),
        serde_json::json!({ "recoveryCode": codes[0] }),
        serde_json::json!({}),
    ] {
        let (status, body) = login_with(&client, &server, ADMIN, second_step).await;
        assert_eq!((status, &body["code"]), (429, &"OTP_LOCKED".into()));
    }
}

#[tokio::test]
async fn assembled_system_needs_the_password_to_replace_or_remove_the_app() {
    let server = start().await;
    let client = reqwest::Client::new();
    let token = admin_token(&client, &server).await;
    let post = |path: &'static str, body: Value| {
        client
            .post(server.url(path))
            .bearer_auth(&token)
            .json(&body)
            .send()
    };

    let wrong = post(
        "/api/auth/otp",
        serde_json::json!({ "enrollment": "made-up", "code": "000000" }),
    );
    assert_eq!(wrong.await.unwrap().status(), 400);

    enable_otp(&client, &server, &token).await;
    let bare = post("/api/auth/otp/start", serde_json::json!({}));
    assert_eq!(bare.await.unwrap().status(), 409);
    let guessed = serde_json::json!({ "currentPassword": "a-wrong-guess" });
    for path in ["/api/auth/otp/start", "/api/auth/otp/disable"] {
        assert_eq!(post(path, guessed.clone()).await.unwrap().status(), 401);
    }

    // Starting over leaves the connected app in charge until it is confirmed.
    let right = serde_json::json!({ "currentPassword": PASSWORD });
    let started = post("/api/auth/otp/start", right.clone()).await.unwrap();
    assert_eq!(started.status(), 200);
    let (status, _) = login_with(&client, &server, ADMIN, serde_json::json!({})).await;
    assert_eq!(status, 401);

    let removed = post("/api/auth/otp/disable", right).await.unwrap();
    assert_eq!(removed.status(), 200);
    let me: Value = removed.json().await.unwrap();
    assert_eq!(me["otpEnabledAt"], Value::Null);
    let (status, _) = login_with(&client, &server, ADMIN, serde_json::json!({})).await;
    assert_eq!(status, 200);
}

#[tokio::test]
async fn assembled_system_lets_an_administrator_reset_someone_elses_second_step() {
    let server = start().await;
    let client = reqwest::Client::new();
    let admin = admin_token(&client, &server).await;
    let id = add_user(&client, &server, &admin, "haneul").await;
    let member: Value = login_as(&client, &server, "haneul", PASSWORD)
        .await
        .json()
        .await
        .unwrap();
    let member = member["access_token"].as_str().unwrap();
    enable_otp(&client, &server, member).await;
    enable_otp(&client, &server, &admin).await;

    let reset = |token: &str, id: i64| {
        client
            .delete(server.url(&format!("/api/auth/users/{id}/otp")))
            .bearer_auth(token)
            .send()
    };
    assert_eq!(reset(member, 1).await.unwrap().status(), 403);
    assert_eq!(reset(&admin, 1).await.unwrap().status(), 409);
    assert_eq!(reset(&admin, id).await.unwrap().status(), 200);

    let (status, _) = login_with(&client, &server, "haneul", serde_json::json!({})).await;
    assert_eq!(status, 200);
    let (status, _) = login_with(&client, &server, ADMIN, serde_json::json!({})).await;
    assert_eq!(status, 401);
}

async fn run_command(server: &Server, args: &[&str]) -> std::process::Output {
    Command::new(env!("CARGO_BIN_EXE_example-app"))
        .current_dir(server._workdir.path())
        .env_remove("JWT_SECRET")
        .args(args)
        .output()
        .await
        .expect("run command")
}

#[tokio::test]
async fn assembled_system_recovers_a_locked_out_administrator_from_the_server() {
    let server = start().await;
    let client = reqwest::Client::new();
    let session: Value = login(&client, &server, PASSWORD).await.json().await.unwrap();
    let token = session["access_token"].as_str().unwrap();
    enable_otp(&client, &server, token).await;

    // The site keeps serving meanwhile.
    let recovered = run_command(&server, &["auth", "recover-admin"]).await;
    assert!(recovered.status.success(), "{recovered:?}");
    let printed = String::from_utf8(recovered.stdout).unwrap();
    assert!(printed.contains(ADMIN), "{printed}");
    let temporary = printed
        .lines()
        .find_map(|line| line.strip_prefix("Temporary password:"))
        .expect("temporary password")
        .trim()
        .to_string();

    assert_eq!(login(&client, &server, PASSWORD).await.status(), 401);
    let refresh = client
        .post(server.url("/api/auth/refresh"))
        .json(&serde_json::json!({ "refresh_token": session["refresh_token"] }))
        .send()
        .await
        .unwrap();
    assert_eq!(refresh.status(), 401, "earlier sessions end");

    let sign_in = |new_password: Option<&str>| {
        client
            .post(server.url("/api/auth/login"))
            .json(&serde_json::json!({
                "username": ADMIN,
                "password": temporary,
                "newPassword": new_password,
            }))
            .send()
    };
    let asked: Value = sign_in(None).await.unwrap().json().await.unwrap();
    assert_eq!(asked["code"], "PASSWORD_CHANGE_REQUIRED");
    assert_eq!(sign_in(Some("too-short")).await.unwrap().status(), 400);
    assert_eq!(sign_in(Some(&temporary)).await.unwrap().status(), 400);
    let entered = sign_in(Some("a-brand-new-password")).await.unwrap();
    assert_eq!(entered.status(), 200, "two-step verification is off");
    let entered: Value = entered.json().await.unwrap();

    assert_eq!(sign_in(None).await.unwrap().status(), 401);
    let kept = login(&client, &server, "a-brand-new-password").await;
    assert_eq!(kept.status(), 200, "the new password is not temporary");

    let history: Value = client
        .get(server.url("/api/audit-log?eventName=auth.admin.recovered"))
        .bearer_auth(entered["access_token"].as_str().unwrap())
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    let recorded = history.to_string();
    assert!(recorded.contains("auth.admin.recovered"), "{recorded}");
    assert!(!recorded.contains(&temporary), "{recorded}");
}

/// People without two-step verification get no session until they set it up.
#[tokio::test]
async fn assembled_system_requires_two_step_verification_at_the_next_sign_in() {
    let server = start().await;
    let client = reqwest::Client::new();
    let token = admin_token(&client, &server).await;
    let security = |require_otp: bool| {
        client
            .patch(server.url("/api/auth/security"))
            .bearer_auth(&token)
            .json(&serde_json::json!({ "settings": {
                "limitAddresses": false, "allowedAddresses": [],
                "maxFailures": 5, "lockMinutes": 5, "idleMinutes": 30,
                "requireOtp": require_otp,
            }}))
            .send()
    };
    let sign_in = async |password: &str, more: Value| {
        let mut body = serde_json::json!({ "username": ADMIN, "password": password });
        body.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
        let request = client.post(server.url("/api/auth/login")).json(&body);
        let response = request.send().await.unwrap();
        (response.status().as_u16(), response.json::<Value>().await.unwrap())
    };
    let secret_of = |answer: &Value| {
        let secret = answer["secret"].as_str().unwrap().as_bytes();
        data_encoding::BASE32_NOPAD.decode(secret).unwrap()
    };

    let saved: Value = security(true).await.unwrap().json().await.unwrap();
    assert_eq!(saved["settings"]["requireOtp"], true);
    assert_eq!(saved["accountsWithoutOtp"], 1);
    let me = client.get(server.url("/api/auth/me")).bearer_auth(&token).send().await.unwrap();
    assert_eq!(me.status(), 200, "whoever is signed in stays so");
    assert_eq!(me.json::<Value>().await.unwrap()["otpRequired"], true);

    // Not before a temporary password is replaced, which is kept either way.
    let recovered = run_command(&server, &["auth", "recover-admin"]).await;
    let printed = String::from_utf8(recovered.stdout).unwrap();
    let temporary = printed
        .lines()
        .find_map(|line| line.strip_prefix("Temporary password:"))
        .unwrap()
        .trim();
    let (status, body) = sign_in(temporary, serde_json::json!({})).await;
    assert_eq!((status, &body["code"]), (401, &"PASSWORD_CHANGE_REQUIRED".into()));
    let chosen = "a-brand-new-password";
    let (status, body) = sign_in(temporary, serde_json::json!({ "newPassword": chosen })).await;
    assert_eq!((status, &body["code"]), (401, &"OTP_SETUP_REQUIRED".into()));

    let (status, asked) = sign_in(chosen, serde_json::json!({})).await;
    assert_eq!((status, &asked["code"]), (401, &"OTP_SETUP_REQUIRED".into()));
    assert!(asked["access_token"].is_null());
    let secret = secret_of(&asked);
    let same = serde_json::json!({ "enrollment": asked["enrollment"] });
    let (_, again) = sign_in(chosen, same).await;
    assert_eq!(again["secret"], asked["secret"], "the page was loaded again");
    for more in [serde_json::json!({}), serde_json::json!({ "enrollment": "made-up" })] {
        let (_, other) = sign_in(chosen, more).await;
        assert_eq!(other["code"], "OTP_SETUP_REQUIRED");
        assert_ne!(other["secret"], asked["secret"], "another browser gets its own");
    }
    let wrong = serde_json::json!({ "enrollment": asked["enrollment"], "otpCode": "not-a-code" });
    let (status, body) = sign_in(chosen, wrong).await;
    assert_eq!((status, &body["code"]), (401, &"OTP_INVALID".into()));
    let right = serde_json::json!({
        "enrollment": asked["enrollment"],
        "otpCode": otp_code(&secret, 0),
    });
    let (status, entered) = sign_in(chosen, right).await;
    assert_eq!(status, 200, "{entered}");
    assert_eq!(entered["recovery_codes"].as_array().unwrap().len(), 10);
    let token = entered["access_token"].as_str().unwrap();

    let (status, body) = sign_in(chosen, serde_json::json!({})).await;
    assert_eq!((status, &body["code"]), (401, &"OTP_REQUIRED".into()));
    let code = serde_json::json!({ "otpCode": otp_code(&secret, 1) });
    let (status, body) = sign_in(chosen, code).await;
    assert_eq!(status, 200);
    assert!(body["recovery_codes"].is_null(), "they are shown only once");

    let kept = client
        .post(server.url("/api/auth/otp/disable"))
        .bearer_auth(token)
        .json(&serde_json::json!({ "currentPassword": chosen }))
        .send()
        .await
        .unwrap();
    assert_eq!(kept.status(), 409);
    assert_eq!(kept.json::<Value>().await.unwrap()["code"], "OTP_MANDATORY");
    let now = client.get(server.url("/api/auth/security")).bearer_auth(token).send().await;
    let now: Value = now.unwrap().json().await.unwrap();
    assert_eq!(now["accountsWithoutOtp"], 0);
}

#[tokio::test]
async fn assembled_system_refuses_an_expired_temporary_password() {
    let server = start().await;
    let client = reqwest::Client::new();
    let recovered = run_command(&server, &["auth", "recover-admin", ADMIN]).await;
    let printed = String::from_utf8(recovered.stdout).unwrap();
    let temporary = printed
        .lines()
        .find_map(|line| line.strip_prefix("Temporary password:"))
        .unwrap()
        .trim();

    let database = sea_orm::Database::connect(server.writable_database_url())
        .await
        .unwrap();
    database
        .execute_unprepared(
            "UPDATE auth_users SET password_expires_at = '2026-01-01 00:00:00 +00:00'",
        )
        .await
        .unwrap();

    let refused: Value = login(&client, &server, temporary).await.json().await.unwrap();
    assert_eq!(refused["code"], "TEMPORARY_PASSWORD_EXPIRED");
}

#[tokio::test]
async fn assembled_system_explains_commands_it_cannot_run() {
    let server = start().await;

    let help = run_command(&server, &["--help"]).await;
    assert!(help.status.success());
    assert!(String::from_utf8_lossy(&help.stdout).contains("auth recover-admin"));

    for (args, reason) in [
        (vec!["recover"], "unknown command"),
        (vec!["auth", "recover-admin", "nobody"], "administrators: "),
    ] {
        let refused = run_command(&server, &args).await;
        assert!(!refused.status.success(), "{args:?}");
        let message = String::from_utf8_lossy(&refused.stderr).to_string();
        assert!(message.contains(reason), "{args:?}: {message}");
    }

    // Run from the wrong place, it must not leave an empty database behind.
    let elsewhere = TempDir::new().unwrap();
    let lost = Command::new(env!("CARGO_BIN_EXE_example-app"))
        .current_dir(elsewhere.path())
        .args(["auth", "recover-admin"])
        .output()
        .await
        .unwrap();
    assert!(!lost.status.success());
    assert!(!elsewhere.path().join("db.sqlite").exists());
}

/// Sign in and return the access and refresh tokens.
async fn sign_in(client: &reqwest::Client, server: &Server, username: &str) -> (String, String) {
    let tokens: Value = login_as(client, server, username, PASSWORD)
        .await
        .json()
        .await
        .unwrap();
    let field = |name: &str| tokens[name].as_str().expect(name).to_string();
    (field("access_token"), field("refresh_token"))
}

async fn me(client: &reqwest::Client, server: &Server, token: &str) -> reqwest::Response {
    client
        .get(server.url("/api/auth/me"))
        .bearer_auth(token)
        .send()
        .await
        .unwrap()
}

/// Create a standard administrator who has chosen `PASSWORD`.
async fn add_user(client: &reqwest::Client, server: &Server, admin: &str, username: &str) -> i64 {
    let created: Value = client
        .post(server.url("/api/auth/users"))
        .bearer_auth(admin)
        .json(&serde_json::json!({ "username": username, "name": username, "role": "user" }))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    replace_temporary_password(client, server, &created).await;
    created["user"]["id"].as_i64().expect("user id")
}

/// Sign in with the temporary password of an answer and choose `PASSWORD`.
async fn replace_temporary_password(client: &reqwest::Client, server: &Server, answer: &Value) {
    let replaced = client
        .post(server.url("/api/auth/login"))
        .json(&serde_json::json!({
            "username": answer["user"]["username"],
            "password": answer["temporaryPassword"],
            "newPassword": PASSWORD,
        }))
        .send()
        .await
        .unwrap();
    assert_eq!(replaced.status(), 200, "{answer}");
}

#[tokio::test]
async fn assembled_system_ends_sessions_at_once() {
    let server = start().await;
    let client = reqwest::Client::new();
    let (first, first_refresh) = sign_in(&client, &server, ADMIN).await;
    let (second, _) = sign_in(&client, &server, ADMIN).await;

    // Signing out ends that device only.
    client
        .post(server.url("/api/auth/logout"))
        .json(&serde_json::json!({ "refresh_token": first_refresh }))
        .send()
        .await
        .unwrap();
    let ended = me(&client, &server, &first).await;
    assert_eq!(ended.status(), 401);
    assert!(ended.headers().contains_key("www-authenticate"));
    assert_eq!(me(&client, &server, &second).await.status(), 200);

    // Changing the password ends every other one.
    let (third, _) = sign_in(&client, &server, ADMIN).await;
    let renewed: Value = client
        .post(server.url("/api/auth/password"))
        .bearer_auth(&second)
        .json(&serde_json::json!({
            "currentPassword": PASSWORD, "newPassword": "a-brand-new-password",
        }))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    for token in [&second, &third] {
        assert_eq!(me(&client, &server, token).await.status(), 401);
    }
    let admin = renewed["access_token"].as_str().unwrap();
    assert_eq!(me(&client, &server, admin).await.status(), 200);

    // So do a reset and a deletion by an administrator.
    let id = add_user(&client, &server, admin, "haneul").await;
    let (member, _) = sign_in(&client, &server, "haneul").await;
    assert_eq!(me(&client, &server, &member).await.status(), 200);
    let reset: Value = client
        .post(server.url(&format!("/api/auth/users/{id}/password")))
        .bearer_auth(admin)
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(me(&client, &server, &member).await.status(), 401);
    assert!(reset["user"]["lastSignInAt"].is_string(), "it is still known");
    let before = login_as(&client, &server, "haneul", PASSWORD).await;
    assert_eq!(before.status(), 401, "the old password is gone");
    replace_temporary_password(&client, &server, &reset).await;
    let own = client
        .post(server.url("/api/auth/users/1/password"))
        .bearer_auth(admin)
        .send()
        .await
        .unwrap();
    assert_eq!(own.status(), 409, "your own takes the current one");

    let (member, _) = sign_in(&client, &server, "haneul").await;
    client
        .delete(server.url(&format!("/api/auth/users/{id}")))
        .bearer_auth(admin)
        .send()
        .await
        .unwrap();
    assert_eq!(me(&client, &server, &member).await.status(), 401);

    // And so does the recovery command, while the server runs.
    assert!(run_command(&server, &["auth", "recover-admin"]).await.status.success());
    assert_eq!(me(&client, &server, admin).await.status(), 401);
}

#[tokio::test]
async fn assembled_system_applies_a_role_change_to_open_sessions() {
    let server = start().await;
    let client = reqwest::Client::new();
    let (admin, _) = sign_in(&client, &server, ADMIN).await;
    let id = add_user(&client, &server, &admin, "haneul").await;
    let (member, _) = sign_in(&client, &server, "haneul").await;
    let roster = || {
        client
            .get(server.url("/api/auth/users"))
            .bearer_auth(&member)
            .send()
    };
    let set_role = |role: &'static str| {
        client
            .patch(server.url(&format!("/api/auth/users/{id}")))
            .bearer_auth(&admin)
            .json(&serde_json::json!({ "role": role }))
            .send()
    };

    assert_eq!(roster().await.unwrap().status(), 403);
    assert_eq!(set_role("admin").await.unwrap().status(), 200);
    assert_eq!(roster().await.unwrap().status(), 200);
    assert_eq!(set_role("user").await.unwrap().status(), 200);
    assert_eq!(roster().await.unwrap().status(), 403);
}

#[tokio::test]
async fn assembled_system_refuses_a_session_left_unused() {
    let server = start().await;
    let client = reqwest::Client::new();
    let (access, refresh) = sign_in(&client, &server, ADMIN).await;
    let database = Database::connect(server.writable_database_url())
        .await
        .unwrap();
    let last_used = async |minutes: i64| {
        let at = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_secs() as i64
            - minutes * 60;
        database.execute_unprepared(&format!(
            "UPDATE auth_sessions SET last_used_at = strftime('%Y-%m-%d %H:%M:%S +00:00', {at}, 'unixepoch')"
        ))
        .await
        .unwrap();
    };

    // The page signs out after 30 minutes; the server allows it some slack.
    last_used(35).await;
    assert_eq!(me(&client, &server, &access).await.status(), 200);
    last_used(45).await;
    assert_eq!(me(&client, &server, &access).await.status(), 401);
    let revived = client
        .post(server.url("/api/auth/refresh"))
        .json(&serde_json::json!({ "refresh_token": refresh }))
        .send()
        .await
        .unwrap();
    assert_eq!(revived.status(), 401);
}

#[tokio::test]
async fn assembled_system_renews_a_session_without_interrupting_it() {
    let server = start().await;
    let client = reqwest::Client::new();
    let (access, refresh) = sign_in(&client, &server, ADMIN).await;

    // Two tabs renew at the same moment while a third keeps loading data.
    let mut renewals = tokio::task::JoinSet::new();
    for _ in 0..6 {
        let request = client
            .post(server.url("/api/auth/refresh"))
            .json(&serde_json::json!({ "refresh_token": refresh }));
        renewals.spawn(async move { request.send().await.unwrap().status().as_u16() });
    }
    let mut reads = tokio::task::JoinSet::new();
    for _ in 0..20 {
        let request = client.get(server.url("/api/auth/me")).bearer_auth(&access);
        reads.spawn(async move { request.send().await.unwrap().status().as_u16() });
    }

    let renewals = renewals.join_all().await;
    let renewed = renewals.iter().filter(|status| **status == 200).count();
    assert_eq!(renewed, 1, "one token, one renewal: {renewals:?}");
    let reads = reads.join_all().await;
    assert!(reads.iter().all(|status| *status == 200), "{reads:?}");
    assert_eq!(me(&client, &server, &access).await.status(), 200);

    // Signing out with the token that was just replaced still ends the session.
    client
        .post(server.url("/api/auth/logout"))
        .json(&serde_json::json!({ "refresh_token": refresh }))
        .send()
        .await
        .unwrap();
    assert_eq!(me(&client, &server, &access).await.status(), 401);
}

#[tokio::test]
async fn assembled_system_records_account_changes() {
    let server = start().await;
    let client = reqwest::Client::new();
    let (admin, _) = sign_in(&client, &server, ADMIN).await;
    let id = add_user(&client, &server, &admin, "haneul").await;
    let (member, _) = sign_in(&client, &server, "haneul").await;
    enable_otp(&client, &server, &member).await;
    client
        .post(server.url("/api/auth/otp/disable"))
        .bearer_auth(&member)
        .json(&serde_json::json!({ "currentPassword": PASSWORD }))
        .send()
        .await
        .unwrap();

    let user = server.url(&format!("/api/auth/users/{id}"));
    let patch = client.patch(&user).json(&serde_json::json!({ "role": "admin" }));
    let reset = client.post(format!("{user}/password"));
    for request in [patch, reset, client.delete(&user)] {
        let response = request.bearer_auth(&admin).send().await.unwrap();
        assert_eq!(response.status(), 200);
    }

    for (name, expected) in [
        ("auth.user.created", serde_json::json!({ "username": "haneul", "role": "user", "by": ADMIN })),
        ("auth.otp.disabled", serde_json::json!({ "username": "haneul" })),
        (
            "auth.user.role_changed",
            serde_json::json!({ "username": "haneul", "from": "user", "to": "admin", "by": ADMIN }),
        ),
        ("auth.password.reset", serde_json::json!({ "username": "haneul", "by": ADMIN })),
        ("auth.user.deleted", serde_json::json!({ "username": "haneul", "by": ADMIN })),
    ] {
        let history: Value = client
            .get(server.url(&format!("/api/audit-log?eventName={name}")))
            .bearer_auth(&admin)
            .send()
            .await
            .unwrap()
            .json()
            .await
            .unwrap();
        let events = history["events"].as_array().expect("events");
        assert_eq!(events.len(), 1, "{name}: {history}");
        assert_eq!(events[0]["payload"], expected, "{name}");
    }
}

#[tokio::test]
async fn assembled_system_keeps_people_signed_in_while_sessions_cannot_be_read() {
    let server = start().await;
    let client = reqwest::Client::builder()
        .redirect(reqwest::redirect::Policy::none())
        .build()
        .unwrap();
    let (access, _) = sign_in(&client, &server, ADMIN).await;
    let database = Database::connect(server.writable_database_url())
        .await
        .unwrap();
    let rename = async |from: &str, to: &str| {
        database
            .execute_unprepared(&format!("ALTER TABLE {from} RENAME TO {to}"))
            .await
            .unwrap();
    };

    rename("auth_sessions", "auth_sessions_gone").await;
    let refused = me(&client, &server, &access).await;
    assert_eq!(refused.status(), 503);
    let body: Value = refused.json().await.unwrap();
    assert_eq!(body["code"], "UNAVAILABLE");
    let page = client
        .get(server.url("/account"))
        .bearer_auth(&access)
        .send()
        .await
        .unwrap();
    assert!(!page.status().is_redirection(), "a page must not lead to sign-in");

    rename("auth_sessions_gone", "auth_sessions").await;
    assert_eq!(me(&client, &server, &access).await.status(), 200);
}

#[tokio::test]
async fn assembled_system_lets_standard_administrators_do_the_daily_work() {
    let server = start().await;
    let client = reqwest::Client::new();
    let (admin, _) = sign_in(&client, &server, ADMIN).await;
    add_user(&client, &server, &admin, "haneul").await;
    let (member, _) = sign_in(&client, &server, "haneul").await;
    let status = async |method: reqwest::Method, path: &str, body: Option<Value>| {
        let mut request = client.request(method, server.url(path)).bearer_auth(&member);
        if let Some(body) = body {
            request = request.json(&body);
        }
        let response = request.send().await.unwrap();
        (response.status().as_u16(), response.json::<Value>().await.unwrap_or_default())
    };
    use reqwest::Method;

    // Everything behind the content and engagement menus.
    let mut refused = vec![];
    for path in [
        "/api/boards",
        "/api/forms",
        "/api/media",
        "/api/media/rules",
        "/api/content/pages",
        "/api/search?q=welcome",
        "/api/example-memo-plugin",
    ] {
        let (code, _) = status(Method::GET, path, None).await;
        if code != 200 {
            refused.push(format!("{code} GET {path}"));
        }
    }
    assert_eq!(refused, Vec::<String>::new());

    let page = serde_json::json!({
        "title": "Welcome", "slug": "welcome",
        "fields": { "excerpt": "", "body": "Hello", "heroImage": null },
    });
    let (code, created) = status(Method::POST, "/api/content/pages", Some(page)).await;
    assert_eq!(code, 200, "{created}");
    let entry = format!("/api/content/pages/{}", created["id"].as_str().unwrap());
    assert_eq!(status(Method::POST, &format!("{entry}/publish"), None).await.0, 200);
    assert_eq!(status(Method::DELETE, &entry, None).await.0, 200);

    // Not the settings of those plugins, nor the menus for administrators.
    for path in [
        "/api/media/settings",
        "/api/site/settings",
        "/api/auth/users",
        "/api/audit-log",
        "/api/webhooks",
        "/api/redirects",
    ] {
        assert_eq!(status(Method::GET, path, None).await.0, 403, "{path}");
    }
}

#[tokio::test]
async fn assembled_system_makes_boards() {
    use reqwest::Method;

    let server = start().await;
    let client = reqwest::Client::new();
    let (admin, _) = sign_in(&client, &server, ADMIN).await;
    add_user(&client, &server, &admin, "haneul").await;
    let (member, _) = sign_in(&client, &server, "haneul").await;
    let send = async |method: Method, path: &str, token: &str, body: Value| {
        let request = client.request(method, server.url(path)).bearer_auth(token);
        let response = request.json(&body).send().await.unwrap();
        (response.status().as_u16(), response.json::<Value>().await.unwrap_or_default())
    };
    let boards = "/api/boards";
    let order = |list: &Value| -> Vec<String> {
        let boards = list["boards"].as_array().unwrap().iter();
        boards.map(|board| board["slug"].as_str().unwrap().to_string()).collect()
    };
    let english = serde_json::json!({ "languages": [{ "code": "en", "public": true }] });
    let (code, answer) = send(Method::PATCH, "/api/site/settings", &admin, english).await;
    assert_eq!(code, 200, "{answer}");

    let mut ids = vec![];
    for (slug, name) in [("notice", "공지사항"), ("press", "보도자료"), ("careers", "채용 공고")] {
        let board = serde_json::json!({ "slug": slug, "names": { "ko": name } });
        let (code, created) = send(Method::POST, boards, &admin, board).await;
        assert_eq!(code, 200, "{created}");
        assert_eq!(created["attachmentMaxMb"], 20);
        ids.push(created["id"].as_str().unwrap().to_string());
    }
    let [notice, press, careers] = &ids[..] else { unreachable!() };
    let at = |id: &str| format!("{boards}/{id}");

    // Everyone in the admin sees them in the menu. Only administrators change them.
    let (_, list) = send(Method::GET, boards, &member, Value::Null).await;
    assert_eq!(order(&list), ["notice", "press", "careers"]);
    let nothing = serde_json::json!({});
    for (method, path) in [
        (Method::POST, boards.to_string()),
        (Method::PATCH, at(notice)),
        (Method::DELETE, at(notice)),
        (Method::PUT, format!("{}/position", at(notice))),
    ] {
        assert_eq!(send(method, &path, &member, nothing.clone()).await.0, 403, "{path}");
    }

    // Two people change different things of the same board.
    let categories = serde_json::json!({
        "categoriesEnabled": true,
        "addCategories": [
            { "names": { "ko": "공지" } },
            { "names": { "ko": "행사", "en": "Events" } },
        ],
    });
    let (code, answer) = send(Method::PATCH, &at(notice), &admin, categories).await;
    assert_eq!(code, 200, "{answer}");
    let first = answer["categories"][0]["id"].as_str().unwrap();
    let translated = serde_json::json!({
        "names": { "en": "Notices" }, "renameCategories": { first: { "en": "News" } },
    });
    let (_, answer) = send(Method::PATCH, &at(notice), &admin, translated).await;
    assert_eq!(answer["names"], serde_json::json!({ "en": "Notices", "ko": "공지사항" }));
    assert_eq!(answer["categoriesEnabled"], true);
    let names: Vec<_> = answer["categories"].as_array().unwrap().iter().map(|one| &one["names"]).collect();
    assert_eq!(
        names,
        [
            &serde_json::json!({ "en": "News", "ko": "공지" }),
            &serde_json::json!({ "en": "Events", "ko": "행사" }),
        ]
    );
    // A new one between the others, and one that the order does not know.
    let second = answer["categories"][1]["id"].as_str().unwrap();
    let sorted = serde_json::json!({
        "addCategories": [{ "names": { "ko": "기타" } }, { "key": "new", "names": { "ko": "채용" } }],
        "categoryOrder": [second, "new", first],
    });
    let (_, answer) = send(Method::PATCH, &at(notice), &admin, sorted).await;
    let sorted: Vec<_> =
        answer["categories"].as_array().unwrap().iter().map(|one| &one["names"]["ko"]).collect();
    assert_eq!(sorted, ["행사", "채용", "공지", "기타"]);
    let removal = serde_json::json!({ "removeCategories": [first] });
    let (_, answer) = send(Method::PATCH, &at(notice), &admin, removal).await;
    assert_eq!(answer["categories"].as_array().unwrap().len(), 3);

    // The slug before stays taken, for as long as the board remembers it.
    let moved = serde_json::json!({ "slug": "news", "rememberOldSlug": true });
    let (_, answer) = send(Method::PATCH, &at(notice), &admin, moved).await;
    assert_eq!((&answer["slug"], &answer["oldSlugs"][0]["slug"]), (&"news".into(), &"notice".into()));
    for (change, status, code) in [
        (serde_json::json!({ "slug": "press" }), 409, "DUPLICATE_SLUG"),
        (serde_json::json!({ "slug": "notice" }), 409, "OLD_SLUG"),
        (serde_json::json!({ "slug": "공지" }), 400, "BAD_REQUEST"),
        (serde_json::json!({ "names": { "ko": " " } }), 400, "NAME_REQUIRED"),
        (serde_json::json!({ "attachmentMaxMb": 51 }), 400, "BAD_REQUEST"),
        (
            serde_json::json!({
                "addCategories": [{ "names": { "ko": "A" } }, { "names": { "ko": "a" } }],
            }),
            409,
            "DUPLICATE_CATEGORY",
        ),
    ] {
        let (refused, body) = send(Method::PATCH, &at(careers), &admin, change.clone()).await;
        assert_eq!((refused, &body["code"]), (status, &code.into()), "{change}");
        if code == "OLD_SLUG" {
            assert_eq!(body["usedBy"], "공지사항");
        }
    }

    // Behind another one, and to the top.
    let position = |id: &str| format!("{}/position", at(id));
    let after = serde_json::json!({ "after": careers });
    let (_, list) = send(Method::PUT, &position(notice), &admin, after).await;
    assert_eq!(order(&list), ["press", "careers", "news"]);
    let top = serde_json::json!({ "after": null });
    let (_, list) = send(Method::PUT, &position(careers), &admin, top).await;
    assert_eq!(order(&list), ["careers", "press", "news"]);
    let gone = serde_json::json!({ "after": "gone" });
    assert_eq!(send(Method::PUT, &position(press), &admin, gone).await.0, 404);

    // Another board takes the slugs while it is in the trash.
    assert_eq!(send(Method::DELETE, &at(notice), &admin, Value::Null).await.0, 200);
    assert_eq!(send(Method::GET, &at(notice), &admin, Value::Null).await.0, 404);
    for slug in ["news", "notice", "news-2"] {
        let board = serde_json::json!({ "slug": slug, "names": { "ko": slug } });
        assert_eq!(send(Method::POST, boards, &admin, board).await.0, 200, "{slug}");
    }
    let restore = "/api/trash/restore";
    let mut wanted = serde_json::json!({ "ids": [notice] });
    let (_, answer) = send(Method::POST, restore, &admin, wanted.clone()).await;
    assert_eq!(
        answer["taken"],
        serde_json::json!([
            { "id": notice, "name": "공지사항", "slug": "news", "suggestion": "news-3" }
        ])
    );
    wanted["slug"] = "news-3".into();
    let (_, answer) = send(Method::POST, restore, &admin, wanted).await;
    assert_eq!(answer["restored"], serde_json::json!([notice]));
    let (_, list) = send(Method::GET, boards, &member, Value::Null).await;
    let restored = list["boards"].as_array().unwrap().last().unwrap();
    assert_eq!((&restored["id"], &restored["slug"]), (&notice.as_str().into(), &"news-3".into()));
    assert_eq!(restored["oldSlugs"], serde_json::json!([]), "another board has it");
    assert_eq!(restored["public"], false, "nothing is on the site again by itself");
    assert_eq!(restored["categories"][0]["names"]["en"], "Events");

    let db = Database::connect(server.writable_database_url()).await.unwrap();
    let kept = db
        .query_all_raw(Statement::from_string(
            DbBackend::Sqlite,
            "SELECT name, payload FROM events WHERE name LIKE 'boards.%' AND audit ORDER BY id",
        ))
        .await
        .unwrap();
    let kept: Vec<(String, Value)> = kept
        .iter()
        .map(|row| (row.try_get("", "name").unwrap(), row.try_get("", "payload").unwrap()))
        .collect();
    let changes: Vec<_> = kept
        .iter()
        .filter(|(name, _)| name == "boards.changed")
        .map(|(_, payload)| {
            let changes = payload["changes"].as_array().unwrap().iter();
            changes.map(|change| change["key"].as_str().unwrap()).collect::<Vec<_>>()
        })
        .collect();
    assert_eq!(
        changes,
        [
            vec!["categories", "categoriesEnabled"],
            vec!["categories", "names"],
            vec!["categories"],
            vec!["categories"],
            vec!["oldSlugs", "slug"],
            vec!["position"],
            vec!["position"],
        ]
    );
    assert_eq!(kept.iter().filter(|(name, _)| name == "boards.restored").count(), 1);
}

#[tokio::test]
async fn assembled_system_writes_posts() {
    use reqwest::Method;

    let server = start().await;
    let client = reqwest::Client::new();
    let (admin, _) = sign_in(&client, &server, ADMIN).await;
    add_user(&client, &server, &admin, "haneul").await;
    let (member, _) = sign_in(&client, &server, "haneul").await;
    let send = async |method: Method, path: &str, token: &str, body: Value| {
        let request = client.request(method, server.url(path)).bearer_auth(token);
        let response = request.json(&body).send().await.unwrap();
        (response.status().as_u16(), response.json::<Value>().await.unwrap_or_default())
    };
    let done = async |method: Method, path: &str, token: &str, body: Value| {
        let (code, answer) = send(method, path, token, body).await;
        assert_eq!(code, 200, "{path}: {answer}");
        answer
    };
    let english = serde_json::json!({ "languages": [{ "code": "en", "public": true }] });
    done(Method::PATCH, "/api/site/settings", &admin, english).await;
    let board = serde_json::json!({
        "slug": "notice", "names": { "ko": "공지사항" }, "categoriesEnabled": true,
        "addCategories": [{ "names": { "ko": "공지" } }, { "names": { "ko": "행사" } }],
    });
    let board = done(Method::POST, "/api/boards", &admin, board).await;
    let news = board["categories"][0]["id"].as_str().unwrap();
    let board = board["id"].as_str().unwrap();
    let at_board = format!("/api/boards/{board}");

    let posts = "/api/boards/posts";
    let at = |post: &Value| format!("{posts}/{}", post["id"].as_str().unwrap());
    let write = async |title: &str, category: Option<&str>, pinned: bool| {
        let post = serde_json::json!({
            "boardId": board, "title": title, "categoryId": category, "pinned": pinned,
            "fields": { "body": "본문", "heroImage": null },
        });
        done(Method::POST, posts, &member, post).await
    };
    let first = write("휴관 안내", Some(news), true).await;
    let second = write("축제 안내", Some(news), false).await;
    let third = write("채용 공고", None, false).await;
    let numbers = [&first, &second, &third].map(|post| post["number"].as_i64().unwrap());
    assert_eq!(numbers, [1, 2, 3]);
    assert_eq!((&first["status"], &first["author"]), (&"draft".into(), &"haneul".into()));
    let unknown = serde_json::json!({
        "boardId": board, "title": "", "categoryId": "gone", "fields": { "body": "", "heroImage": null },
    });
    let (code, answer) = send(Method::POST, posts, &member, unknown).await;
    assert_eq!((code, &answer["code"]), (400, &"UNKNOWN_CATEGORY".into()));

    // Everyone who works in the admin publishes. Pinned posts are on top of the newest.
    for post in [&second, &first] {
        done(Method::POST, &format!("{}/publish", at(post)), &member, Value::Null).await;
    }
    let titles = async |query: &str| -> Vec<String> {
        let found = done(Method::GET, &format!("{posts}?board={board}{query}"), &member, Value::Null).await;
        let entries = found["entries"].as_array().unwrap();
        assert_eq!(found["total"], entries.len());
        entries.iter().map(|post| post["title"].as_str().unwrap().to_string()).collect()
    };
    done(Method::PUT, &at(&second), &member, serde_json::json!({ "pinned": true })).await;
    done(Method::PUT, &at(&first), &member, serde_json::json!({ "pinned": false })).await;
    for (query, expected) in [
        ("", vec!["축제 안내", "휴관 안내", "채용 공고"]),
        ("&search=안내", vec!["휴관 안내", "축제 안내"]),
        ("&sort=title&order=asc", vec!["채용 공고", "축제 안내", "휴관 안내"]),
        ("&category=none", vec!["채용 공고"]),
        ("&status=draft", vec!["채용 공고"]),
        ("&status=published", vec!["휴관 안내", "축제 안내"]),
        ("&status=unpublished", vec![]),
        ("&incomplete=en&search=채용", vec!["채용 공고"]),
    ] {
        assert_eq!(titles(query).await, expected, "{query}");
    }
    let counted = done(Method::GET, &at_board, &member, Value::Null).await;
    assert_eq!((&counted["posts"], &counted["publishedPosts"]), (&3.into(), &2.into()));
    assert_eq!(counted["categories"][0]["posts"], 2);

    // Two people change the same thing, and each part on its own.
    let stale = serde_json::json!({
        "title": "새 제목", "categoryId": "",
        "base": { "content": first["contentEdit"]["revision"], "options": 0 },
    });
    let (code, answer) = send(Method::PUT, &at(&first), &admin, stale).await;
    assert_eq!((code, &answer["code"]), (409, &"EDIT_CONFLICT".into()));
    let conflicts = answer["conflicts"].as_array().unwrap();
    assert_eq!(conflicts.len(), 1, "{answer}");
    assert_eq!((&conflicts[0]["part"], &conflicts[0]["edit"]["editedBy"]), (&"options".into(), &"haneul".into()));
    let unchanged = done(Method::GET, &at(&first), &member, Value::Null).await;
    assert_eq!(unchanged["title"], "휴관 안내", "nothing of it is saved");

    // The languages of the site and the search know posts.
    let translation = serde_json::json!({
        "title": "Closed", "complete": true, "fields": { "body": "Text", "heroImage": null },
    });
    let english = format!("{}/translations/en", at(&first));
    assert_eq!(done(Method::PUT, &english, &member, translation).await["state"], "complete");
    assert_eq!(titles("&incomplete=en").await, ["축제 안내", "채용 공고"]);
    let found = done(Method::GET, "/api/search?q=closed", &member, Value::Null).await;
    assert_eq!(found["results"][0]["collection"], "posts");
    let progress = "/api/site/languages/progress";
    let progress = done(Method::GET, progress, &admin, Value::Null).await;
    let english = progress["languages"].as_array().unwrap().iter().find(|one| one["code"] == "en");
    let kinds = english.unwrap()["collections"].as_array().unwrap();
    let counted = kinds.iter().find(|kind| kind["labelKo"] == "게시판 글").unwrap();
    assert_eq!((&counted["complete"], &counted["total"]), (&1.into(), &3.into()));

    // A post comes back with its number, which nobody else has got in the meantime.
    done(Method::DELETE, &at(&second), &member, Value::Null).await;
    let (code, gone) = send(Method::GET, &at(&second), &member, Value::Null).await;
    assert_eq!((code, &gone["restorable"]), (410, &true.into()));
    done(Method::DELETE, &at(&third), &member, Value::Null).await;
    assert_eq!(write("다음 글", None, false).await["number"], 4);
    let wanted = serde_json::json!({ "ids": [second["id"]] });
    done(Method::POST, "/api/trash/restore", &admin, wanted).await;
    let restored = done(Method::GET, &at(&second), &member, Value::Null).await;
    assert_eq!(
        (&restored["number"], &restored["status"], &restored["categoryId"], &restored["pinned"]),
        (&2.into(), &"unpublished".into(), &news.into(), &true.into())
    );

    // Its settings change what happens to the posts.
    let changes = serde_json::json!({ "removeCategories": [news], "public": false });
    let changed = done(Method::PATCH, &at_board, &admin, changes).await;
    assert_eq!((&changed["posts"], &changed["publishedPosts"]), (&3.into(), &0.into()));
    let without = done(Method::GET, &at(&second), &member, Value::Null).await;
    assert_eq!(without["categoryId"], Value::Null);
    done(Method::POST, &format!("{}/publish", at(&second)), &member, Value::Null).await;
    done(Method::PATCH, &at_board, &admin, serde_json::json!({ "approvalEnabled": true })).await;
    done(Method::POST, &format!("{}/unpublish", at(&second)), &member, Value::Null).await;
    let (code, refused) = send(Method::POST, &format!("{}/publish", at(&second)), &admin, Value::Null).await;
    assert_eq!((code, &refused["code"]), (409, &"APPROVAL_REQUIRED".into()));

    // Webhooks learn what visitors notice, with the number instead of the slug.
    let db = Database::connect(server.writable_database_url()).await.unwrap();
    let kept = db
        .query_all_raw(Statement::from_string(
            DbBackend::Sqlite,
            "SELECT name, payload FROM events
             WHERE name IN ('content.published', 'content.unpublished', 'content.deleted') ORDER BY id",
        ))
        .await
        .unwrap();
    let kept: Vec<_> = kept
        .iter()
        .map(|row| {
            let name: String = row.try_get("", "name").unwrap();
            let own = row.try_get::<Value>("", "payload").unwrap()["content"]["own"].clone();
            assert_eq!(own["address"]["board"], "notice");
            let number = own["address"]["number"].as_i64().unwrap();
            (name, number, own["seenBefore"] == true, own["seen"] == true)
        })
        .collect();
    assert_eq!(
        kept.iter().map(|(name, number, before, now)| (name.as_str(), *number, *before, *now)).collect::<Vec<_>>(),
        [
            ("content.published", 2, false, true),
            ("content.published", 1, false, true),
            ("content.deleted", 2, true, false),
            ("content.deleted", 3, false, false),
            ("content.published", 2, false, false),
            ("content.unpublished", 2, false, false),
        ]
    );
}

#[tokio::test]
async fn assembled_system_shows_posts_from_one_time_to_another() {
    use chrono::{DateTime, Duration, Utc};
    use reqwest::Method;

    let server = start().await;
    let client = reqwest::Client::new();
    let (admin, _) = sign_in(&client, &server, ADMIN).await;
    let send = async |method: Method, path: &str, body: Value| {
        let request = client.request(method, server.url(path)).bearer_auth(&admin);
        let response = request.json(&body).send().await.unwrap();
        (response.status().as_u16(), response.json::<Value>().await.unwrap_or_default())
    };
    let done = async |method: Method, path: &str, body: Value| {
        let (code, answer) = send(method, path, body).await;
        assert_eq!(code, 200, "{path}: {answer}");
        answer
    };
    let board = async |slug: &str, periods: bool| {
        let names = serde_json::json!({ "ko": slug });
        let board = serde_json::json!({ "slug": slug, "names": names, "periodsEnabled": periods });
        let board = done(Method::POST, "/api/boards", board).await;
        board["id"].as_str().unwrap().to_string()
    };
    let notice = board("notice", true).await;
    let posts = "/api/boards/posts";
    let post = |board: &str, more: Value| {
        let mut post = serde_json::json!({
            "boardId": board, "title": "휴관 안내",
            "fields": { "body": "본문", "heroImage": null },
        });
        post.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
        post
    };
    // The site is in Seoul.
    let day = |days: i64| (Utc::now() + Duration::hours(9) + Duration::days(days)).date_naive().to_string();
    let after = |seconds: i64| (Utc::now() + Duration::seconds(seconds)).to_rfc3339();
    let other = board("press", false).await;
    for (board, more, code) in [
        (&notice, serde_json::json!({ "publishAt": after(-60) }), "PAST_TIME"),
        (&notice, serde_json::json!({ "endsOn": day(-1) }), "END_TOO_EARLY"),
        (&notice, serde_json::json!({ "endsOn": day(0), "publishAt": after(3 * 86_400) }), "END_TOO_EARLY"),
        (&notice, serde_json::json!({ "endsOn": "soon" }), "BAD_REQUEST"),
        (&other, serde_json::json!({ "endsOn": day(1) }), "PERIODS_DISABLED"),
    ] {
        let (status, refused) = send(Method::POST, posts, post(board, more.clone())).await;
        assert_eq!((status, &refused["code"]), (400, &code.into()), "{more}");
    }

    // A planned post waits for its time, which someone may still change.
    let planned = post(&notice, serde_json::json!({ "publishAt": after(3600), "endsOn": day(1) }));
    let planned = done(Method::POST, posts, planned).await;
    assert_eq!((&planned["status"], &planned["endsOn"]), (&"draft".into(), &day(1).into()));
    let at = format!("{posts}/{}", planned["id"].as_str().unwrap());
    let waiting = done(Method::POST, &format!("{at}/publish"), Value::Null).await;
    assert_eq!((&waiting["status"], &waiting["publishedAt"]), (&"scheduled".into(), &planned["publishAt"]));
    // Not to a day after its last one, or nobody would ever see it.
    let too_late = serde_json::json!({ "publishAt": after(3 * 86_400) });
    let (status, refused) = send(Method::PUT, &at, too_late).await;
    assert_eq!((status, &refused["code"]), (400, &"END_TOO_EARLY".into()));
    let unchanged = done(Method::GET, &at, Value::Null).await;
    assert_eq!(unchanged["publishedAt"], planned["publishAt"]);
    let soon = after(2);
    let waiting = done(Method::PUT, &at, serde_json::json!({ "publishAt": soon })).await;
    let time = |value: &Value| DateTime::parse_from_rfc3339(value.as_str().unwrap()).unwrap();
    assert_eq!(waiting["status"], "scheduled");
    assert_eq!(time(&waiting["publishedAt"]), time(&soon.into()));
    let listed = async |status: &str| {
        let path = format!("{posts}?board={notice}&status={status}");
        done(Method::GET, &path, Value::Null).await["total"].as_u64().unwrap()
    };
    assert_eq!([listed("scheduled").await, listed("published").await], [1, 0]);
    let seen = async || done(Method::GET, &format!("/api/boards/{notice}"), Value::Null).await["publishedPosts"].clone();
    assert_eq!(seen().await, 0);
    tokio::time::sleep(std::time::Duration::from_secs(3)).await;
    assert_eq!(done(Method::GET, &at, Value::Null).await["status"], "published");
    assert_eq!([listed("scheduled").await, listed("published").await], [0, 1]);
    assert_eq!(seen().await, 1);

    // Webhooks hear of it without anyone doing anything, and once the last day is over.
    let db = Database::connect(server.writable_database_url()).await.unwrap();
    let told = async |count: usize| {
        for _ in 0..60 {
            let sql = "SELECT payload FROM events WHERE name = 'content.seen_changed' ORDER BY id";
            let rows = db
                .query_all_raw(Statement::from_string(DbBackend::Sqlite, sql))
                .await
                .unwrap();
            if rows.len() >= count {
                let last: Value = rows.last().unwrap().try_get("", "payload").unwrap();
                let own = &last["content"]["own"];
                return (own["seenBefore"] == true, own["seen"] == true);
            }
            tokio::time::sleep(std::time::Duration::from_millis(500)).await;
        }
        panic!("nobody was told");
    };
    assert_eq!(told(1).await, (false, true));
    db.execute_raw(Statement::from_string(
        DbBackend::Sqlite,
        "UPDATE boards_posts SET ends_on = '2026-01-01'",
    ))
    .await
    .unwrap();
    assert_eq!(done(Method::GET, &at, Value::Null).await["status"], "ended");
    assert_eq!([listed("ended").await, listed("published").await], [1, 0]);
    assert_eq!(told(2).await, (true, false));
    // A later last day brings it back at once.
    let longer = done(Method::PUT, &at, serde_json::json!({ "endsOn": day(3) })).await;
    assert_eq!((&longer["status"], seen().await), (&"published".into(), 1.into()));

    // What only was planned has never been published.
    let planned = post(&notice, serde_json::json!({ "publishAt": after(3600) }));
    let planned = done(Method::POST, posts, planned).await;
    let at = format!("{posts}/{}", planned["id"].as_str().unwrap());
    done(Method::POST, &format!("{at}/publish"), Value::Null).await;
    let stopped = done(Method::POST, &format!("{at}/unpublish"), Value::Null).await;
    assert_eq!(
        (&stopped["status"], &stopped["publishAt"], &stopped["firstPublishedAt"]),
        (&"draft".into(), &Value::Null, &Value::Null)
    );
}

#[tokio::test]
async fn assembled_system_answers_sites_about_posts() {
    use reqwest::Method;

    let server = start().await;
    let client = reqwest::Client::new();
    let (admin, _) = sign_in(&client, &server, ADMIN).await;
    let done = async |method: Method, path: &str, body: Value| {
        let request = client.request(method, server.url(path)).bearer_auth(&admin).json(&body);
        let response = request.send().await.unwrap();
        let (code, answer) = (response.status().as_u16(), response.json::<Value>().await.unwrap());
        assert_eq!(code, 200, "{path}: {answer}");
        answer
    };
    // Without an account.
    let ask = async |path: &str| {
        let response = client.get(server.url(&format!("/api/boards/public{path}"))).send().await.unwrap();
        (response.status().as_u16(), response.json::<Value>().await.unwrap_or_default())
    };
    let languages = |missing: &str| serde_json::json!({
        "languages": [{ "code": "en", "public": true }], "missingTranslation": missing,
    });
    done(Method::PATCH, "/api/site/settings", languages("defaultLanguage")).await;
    let board = serde_json::json!({
        "slug": "notice", "names": { "ko": "공지사항", "en": "Notices" }, "categoriesEnabled": true,
        "addCategories": [{ "names": { "ko": "공지" } }, { "names": { "ko": "행사", "en": "Events" } }],
    });
    let board = done(Method::POST, "/api/boards", board).await;
    let at_board = format!("/api/boards/{}", board["id"].as_str().unwrap());
    let events = board["categories"][1]["id"].as_str().unwrap();
    let hidden = serde_json::json!({ "slug": "internal", "names": { "ko": "내부" }, "public": false });
    done(Method::POST, "/api/boards", hidden).await;
    let write = async |title: &str, more: Value| {
        let mut post = serde_json::json!({
            "boardId": board["id"], "title": title, "fields": { "body": "본문", "heroImage": null },
        });
        post.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
        let post = done(Method::POST, "/api/boards/posts", post).await;
        format!("/api/boards/posts/{}", post["id"].as_str().unwrap())
    };
    let pinned = write("축제", serde_json::json!({ "categoryId": events, "pinned": true })).await;
    let newest = write("휴관", serde_json::json!({})).await;
    write("초안", serde_json::json!({})).await;
    let planned = write("예약", serde_json::json!({ "publishAt": "2999-01-01T09:00" })).await;
    for post in [&pinned, &newest, &planned] {
        done(Method::POST, &format!("{post}/publish"), Value::Null).await;
    }
    let english = serde_json::json!({
        "title": "Festival", "complete": true, "fields": { "body": "Text", "heroImage": null },
    });
    done(Method::PUT, &format!("{pinned}/translations/en"), english).await;

    let (_, boards) = ask("?locale=en").await;
    assert_eq!(
        boards["boards"],
        serde_json::json!([{
            "slug": "notice", "name": "Notices",
            // Nobody has translated the first one.
            "categories": [
                { "id": board["categories"][0]["id"], "name": "공지" }, { "id": events, "name": "Events" },
            ],
        }])
    );
    let titles = |list: &Value| -> Vec<String> {
        let posts = list["posts"].as_array().unwrap().iter();
        posts.map(|post| post["title"].as_str().unwrap().to_string()).collect()
    };
    let (_, list) = ask("/posts?board=notice").await;
    assert_eq!((titles(&list), &list["total"]), (vec!["축제".to_string(), "휴관".to_string()], &2.into()));
    assert_eq!(list["posts"][0].get("fields"), None, "the body is for one post");
    let (_, list) = ask(&format!("/posts?board=notice&category={events}")).await;
    assert_eq!(titles(&list), ["축제"]);
    let (_, list) = ask("/posts?board=notice&locale=en").await;
    assert_eq!(titles(&list), ["Festival", "휴관"]);
    assert_eq!((&list["posts"][1]["locale"], &list["posts"][1]["translated"]), (&"ko".into(), &false.into()));
    done(Method::PATCH, "/api/site/settings", languages("empty")).await;
    let (_, list) = ask("/posts?board=notice&locale=en").await;
    assert_eq!((titles(&list), &list["total"]), (vec!["Festival".to_string()], &1.into()));

    // One post, by the number that nobody can guess anything from.
    let (_, post) = ask("/post?number=1&locale=en").await;
    assert_eq!((&post["title"], &post["board"], &post["category"]["name"]), (&"Festival".into(), &"notice".into(), &"Events".into()));
    assert!(post["fields"]["body"]["html"].as_str().unwrap().contains("Text"), "{post}");
    let (_, nothing) = ask("/post?number=99").await;
    for number in [3, 4] {
        assert_eq!(ask(&format!("/post?number={number}")).await, (404, nothing.clone()));
    }
    for path in ["/posts?board=internal", "/posts?board=gone"] {
        assert_eq!(ask(path).await.0, 404, "{path}");
    }

    // The posts beside it in the order of time, which the pin does not change. Those that
    // nobody can see are skipped, as are those without a text in the language.
    let beside = |post: &Value| [post["previous"].clone(), post["next"].clone()];
    let none = Value::Null;
    assert_eq!(beside(&post), [none.clone(), none.clone()], "only this one is in English");
    let body = serde_json::json!({ "html": "<p>떡국 <strong>나눔</strong> 잔치</p>" });
    let last = write("설날 행사", serde_json::json!({ "fields": { "body": body, "heroImage": null } })).await;
    done(Method::POST, &format!("{last}/publish"), Value::Null).await;
    let (_, middle) = ask("/post?number=2").await;
    let at = |number: i32, title: &str| serde_json::json!({ "number": number, "title": title });
    assert_eq!(beside(&middle), [at(1, "축제"), at(5, "설날 행사")]);
    let (_, end) = ask("/post?number=5").await;
    assert_eq!(beside(&end), [at(2, "휴관"), none]);

    // A search looks into what visitors get in the language, the newest first.
    let found = async |search: &str, locale: &str| {
        let (code, list) = ask(&format!("/posts?board=notice&search={search}&locale={locale}")).await;
        assert_eq!(code, 200, "{search}: {list}");
        assert_eq!(list["total"], list["posts"].as_array().unwrap().len());
        titles(&list)
    };
    for (search, locale, expected) in [
        ("떡국 나눔 잔치", "ko", vec!["설날 행사"]),
        ("본문", "ko", vec!["휴관", "축제"]),
        ("strong", "ko", vec![]),
        ("초안", "ko", vec![]),
        ("예약", "ko", vec![]),
        ("FEST", "en", vec!["Festival"]),
        ("떡국", "en", vec![]),
    ] {
        assert_eq!(found(search, locale).await, expected, "{search} in {locale}");
    }
    done(Method::PATCH, "/api/site/settings", languages("defaultLanguage")).await;
    assert_eq!(found("떡국", "en").await, ["설날 행사"], "it stands in for the translation");
    assert_eq!(found("축제", "en").await, Vec::<String>::new(), "this one is translated");
    assert_eq!(ask("/posts?board=notice&search=a").await.0, 400);
    done(Method::DELETE, &last, Value::Null).await;
    assert_eq!(found("떡국", "ko").await, Vec::<String>::new());

    // The board moves, and stops using categories and pins.
    let changes = serde_json::json!({
        "slug": "news", "rememberOldSlug": true, "categoriesEnabled": false, "pinningEnabled": false,
    });
    done(Method::PATCH, &at_board, changes).await;
    let (code, moved) = ask("/posts?board=notice").await;
    assert_eq!((code, &moved["code"], &moved["movedTo"]), (410, &"MOVED".into(), &"news".into()));
    let (_, list) = ask("/posts?board=news").await;
    assert_eq!(titles(&list), ["휴관", "축제"]);
    assert_eq!((&list["posts"][1]["category"], &list["posts"][1]["pinned"]), (&Value::Null, &false.into()));
    done(Method::PATCH, &at_board, serde_json::json!({ "public": false })).await;
    assert_eq!(ask("/posts?board=news").await.0, 404);
    assert_eq!(ask("/post?number=1").await, (404, nothing));
}

#[tokio::test]
async fn assembled_system_keeps_the_files_of_posts() {
    use reqwest::{
        multipart::{Form, Part},
        Method,
    };

    const PDF: &[u8] = b"%PDF-1.7 the poster";
    let server = start().await;
    let client = reqwest::Client::new();
    let (admin, _) = sign_in(&client, &server, ADMIN).await;
    let ask = async |method: Method, path: &str, body: Value| {
        let request = client.request(method, server.url(path)).bearer_auth(&admin).json(&body);
        let response = request.send().await.unwrap();
        (response.status().as_u16(), response.json::<Value>().await.unwrap_or_default())
    };
    let done = async |method: Method, path: &str, body: Value| {
        let (code, answer) = ask(method, path, body).await;
        assert_eq!(code, 200, "{path}: {answer}");
        answer
    };
    let get = async |path: &str, token: &str| {
        let mut request = client.get(server.url(path));
        if !token.is_empty() {
            request = request.bearer_auth(token);
        }
        let response = request.send().await.unwrap();
        let name = response.headers().get("content-disposition").cloned();
        let name = name.map(|name| name.to_str().unwrap().to_string()).unwrap_or_default();
        (response.status().as_u16(), name, response.bytes().await.unwrap().to_vec())
    };
    let board = serde_json::json!({
        "slug": "notice", "names": { "ko": "공지사항" }, "attachmentMaxMb": 1,
    });
    let board = done(Method::POST, "/api/boards", board).await["id"].as_str().unwrap().to_string();
    let at_board = format!("/api/boards/{board}");
    let upload = async |name: &str, bytes: Vec<u8>| {
        let form = Form::new().part("file", Part::bytes(bytes).file_name(name.to_string()));
        let request = client.post(server.url(&format!("/api/boards/attachments?board={board}")));
        let response = request.bearer_auth(&admin).multipart(form).send().await.unwrap();
        (response.status().as_u16(), response.json::<Value>().await.unwrap_or_default())
    };
    let id_of = |file: &Value| file["id"].as_str().unwrap().to_string();
    let names = |post: &Value| -> Vec<String> {
        let files = post["attachments"].as_array().unwrap().iter();
        files.map(|file| file["name"].as_str().unwrap().to_string()).collect()
    };
    let stored = || {
        fn count(folder: &std::path::Path) -> usize {
            let Ok(entries) = std::fs::read_dir(folder) else { return 0 };
            let entries = entries.map(|entry| entry.unwrap().path());
            entries.map(|path| if path.is_dir() { count(&path) } else { 1 }).sum()
        }
        count(&server._workdir.path().join("storage").join("boards"))
    };

    // What the board does not take leaves nothing behind.
    let mut too_large = PDF.to_vec();
    too_large.resize(1024 * 1024 + 1, 0);
    for (name, bytes, code) in
        [("large.pdf", too_large, 413), ("notes.txt", b"text".to_vec(), 415), ("no.pdf", vec![], 400)]
    {
        assert_eq!(upload(name, bytes).await.0, code, "{name}");
    }
    assert_eq!(stored(), 0);

    // A file has the extension that fits. Nobody else gets it before it is saved.
    let (_, poster) = upload("포스터.pdf", PDF.to_vec()).await;
    let (_, plan) = upload("plan.exe", b"%PDF-1.7 the plan".to_vec()).await;
    assert_eq!((&plan["name"], &plan["mimeType"]), (&"plan.exe.pdf".into(), &"application/pdf".into()));
    assert_eq!(poster["sizeBytes"], PDF.len());
    let (poster, plan) = (id_of(&poster), id_of(&plan));
    let public = |id: &str| format!("/api/boards/public/file?id={id}");
    assert_eq!(get(&public(&poster), "").await.0, 404);
    let at_poster = format!("/api/boards/attachments/{poster}");
    assert_eq!(get(&at_poster, "").await.0, 401);
    let (code, name, bytes) = get(&at_poster, &admin).await;
    assert_eq!((code, bytes.as_slice()), (200, PDF));
    assert_eq!(name, "attachment; filename*=UTF-8''%ED%8F%AC%EC%8A%A4%ED%84%B0%2Epdf");

    let post = serde_json::json!({
        "boardId": board, "title": "축제", "fields": { "body": "본문", "heroImage": null },
        "attachments": [poster, plan],
    });
    let post = done(Method::POST, "/api/boards/posts", post).await;
    assert_eq!(names(&post), ["포스터.pdf", "plan.exe.pdf"]);
    let at = format!("/api/boards/posts/{}", id_of(&post));
    assert_eq!(get(&public(&poster), "").await.0, 404, "the post is a draft");
    done(Method::POST, &format!("{at}/publish"), Value::Null).await;
    assert_eq!(get(&public(&poster), "").await.2, PDF);
    let (_, _, seen) = get("/api/boards/public/post?number=1", "").await;
    let seen: Value = serde_json::from_slice(&seen).unwrap();
    assert_eq!(names(&seen), ["포스터.pdf", "plan.exe.pdf"]);
    assert_eq!(seen["attachments"][0]["url"], public(&poster));

    // Another order, a file less, and someone who has not seen that.
    let order = serde_json::json!({ "attachments": [plan, poster] });
    let post = done(Method::PUT, &at, order).await;
    assert_eq!(names(&post), ["plan.exe.pdf", "포스터.pdf"]);
    assert_eq!(post["optionsEdit"]["revision"], 1);
    let stale = serde_json::json!({ "attachments": [], "base": { "options": 0 } });
    let (code, refused) = ask(Method::PUT, &at, stale).await;
    assert_eq!((code, &refused["code"]), (409, &"EDIT_CONFLICT".into()));
    let post = done(Method::PUT, &at, serde_json::json!({ "attachments": [poster] })).await;
    assert_eq!((names(&post), stored()), (vec!["포스터.pdf".to_string()], 1));
    assert_eq!(get(&public(&plan), "").await.0, 404);

    let mut many = vec![poster.clone()];
    for number in 0..10 {
        many.push(id_of(&upload(&format!("{number}.pdf"), PDF.to_vec()).await.1));
    }
    for (attachments, code) in [
        (serde_json::json!(many), "TOO_MANY_ATTACHMENTS"),
        (serde_json::json!([plan]), "UNKNOWN_ATTACHMENT"),
        (serde_json::json!([poster, many[1], many[1]]), "UNKNOWN_ATTACHMENT"),
    ] {
        let change = serde_json::json!({ "attachments": attachments });
        let (status, refused) = ask(Method::PUT, &at, change).await;
        assert_eq!((status, &refused["code"]), (400, &code.into()));
    }

    // A board that takes no more files keeps those that it has.
    done(Method::PATCH, &at_board, serde_json::json!({ "attachmentsEnabled": false })).await;
    assert_eq!(upload("late.pdf", PDF.to_vec()).await.1["code"], "ATTACHMENTS_DISABLED");
    let late = serde_json::json!({ "attachments": [poster, many[1]] });
    assert_eq!(ask(Method::PUT, &at, late).await.1["code"], "ATTACHMENTS_DISABLED");
    assert_eq!(get(&public(&poster), "").await.0, 200);
    done(Method::PATCH, &at_board, serde_json::json!({ "public": false })).await;
    assert_eq!(get(&public(&poster), "").await.0, 404);

    // Into the trash with the post, back with it, and gone for good with it.
    let waiting = stored();
    done(Method::DELETE, &at, Value::Null).await;
    assert_eq!((get(&at_poster, &admin).await.0, stored()), (404, waiting));
    let trash = done(Method::GET, "/api/trash", Value::Null).await;
    assert_eq!(trash["total"], 1, "the list has the post: {trash}");
    let ids = serde_json::json!({ "ids": [id_of(&post)] });
    done(Method::POST, "/api/trash/restore", ids.clone()).await;
    assert_eq!(names(&done(Method::GET, &at, Value::Null).await), ["포스터.pdf"]);
    assert_eq!(get(&at_poster, &admin).await.2, PDF);
    done(Method::DELETE, &at, Value::Null).await;
    done(Method::POST, "/api/trash/purge", ids).await;
    assert_eq!(stored(), waiting - 1);
}

#[tokio::test]
async fn assembled_system_deletes_and_restores_boards_with_their_posts() {
    use reqwest::{
        multipart::{Form, Part},
        Method,
    };

    let server = start().await;
    let mut receiver = start_webhook_receiver().await;
    let client = reqwest::Client::new();
    let (admin, _) = sign_in(&client, &server, ADMIN).await;
    let ask = async |method: Method, path: &str, body: Value| {
        let request = client.request(method, server.url(path)).bearer_auth(&admin).json(&body);
        let response = request.send().await.unwrap();
        (response.status().as_u16(), response.json::<Value>().await.unwrap_or_default())
    };
    let done = async |method: Method, path: &str, body: Value| {
        let (code, answer) = ask(method, path, body).await;
        assert_eq!(code, 200, "{path}: {answer}");
        answer
    };
    let seen = async |path: &str| {
        let request = client.get(server.url(&format!("/api/boards/public{path}")));
        request.send().await.unwrap().status().as_u16()
    };
    let id_of = |answer: &Value| answer["id"].as_str().unwrap().to_string();
    let board = serde_json::json!({ "slug": "press", "names": { "ko": "보도자료" } });
    let board = id_of(&done(Method::POST, "/api/boards", board).await);
    let at_board = format!("/api/boards/{board}");
    let file = Part::bytes(b"%PDF-1.7 a".to_vec()).file_name("a.pdf");
    let file = client
        .post(server.url(&format!("/api/boards/attachments?board={board}")))
        .bearer_auth(&admin)
        .multipart(Form::new().part("file", file))
        .send()
        .await
        .unwrap();
    let file = id_of(&file.json().await.unwrap());
    let mut posts = vec![];
    for (title, attachments) in [("게시", vec![&file]), ("초안", vec![]), ("따로", vec![])] {
        let post = serde_json::json!({
            "boardId": board, "title": title, "fields": { "body": "본문", "heroImage": null },
            "attachments": attachments,
        });
        posts.push(id_of(&done(Method::POST, "/api/boards/posts", post).await));
    }
    let at = |post: &str| format!("/api/boards/posts/{post}");
    done(Method::POST, &format!("{}/publish", at(&posts[0])), Value::Null).await;
    // One goes into the trash by itself, before its board does.
    done(Method::DELETE, &at(&posts[2]), Value::Null).await;
    let webhook = serde_json::json!({
        "name": "사이트", "url": receiver.url, "secret": "0123456789abcdef0123456789abcdef",
        "eventNames": ["content.unpublished"], "allowPrivateNetworks": true,
    });
    done(Method::POST, "/api/webhooks", webhook).await;

    done(Method::DELETE, &at_board, Value::Null).await;
    let at_file = format!("/file?id={file}");
    assert_eq!((seen("/post?number=1").await, seen(&at_file).await), (404, 404));
    assert_eq!(ask(Method::GET, &at(&posts[0]), Value::Null).await.0, 410);
    let told = tokio::time::timeout(Duration::from_secs(5), receiver.captured.recv());
    let told = told.await.expect("a webhook in time").unwrap();
    assert_eq!(told.headers["x-yeollin-event"], "content.unpublished");
    let told = String::from_utf8(told.body).unwrap();
    assert!(told.contains(r#""number":1"#), "only the published one: {told}");
    let trash = done(Method::GET, "/api/trash", Value::Null).await;
    let names: Vec<_> = trash["items"].as_array().unwrap().iter().map(|item| &item["name"]).collect();
    assert_eq!(names, ["보도자료", "따로"], "the posts of the board are part of it");

    // A post needs its board, which may come back in the same request.
    let restore = async |ids: &[&String]| {
        done(Method::POST, "/api/trash/restore", serde_json::json!({ "ids": ids })).await
    };
    let blocked = restore(&[&posts[2]]).await;
    assert_eq!(blocked["blocked"][0]["title"]["ko"], "게시판을 먼저 복원하세요");
    let first = &blocked["blocked"][0]["first"];
    assert_eq!((&first["id"], &first["name"]), (&board.as_str().into(), &"보도자료".into()));
    let both = restore(&[&posts[2], &board]).await;
    assert_eq!(both["restored"], serde_json::json!([board, posts[2]]), "{both}");

    // Everything is as it was, except that nobody else sees it yet.
    let restored = done(Method::GET, &at_board, Value::Null).await;
    assert_eq!((&restored["public"], &restored["posts"]), (&false.into(), &3.into()));
    let first = done(Method::GET, &at(&posts[0]), Value::Null).await;
    assert_eq!((&first["number"], &first["status"]), (&1.into(), &"published".into()));
    assert_eq!(first["attachments"][0]["id"], file);
    assert_eq!(done(Method::GET, &at(&posts[1]), Value::Null).await["status"], "draft");
    assert_eq!(seen("/post?number=1").await, 404);
    done(Method::PATCH, &at_board, serde_json::json!({ "public": true })).await;
    assert_eq!((seen("/post?number=1").await, seen(&at_file).await), (200, 200));

    // Once the board is gone for good, so are its posts, and one of them cannot return.
    done(Method::DELETE, &at(&posts[2]), Value::Null).await;
    done(Method::DELETE, &at_board, Value::Null).await;
    // People hear of both before. Those that they delete themselves are no news.
    let losses = async |ids: Value| {
        let answer = done(Method::POST, "/api/trash/losses", serde_json::json!({ "ids": ids })).await;
        answer["notes"].as_array().unwrap().iter().map(|note| note["ko"].clone()).collect::<Vec<_>>()
    };
    let inside = "글 2건과 첨부 파일도 함께 영구 삭제됩니다.";
    assert_eq!(
        losses(serde_json::json!([board])).await,
        [format!("{inside} 휴지통에 따로 있는 이 게시판의 글 1건도 복원할 수 없게 됩니다.")]
    );
    assert_eq!(losses(serde_json::json!([board, posts[2]])).await, [inside]);
    assert_eq!(losses(serde_json::json!([posts[2]])).await, Vec::<Value>::new());
    let purge = serde_json::json!({ "ids": [board] });
    assert_eq!(done(Method::POST, "/api/trash/purge", purge).await["purged"], 1);
    let trash = done(Method::GET, "/api/trash", Value::Null).await;
    assert_eq!((&trash["total"], &trash["items"][0]["name"]), (&1.into(), &"따로".into()));
    let blocked = restore(&[&posts[2]]).await;
    assert_eq!(blocked["restored"], serde_json::json!([]));
    assert_eq!(blocked["blocked"][0]["first"], Value::Null, "{blocked}");
}

#[tokio::test]
async fn assembled_system_approves_posts_and_their_changes() {
    use reqwest::{
        multipart::{Form, Part},
        Method,
    };

    let server = start().await;
    let client = reqwest::Client::new();
    let (admin, _) = sign_in(&client, &server, ADMIN).await;
    add_user(&client, &server, &admin, "haneul").await;
    let (member, _) = sign_in(&client, &server, "haneul").await;
    let send = async |method: Method, path: &str, token: &str, body: Value| {
        let request = client.request(method, server.url(path)).bearer_auth(token);
        let response = request.json(&body).send().await.unwrap();
        (response.status().as_u16(), response.json::<Value>().await.unwrap_or_default())
    };
    let done = async |method: Method, path: &str, token: &str, body: Value| {
        let (code, answer) = send(method, path, token, body).await;
        assert_eq!(code, 200, "{path}: {answer}");
        answer
    };
    let refused = async |method: Method, path: &str, body: Value| {
        let (code, answer) = send(method, path, &member, body).await;
        (code, answer["code"].as_str().unwrap_or_default().to_string())
    };
    let english = serde_json::json!({ "languages": [{ "code": "en", "public": true }] });
    done(Method::PATCH, "/api/site/settings", &admin, english).await;
    let board = serde_json::json!({
        "slug": "jobs", "names": { "ko": "채용 공고" }, "approvalEnabled": true,
        "categoriesEnabled": true, "addCategories": [{ "names": { "ko": "마감" } }],
    });
    let board = done(Method::POST, "/api/boards", &admin, board).await;
    let closed = &board["categories"][0]["id"];
    let board = board["id"].as_str().unwrap();
    let at_board = format!("/api/boards/{board}");
    let upload = async |name: &str| {
        let file = Part::bytes(b"%PDF-1.7 a".to_vec()).file_name(name.to_string());
        let request = client.post(server.url(&format!("/api/boards/attachments?board={board}")));
        let form = Form::new().part("file", file);
        let response = request.bearer_auth(&member).multipart(form).send().await.unwrap();
        response.json::<Value>().await.unwrap()["id"].as_str().unwrap().to_string()
    };
    // What visitors get: the title and the files of the post.
    let public = async |number: i64| {
        let path = format!("/api/boards/public/post?number={number}");
        let response = client.get(server.url(&path)).send().await.unwrap();
        if response.status() != 200 {
            return Value::Null;
        }
        let post: Value = response.json().await.unwrap();
        let files = post["attachments"].as_array().unwrap().iter();
        let files: Vec<_> = files.map(|file| file["name"].clone()).collect();
        serde_json::json!([post["title"], files])
    };
    let opens = async |file: &str| {
        let path = format!("/api/boards/public/file?id={file}");
        client.get(server.url(&path)).send().await.unwrap().status() == 200
    };
    let finds = async |word: &str| {
        let path = format!("/api/boards/public/posts?board=jobs&search={word}");
        let list: Value = client.get(server.url(&path)).send().await.unwrap().json().await.unwrap();
        list["total"].as_u64().unwrap()
    };
    let reviews = async |state: &str| {
        done(Method::GET, &format!("/api/boards/reviews?state={state}"), &admin, Value::Null).await
    };
    let decide = async |how: &str, token: &str, post: &Value, reason: &str| {
        let seen = serde_json::json!({ "id": post["id"], "requestedAt": post["review"]["requestedAt"] });
        let body = serde_json::json!({ "reviews": [seen], "reason": reason });
        send(Method::POST, &format!("/api/boards/reviews/{how}"), token, body).await
    };

    let old_file = upload("공고문.pdf").await;
    let post = serde_json::json!({
        "boardId": board, "title": "채용 공고", "attachments": [old_file],
        "fields": { "body": "10월 31일까지", "heroImage": null },
    });
    let post = done(Method::POST, "/api/boards/posts", &member, post).await;
    let (id, number) = (&post["id"], post["number"].as_i64().unwrap());
    let at = format!("/api/boards/posts/{}", id.as_str().unwrap());
    let (at_review, at_changes) = (format!("{at}/review"), format!("{at}/changes"));

    // A new post waits for somebody else, and stays as that person sees it.
    let publish = format!("{at}/publish");
    assert_eq!(refused(Method::POST, &publish, Value::Null).await, (409, "APPROVAL_REQUIRED".into()));
    let asked = done(Method::POST, &at_review, &member, Value::Null).await;
    assert_eq!((&asked["status"], &asked["review"]["requestedBy"]), (&"inReview".into(), &"haneul".into()));
    let change = serde_json::json!({ "title": "다른 제목" });
    assert_eq!(refused(Method::PUT, &at, change).await, (409, "IN_REVIEW".into()));
    let (_, own) = decide("approve", &member, &asked, "").await;
    assert_eq!((&own["own"][0], &own["decided"]), (id, &serde_json::json!([])));
    let (code, answer) = decide("reject", &admin, &asked, " ").await;
    assert_eq!((code, &answer["code"]), (400, &"REASON_REQUIRED".into()));
    assert_eq!(decide("reject", &admin, &asked, "날짜를 확인하세요").await.1["decided"][0], *id);
    let rejected = done(Method::GET, &at, &member, Value::Null).await;
    assert_eq!((&rejected["status"], &rejected["review"]["reason"]), (&"rejected".into(), &"날짜를 확인하세요".into()));
    assert_eq!(reviews("rejected").await["reviews"][0]["kind"], "new");
    assert_eq!(decide("approve", &admin, &asked, "").await.1["gone"][0], *id);

    let asked = done(Method::POST, &at_review, &member, Value::Null).await;
    done(Method::DELETE, &at_review, &member, Value::Null).await;
    assert_eq!(refused(Method::DELETE, &at_review, Value::Null).await, (409, "REVIEW_GONE".into()));
    let again = done(Method::POST, &at_review, &member, Value::Null).await;
    // Somebody who still looks at the request before that one decides about nothing.
    assert_eq!(decide("approve", &admin, &asked, "").await.1["gone"][0], *id);
    assert_eq!(public(number).await, Value::Null);
    assert_eq!(decide("approve", &admin, &again, "").await.1["decided"][0], *id);
    let first = serde_json::json!(["채용 공고", ["공고문.pdf"]]);
    assert_eq!(public(number).await, first);
    let published = done(Method::GET, &at, &member, Value::Null).await;
    assert_eq!((&published["status"], &published["approval"]["by"]), (&"published".into(), &ADMIN.into()));

    // Saving what is the same leaves nothing to approve.
    let same = serde_json::json!({ "title": "채용 공고" });
    assert_eq!(done(Method::PUT, &at, &member, same).await["edit"], Value::Null);
    assert_eq!(refused(Method::POST, &at_review, Value::Null).await, (409, "NO_CHANGES".into()));

    // Visitors see nothing of the changes, and still open the file that is gone in them.
    let new_file = upload("공고문(변경).pdf").await;
    let change = serde_json::json!({
        "title": "마감 연장", "categoryId": closed, "attachments": [new_file],
        "fields": { "body": "11월 14일까지", "heroImage": null },
        "base": { "content": 0, "options": 0 },
    });
    let edited = done(Method::PUT, &at, &member, change).await;
    assert_eq!((&edited["title"], &edited["status"]), (&"마감 연장".into(), &"published".into()));
    assert_eq!((&edited["edit"]["editedBy"], &edited["categoryId"]), (&"haneul".into(), closed));
    let translation = serde_json::json!({
        "title": "Extended", "complete": true, "fields": { "body": "Text", "heroImage": null },
    });
    let at_english = format!("{at}/translations/en");
    done(Method::PUT, &at_english, &member, translation).await;
    assert_eq!(done(Method::GET, &at_english, &member, Value::Null).await["title"], "Extended");
    assert_eq!(public(number).await, first);
    assert_eq!((opens(&old_file).await, opens(&new_file).await), (true, false));
    let found = done(Method::GET, "/api/search?q=extended", &member, Value::Null).await;
    assert_eq!(found["results"], serde_json::json!([]));
    assert_eq!((finds("10월").await, finds("11월").await), (1, 0));
    let listed = async |query: &str| {
        let path = format!("/api/boards/posts?board={board}{query}");
        done(Method::GET, &path, &member, Value::Null).await["entries"].clone()
    };
    let in_list = listed("").await;
    assert_eq!((&in_list[0]["title"], &in_list[0]["edit"]["editedBy"]), (&"채용 공고".into(), &"haneul".into()));
    let both = done(Method::GET, &at_changes, &member, Value::Null).await;
    let texts = |version: &str| -> Vec<Value> {
        both[version]["texts"].as_array().unwrap().iter().map(|text| text["title"].clone()).collect()
    };
    assert_eq!((texts("before"), texts("after")), (vec!["채용 공고".into(), "".into()], vec!["마감 연장".into(), "Extended".into()]));
    assert_eq!(both["before"]["attachments"][0]["id"], old_file);
    assert_eq!(both["after"]["attachments"][0]["id"], new_file);

    // Somebody else lets all of it happen at once. The post keeps its date.
    let asked = done(Method::POST, &at_review, &member, Value::Null).await;
    assert_eq!((&asked["status"], &asked["review"]["state"]), (&"published".into(), &"requested".into()));
    assert_eq!(listed("&status=inReview").await[0]["id"], *id);
    assert_eq!(done(Method::GET, &at_board, &admin, Value::Null).await["reviewPosts"], 1);
    let waiting = reviews("requested").await;
    assert_eq!((&waiting["reviews"][0]["kind"], &waiting["reviews"][0]["title"]), (&"edit".into(), &"마감 연장".into()));
    assert_eq!(waiting["counts"][board], 1);
    assert_eq!(refused(Method::DELETE, &at_changes, Value::Null).await, (409, "IN_REVIEW".into()));
    assert_eq!(decide("approve", &admin, &asked, "").await.1["decided"][0], *id);
    let second = serde_json::json!(["마감 연장", ["공고문(변경).pdf"]]);
    assert_eq!(public(number).await, second);
    assert_eq!((opens(&old_file).await, opens(&new_file).await), (false, true));
    assert_eq!((finds("10월").await, finds("11월").await), (0, 1));
    let approved = done(Method::GET, &at, &member, Value::Null).await;
    assert_eq!((&approved["edit"], &approved["review"]), (&Value::Null, &Value::Null));
    assert_eq!(approved["publishedAt"], published["publishedAt"]);
    assert_eq!(approved["languages"][1]["state"], "complete");

    // What was changed goes without a trace, or comes back with its board.
    let extra = upload("덧붙임.pdf").await;
    let change = serde_json::json!({ "title": "버릴 제목", "attachments": [new_file, extra] });
    done(Method::PUT, &at, &member, change.clone()).await;
    let dropped = done(Method::DELETE, &at_changes, &member, Value::Null).await;
    assert_eq!((&dropped["title"], &dropped["edit"]), (&"마감 연장".into(), &Value::Null));
    let at_extra = format!("/api/boards/attachments/{extra}");
    assert_eq!(send(Method::GET, &at_extra, &member, Value::Null).await.0, 404);
    let extra = upload("덧붙임.pdf").await;
    let change = serde_json::json!({ "title": "남길 제목", "attachments": [extra] });
    done(Method::PUT, &at, &member, change).await;
    done(Method::POST, &at_review, &member, Value::Null).await;
    done(Method::DELETE, &at_board, &admin, Value::Null).await;
    let ids = serde_json::json!({ "ids": [board] });
    done(Method::POST, "/api/trash/restore", &admin, ids).await;
    done(Method::PATCH, &at_board, &admin, serde_json::json!({ "public": true })).await;
    assert_eq!(public(number).await, second);
    let kept = done(Method::GET, &at, &member, Value::Null).await;
    assert_eq!((&kept["title"], &kept["review"]["state"]), (&"남길 제목".into(), &"requested".into()));
    assert_eq!(kept["attachments"][0]["id"], extra);

    // Once nobody has to approve anything, saving is enough.
    done(Method::PATCH, &at_board, &admin, serde_json::json!({ "approvalEnabled": false })).await;
    let free = done(Method::GET, &at, &member, Value::Null).await;
    assert_eq!((&free["review"], &free["edit"]["editedBy"]), (&Value::Null, &"haneul".into()));
    assert_eq!(public(number).await, second);
    let saved = done(Method::PUT, &at, &member, serde_json::json!({ "pinned": true })).await;
    assert_eq!((&saved["edit"], &saved["pinned"]), (&Value::Null, &true.into()));
    let third = serde_json::json!(["남길 제목", ["덧붙임.pdf"]]);
    assert_eq!(public(number).await, third);

    // Taking the post down leaves only the changes, and says so with the title that was public.
    done(Method::PATCH, &at_board, &admin, serde_json::json!({ "approvalEnabled": true })).await;
    let change = serde_json::json!({ "title": "아직 모르는 제목", "attachments": [] });
    done(Method::PUT, &at, &member, change).await;
    done(Method::POST, &at_review, &member, Value::Null).await;
    let down = done(Method::POST, &format!("{at}/unpublish"), &member, Value::Null).await;
    assert_eq!((&down["status"], &down["title"]), (&"unpublished".into(), &"아직 모르는 제목".into()));
    assert_eq!((&down["review"], &down["edit"], &down["attachments"]), (&Value::Null, &Value::Null, &serde_json::json!([])));
    assert_eq!(reviews("requested").await["total"], 0);

    let db = Database::connect(server.writable_database_url()).await.unwrap();
    let rows = db
        .query_all_raw(Statement::from_string(
            DbBackend::Sqlite,
            "SELECT name, payload FROM events
             WHERE name IN ('content.seen_changed', 'content.unpublished', 'content.published')
                OR name LIKE 'boards.review%' OR name LIKE 'boards.post%' ORDER BY id",
        ))
        .await
        .unwrap();
    let told: Vec<_> = rows
        .iter()
        .map(|row| {
            let payload: Value = row.try_get("", "payload").unwrap();
            let content = &payload["content"];
            let title = if content.is_null() { &payload["title"] } else { &content["title"] };
            let seen = content["own"]["seenBefore"] == true;
            let sees = content["own"]["seen"] == true;
            let name: String = row.try_get("", "name").unwrap();
            format!("{name} {} {seen} {sees}", title.as_str().unwrap())
        })
        .collect();
    let steps = |name: &str| told.iter().filter(|line| line.starts_with(name)).count();
    assert_eq!(steps("content.published"), 0, "an approval is told once: {told:?}");
    assert_eq!((steps("boards.review_requested"), steps("boards.review_cancelled")), (6, 1), "{told:?}");
    assert_eq!((steps("boards.review_rejected"), steps("boards.review_approved")), (1, 2), "{told:?}");
    assert_eq!((steps("boards.post_edited"), steps("boards.post_edits_dropped")), (5, 1), "{told:?}");
    let seen_changes: Vec<_> = told.iter().filter(|line| line.starts_with("content.")).collect();
    assert_eq!(
        seen_changes,
        [
            "content.seen_changed 채용 공고 false true",
            "content.seen_changed 마감 연장 true true",
            "content.seen_changed 마감 연장 true false",
            "content.seen_changed 마감 연장 false true",
            "content.unpublished 남길 제목 true false",
        ]
    );

    // Changes to a post that nobody has seen yet say when the approved one appears.
    let post = serde_json::json!({
        "boardId": board, "title": "채용 설명회", "publishAt": "2999-01-01T09:00",
        "fields": { "body": "본문", "heroImage": null },
    });
    let post = done(Method::POST, "/api/boards/posts", &member, post).await;
    let at = format!("/api/boards/posts/{}", post["id"].as_str().unwrap());
    let asked = done(Method::POST, &format!("{at}/review"), &member, Value::Null).await;
    let first = |list: Value| list["reviews"][0].clone();
    assert_eq!(first(reviews("requested").await)["scheduledAt"], Value::Null, "a new one");
    decide("approve", &admin, &asked, "").await;
    done(Method::PUT, &at, &member, serde_json::json!({ "publishAt": "" })).await;
    let asked = done(Method::POST, &format!("{at}/review"), &member, Value::Null).await;
    let waiting = first(reviews("requested").await);
    assert_eq!((&waiting["kind"], &waiting["publishAt"]), (&"edit".into(), &Value::Null));
    assert!(waiting["scheduledAt"].as_str().unwrap().starts_with("2999-01-01T00:00"), "{waiting}");
    decide("approve", &admin, &asked, "").await;
    assert_eq!(done(Method::GET, &at, &member, Value::Null).await["status"], "published");
}

#[tokio::test]
async fn assembled_system_shows_banners() {
    use chrono::{Duration, Utc};
    use reqwest::Method;
    use serde_json::json;

    let server = start().await;
    let client = reqwest::Client::new();
    let (admin, _) = sign_in(&client, &server, ADMIN).await;
    add_user(&client, &server, &admin, "member").await;
    let (member, _) = sign_in(&client, &server, "member").await;
    let send = async |method: Method, path: &str, token: &str, body: Value| {
        let request = client.request(method, server.url(path)).bearer_auth(token).json(&body);
        let response = request.send().await.unwrap();
        (response.status().as_u16(), response.json::<Value>().await.unwrap_or_default())
    };
    // Whoever may do it.
    let done = async |method: Method, path: &str, body: Value| {
        let token = if path.starts_with("/api/banners/positions") { &admin } else { &member };
        let (code, answer) = send(method, path, token, body).await;
        assert_eq!(code, 200, "{path}: {answer}");
        answer
    };
    let refused = async |method: Method, path: &str, body: Value| {
        let (code, answer) = send(method, path, &admin, body).await;
        (code, answer["code"].as_str().unwrap_or_default().to_string())
    };
    // Without an account.
    let ask = async |query: &str| {
        let path = format!("/api/banners/public?{query}");
        let response = client.get(server.url(&path)).send().await.unwrap();
        (response.status().as_u16(), response.json::<Value>().await.unwrap_or_default())
    };
    let on_site = async |query: &str| {
        let (code, answer) = ask(query).await;
        assert_eq!(code, 200, "{query}: {answer}");
        let banners = answer["banners"].as_array().unwrap().iter();
        banners.map(|banner| banner["alt"].as_str().unwrap().to_string()).collect::<Vec<_>>()
    };
    let english = json!({ "languages": [{ "code": "en", "public": true }] });
    assert_eq!(send(Method::PATCH, "/api/site/settings", &admin, english).await.0, 200);

    // Everyone can put a banner somewhere from the start. Only administrators say where.
    let positions = "/api/banners/positions";
    let (_, first) = send(Method::GET, positions, &member, Value::Null).await;
    assert_eq!(first["positions"].as_array().unwrap().len(), 1);
    let main = first["positions"][0].clone();
    assert_eq!((&main["slug"], &main["name"]), (&"main-top".into(), &"메인 상단".into()));
    let main = main["id"].as_str().unwrap();
    let at_main = format!("{positions}/{main}");
    let sub = json!({ "name": " 하위  페이지 ", "slug": "sub" });
    assert_eq!(send(Method::POST, positions, &member, sub.clone()).await.0, 403);
    assert_eq!(refused(Method::DELETE, &at_main, Value::Null).await, (409, "LAST_POSITION".into()));
    let made = done(Method::POST, positions, sub.clone()).await;
    assert_eq!(made["name"], "하위 페이지");
    assert_eq!(refused(Method::POST, positions, sub).await.0, 409);
    let sub = made["id"].as_str().unwrap();
    let at_sub = format!("{positions}/{sub}");
    let blank = json!({ "name": " " });
    assert_eq!(refused(Method::PATCH, &at_sub, blank).await, (400, "NAME_REQUIRED".into()));
    let renamed = done(Method::PATCH, &at_sub, json!({ "name": "안쪽" })).await;
    assert_eq!((&renamed["name"], &renamed["slug"]), (&"안쪽".into(), &"sub".into()));
    let moved = done(Method::POST, &format!("{at_sub}/move"), json!({ "up": true })).await;
    assert_eq!(moved["positions"][0]["slug"], "sub");

    // The site is in Seoul.
    let day = |days: i64| (Utc::now() + Duration::hours(9) + Duration::days(days)).date_naive().to_string();
    let banners = "/api/banners";
    let image = "media:0123456789abcdef0123456789abcdef";
    let banner = |name: &str, more: Value| {
        let fields = json!({ "image": image, "alt": name, "link": "/news", "newWindow": false });
        let mut banner = json!({ "name": name, "positionId": main, "fields": fields });
        banner.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
        banner
    };
    let undescribed = json!({ "fields": { "image": image } });
    let elsewhere = json!({ "fields": { "image": image, "alt": "축제", "link": "javascript:alert(1)" } });
    for (more, expected) in [
        (json!({ "name": "" }), (400, "INCOMPLETE")),
        (json!({ "fields": { "alt": "축제" } }), (400, "INCOMPLETE")),
        (undescribed, (400, "INCOMPLETE")),
        (elsewhere, (400, "BAD_REQUEST")),
        (json!({ "endsOn": day(-1) }), (400, "END_TOO_EARLY")),
        (json!({ "positionId": "nowhere" }), (404, "UNKNOWN_POSITION")),
    ] {
        let (code, reason) = refused(Method::POST, banners, banner("축제", more.clone())).await;
        assert_eq!((code, reason.as_str()), expected, "{more}");
    }

    // New ones come first. Visitors see those whose days include today.
    let festival = done(Method::POST, banners, banner("축제", json!({ "endsOn": day(3) }))).await;
    assert_eq!((&festival["showing"], &festival["startsOn"]), (&"shown".into(), &day(0).into()));
    let planned = done(Method::POST, banners, banner("휴관", json!({ "startsOn": day(1) }))).await;
    assert_eq!((&planned["showing"], &planned["endsOn"]), (&"planned".into(), &Value::Null));
    let sea = done(Method::POST, banners, banner("바다", json!({}))).await;
    let at = |banner: &Value| format!("{banners}/{}", banner["id"].as_str().unwrap());
    let listed = async |query: &str| {
        let list = done(Method::GET, &format!("{banners}?position={main}{query}"), Value::Null).await;
        let names = list["banners"].as_array().unwrap().iter();
        names.map(|banner| banner["name"].as_str().unwrap().to_string()).collect::<Vec<_>>()
    };
    assert_eq!(listed("").await, ["바다", "휴관", "축제"]);
    assert_eq!(listed("&showing=planned").await, ["휴관"]);
    assert_eq!(listed("&page=2&pageSize=2").await, ["축제"]);
    assert_eq!(on_site("position=main-top").await, ["바다", "축제"]);
    assert_eq!(on_site("position=sub").await, Vec::<String>::new());
    assert_eq!(ask("position=nowhere").await.0, 404);
    let (_, shown) = ask("position=main-top").await;
    assert_eq!(
        shown["banners"][0],
        json!({
            "id": sea["id"], "image": image, "mobileImage": null, "alt": "바다", "link": "/news",
            "newWindow": false, "locale": "ko", "translated": true,
        }),
        "nobody outside learns the name"
    );
    let at_festival = at(&festival);
    assert_eq!(done(Method::POST, &format!("{at_festival}/move"), json!({ "up": true })).await["moved"], true);
    assert_eq!(done(Method::POST, &format!("{at_festival}/move"), json!({ "up": true })).await["moved"], true);
    assert_eq!(done(Method::POST, &format!("{at_festival}/move"), json!({ "up": true })).await["moved"], false);
    assert_eq!(listed("").await, ["축제", "바다", "휴관"]);

    // A translation begins with the images and the link of the default language.
    let translated = format!("{at_festival}/translations/en");
    let mut text = done(Method::GET, &translated, Value::Null).await;
    assert_eq!((&text["state"], &text["revision"]), (&"missing".into(), &0.into()));
    assert_eq!((&text["fields"]["link"], &text["fields"]["alt"]), (&"/news".into(), &"".into()));
    text["fields"]["alt"] = "Festival".into();
    let saved = done(Method::PUT, &translated, json!({ "fields": text["fields"], "complete": false })).await;
    assert_eq!(saved["state"], "draft");
    assert_eq!(on_site("position=main-top&locale=en").await, ["축제", "바다"]);
    done(Method::PUT, &translated, json!({ "fields": text["fields"], "complete": true })).await;
    assert_eq!(on_site("position=main-top&locale=en").await, ["Festival", "바다"]);
    let state = async || done(Method::GET, &at_festival, Value::Null).await["languages"][1]["state"].clone();
    // The name is not for visitors, but the link is.
    done(Method::PUT, &at_festival, json!({ "name": "시민 축제" })).await;
    assert_eq!(state().await, "complete");
    let linked = json!({ "image": image, "alt": "축제", "link": "/festival" });
    done(Method::PUT, &at_festival, json!({ "fields": linked })).await;
    assert_eq!(state().await, "outdated");
    for (language, unfinished) in [("en", &["main-top"] as &[_]), ("ko", &[])] {
        let path = format!("{positions}?incomplete={language}");
        let found = done(Method::GET, &path, Value::Null).await;
        let slugs = found["positions"].as_array().unwrap().iter().map(|one| one["slug"].clone());
        assert_eq!(slugs.collect::<Vec<_>>(), unfinished, "{language}");
    }
    let empty = json!({ "missingTranslation": "empty" });
    assert_eq!(send(Method::PATCH, "/api/site/settings", &admin, empty).await.0, 200);
    assert_eq!(on_site("position=main-top&locale=en").await, ["Festival"]);

    // Whoever stops one does not touch its days, and days do not bring it back.
    assert_eq!(refused(Method::POST, &format!("{}/stop", at(&planned)), Value::Null).await, (409, "NOT_SHOWN".into()));
    let stopped = done(Method::POST, &format!("{at_festival}/stop"), Value::Null).await;
    assert_eq!((&stopped["showing"], &stopped["stopped"]["by"]), (&"ended".into(), &"member".into()));
    assert_eq!((&stopped["endsOn"], &stopped["stopped"]["restored"]), (&day(3).into(), &false.into()));
    assert_eq!(on_site("position=main-top").await, ["바다"]);
    let base = json!({ "content": stopped["contentEdit"]["revision"], "options": 0 });
    let over = json!({ "startsOn": day(-5), "endsOn": day(-1), "base": base });
    assert_eq!(done(Method::PUT, &at_festival, over).await["showing"], "ended");
    let show = format!("{at_festival}/show");
    assert_eq!(refused(Method::POST, &show, Value::Null).await, (409, "PERIOD_OVER".into()));
    let stale = json!({ "endsOn": "", "base": base });
    assert_eq!(refused(Method::PUT, &at_festival, stale).await, (409, "EDIT_CONFLICT".into()));
    let longer = done(Method::PUT, &at_festival, json!({ "endsOn": "" })).await;
    assert_eq!((&longer["showing"], &longer["endsOn"]), (&"ended".into(), &Value::Null));
    assert_eq!(done(Method::POST, &show, Value::Null).await["showing"], "shown");
    assert_eq!(on_site("position=main-top").await, ["축제", "바다"]);
    // Banners have no drafts, so nobody can save half of one, also while it is stopped.
    done(Method::POST, &format!("{at_festival}/stop"), Value::Null).await;
    let half = json!({ "fields": { "alt": "축제" } });
    assert_eq!(refused(Method::PUT, &at_festival, half).await, (400, "INCOMPLETE".into()));

    // Webhooks hear of it without anyone doing anything, once the last day is over.
    let db = Database::connect(server.writable_database_url()).await.unwrap();
    let told = async || {
        let sql = "SELECT payload FROM events WHERE name = 'content.seen_changed'
            AND json_extract(payload, '$.content.title') = '바다' ORDER BY id DESC LIMIT 1";
        let row = db.query_one_raw(Statement::from_string(DbBackend::Sqlite, sql)).await.unwrap();
        row.unwrap().try_get::<Value>("", "payload").unwrap()["content"].clone()
    };
    let last = told().await;
    assert_eq!((&last["title"], &last["own"]["seen"]), (&"바다".into(), &true.into()));
    assert_eq!(last["own"]["address"], json!({ "position": "main-top" }));
    let sql = "UPDATE banners_banners SET ends_on = '2026-01-01' WHERE stopped_at IS NULL AND starts_on <= date('now', '+9 hours')";
    db.execute_raw(Statement::from_string(DbBackend::Sqlite, sql)).await.unwrap();
    assert_eq!(done(Method::GET, &at(&sea), Value::Null).await["showing"], "ended");
    let mut tries = 0;
    while told().await["own"]["seen"] == true {
        tries += 1;
        assert!(tries < 60, "nobody was told");
        tokio::time::sleep(std::time::Duration::from_millis(500)).await;
    }
    assert_eq!(told().await["own"]["seenBefore"], true);

    // One that moves goes to the top of the other position, which has to stay for it.
    let elsewhere = done(Method::PUT, &at(&planned), json!({ "positionId": sub })).await;
    assert_eq!(elsewhere["positionId"], sub);
    done(Method::DELETE, &at(&planned), Value::Null).await;
    let (_, list) = send(Method::GET, positions, &member, Value::Null).await;
    assert_eq!((&list["positions"][0]["banners"], &list["positions"][0]["inTrash"]), (&0.into(), &1.into()));
    assert_eq!(refused(Method::DELETE, &at_sub, Value::Null).await, (409, "POSITION_IN_USE".into()));
    let back = json!({ "ids": [planned["id"]] });
    let (code, answer) = send(Method::POST, "/api/trash/restore", &admin, back).await;
    assert_eq!((code, &answer["restored"]), (200, &json!([planned["id"]])));
    let restored = done(Method::GET, &at(&planned), Value::Null).await;
    assert_eq!((&restored["showing"], &restored["stopped"]["by"]), (&"ended".into(), &ADMIN.into()));
    assert_eq!((&restored["startsOn"], &restored["positionId"]), (&day(1).into(), &sub.into()));
    // People see that nobody stopped it, also if somebody had before it was deleted.
    assert_eq!(restored["stopped"]["restored"], true);
    let shown = done(Method::POST, &format!("{}/show", at(&planned)), Value::Null).await;
    assert_eq!((&shown["showing"], &shown["stopped"]), (&"planned".into(), &Value::Null));
    done(Method::DELETE, &at_festival, Value::Null).await;
    let back = json!({ "ids": [festival["id"]] });
    assert_eq!(send(Method::POST, "/api/trash/restore", &admin, back).await.0, 200);
    let restored = done(Method::GET, &at_festival, Value::Null).await;
    assert_eq!(restored["stopped"]["restored"], true);
}

#[tokio::test]
async fn assembled_system_shows_popups() {
    use chrono::{Duration, Utc};
    use reqwest::Method;
    use serde_json::json;

    let server = start().await;
    let client = reqwest::Client::new();
    let (admin, _) = sign_in(&client, &server, ADMIN).await;
    add_user(&client, &server, &admin, "member").await;
    let (member, _) = sign_in(&client, &server, "member").await;
    let send = async |method: Method, path: &str, token: &str, body: Value| {
        let request = client.request(method, server.url(path)).bearer_auth(token).json(&body);
        let response = request.send().await.unwrap();
        (response.status().as_u16(), response.json::<Value>().await.unwrap_or_default())
    };
    let done = async |method: Method, path: &str, body: Value| {
        let (code, answer) = send(method, path, &member, body).await;
        assert_eq!(code, 200, "{path}: {answer}");
        answer
    };
    let refused = async |method: Method, path: &str, body: Value| {
        let (code, answer) = send(method, path, &member, body).await;
        (code, answer["code"].as_str().unwrap_or_default().to_string())
    };
    // Without an account.
    let ask = async |query: &str| {
        let path = format!("/api/popups/public{query}");
        let response = client.get(server.url(&path)).send().await.unwrap();
        assert_eq!(response.status(), 200, "{query}");
        response.json::<Value>().await.unwrap()
    };
    let titles = |answer: &Value| {
        let popups = answer["popups"].as_array().unwrap().iter();
        popups.map(|popup| popup["title"].as_str().unwrap().to_string()).collect::<Vec<_>>()
    };
    let english = json!({ "languages": [{ "code": "en", "public": true }] });
    assert_eq!(send(Method::PATCH, "/api/site/settings", &admin, english).await.0, 200);

    // Administrators choose once how the site shows all of them.
    let settings = "/api/popups/settings";
    let display = json!({ "atOnce": 3, "autoAdvance": false, "seconds": 7 });
    assert_eq!(ask("").await["display"], json!({ "atOnce": 1, "autoAdvance": true, "seconds": 5 }));
    assert_eq!(send(Method::PATCH, settings, &member, display.clone()).await.0, 403);
    assert_eq!(send(Method::PATCH, settings, &admin, json!({ "atOnce": 2 })).await.0, 400);
    assert_eq!(send(Method::PATCH, settings, &admin, display.clone()).await.0, 200);
    assert_eq!(ask("").await["display"], display);
    let popups = "/api/popups";
    // The others see it at least.
    assert_eq!(done(Method::GET, popups, Value::Null).await["display"], display);

    // The site is in Seoul.
    let day = |days: i64| (Utc::now() + Duration::hours(9) + Duration::days(days)).date_naive().to_string();
    let image = "media:0123456789abcdef0123456789abcdef";
    let text = |words: &str| json!({ "kind": "text", "body": { "html": format!("<p>{words}</p>") } });
    let popup = |title: &str, more: Value| {
        let mut popup = json!({ "title": title, "fields": text(title) });
        popup.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
        popup
    };
    for (more, expected) in [
        (json!({ "title": "" }), "INCOMPLETE"),
        (json!({ "fields": { "kind": "text" } }), "INCOMPLETE"),
        (json!({ "fields": { "kind": "image", "body": { "html": "<p>휴관</p>" } } }), "INCOMPLETE"),
        (json!({ "fields": { "kind": "image", "image": image } }), "INCOMPLETE"),
        (json!({ "fields": { "kind": "image", "image": image, "alt": "휴관", "link": "news" } }), "BAD_REQUEST"),
        (json!({ "endsOn": day(-1) }), "END_TOO_EARLY"),
    ] {
        let (code, reason) = refused(Method::POST, popups, popup("휴관", more.clone())).await;
        assert_eq!((code, reason.as_str()), (400, expected), "{more}");
    }

    // New ones come first. Nobody gets what the other kind had.
    let parking = json!({
        "kind": "image", "body": { "html": "<p>옛 글</p>" }, "image": image,
        "alt": "주차 안내", "link": "/parking", "newWindow": true,
    });
    let closed = done(Method::POST, popups, popup("휴관", json!({ "endsOn": day(3) }))).await;
    let planned = done(Method::POST, popups, popup("점검", json!({ "startsOn": day(1) }))).await;
    assert_eq!((&closed["showing"], &planned["showing"]), (&"shown".into(), &"planned".into()));
    let parking = done(Method::POST, popups, popup("주차", json!({ "fields": parking }))).await;
    let shown = ask("").await;
    assert_eq!(titles(&shown), ["주차", "휴관"]);
    assert_eq!(
        shown["popups"][0],
        json!({
            "id": parking["id"], "title": "주차", "kind": "image", "body": { "html": "" },
            "image": image, "alt": "주차 안내", "link": "/parking", "newWindow": true,
            "locale": "ko", "translated": true,
        })
    );
    let at = |popup: &Value| format!("{popups}/{}", popup["id"].as_str().unwrap());
    let listed = async |query: &str| titles(&done(Method::GET, &format!("{popups}{query}"), Value::Null).await);
    assert_eq!(listed("").await, ["주차", "점검", "휴관"]);
    assert_eq!(listed("?showing=planned").await, ["점검"]);
    let at_closed = at(&closed);
    let up = json!({ "up": true });
    for moved in [true, true, false] {
        let answer = done(Method::POST, &format!("{at_closed}/move"), up.clone()).await;
        assert_eq!(answer["moved"], moved);
    }
    assert_eq!(titles(&ask("").await), ["휴관", "주차"]);

    // A language may show an image where another has a text.
    let translated = format!("{at_closed}/translations/en");
    let blank = done(Method::GET, &translated, Value::Null).await;
    assert_eq!((&blank["title"], &blank["fields"]["body"]["html"]), (&"".into(), &"".into()));
    let of_image = done(Method::GET, &format!("{}/translations/en", at(&parking)), Value::Null).await;
    assert_eq!(
        of_image["fields"],
        json!({
            "kind": "image", "body": { "html": "" }, "image": image, "alt": "",
            "link": "/parking", "newWindow": true,
        }),
        "it begins with everything that has no words"
    );
    let mut translation = json!({
        "title": "Closed", "complete": false,
        "fields": { "kind": "image", "image": image, "alt": "Closed on Monday" },
    });
    done(Method::PUT, &translated, translation.clone()).await;
    assert_eq!(titles(&ask("?locale=en").await), ["휴관", "주차"]);
    translation["complete"] = true.into();
    done(Method::PUT, &translated, translation).await;
    let shown = ask("?locale=en").await;
    assert_eq!(titles(&shown), ["Closed", "주차"]);
    assert_eq!((&shown["popups"][0]["kind"], &shown["popups"][1]["translated"]), (&"image".into(), &false.into()));
    let state = async || done(Method::GET, &at_closed, Value::Null).await["languages"][1]["state"].clone();
    done(Method::PUT, &at_closed, json!({ "endsOn": day(5) })).await;
    assert_eq!(state().await, "complete", "the days say nothing");
    let picture = json!({ "kind": "image", "image": image, "alt": "휴관" });
    done(Method::PUT, &at_closed, json!({ "fields": picture })).await;
    assert_eq!(state().await, "outdated", "it is an image now");
    let empty = json!({ "missingTranslation": "empty" });
    assert_eq!(send(Method::PATCH, "/api/site/settings", &admin, empty).await.0, 200);
    assert_eq!(titles(&ask("?locale=en").await), ["Closed"]);

    // Whoever stops one does not touch its days, and days do not bring it back.
    let stop = |popup: &Value| format!("{}/stop", at(popup));
    assert_eq!(refused(Method::POST, &stop(&planned), Value::Null).await, (409, "NOT_SHOWN".into()));
    let stopped = done(Method::POST, &stop(&closed), Value::Null).await;
    assert_eq!((&stopped["showing"], &stopped["endsOn"]), (&"ended".into(), &day(5).into()));
    assert_eq!(titles(&ask("").await), ["주차"]);
    let over = json!({ "startsOn": day(-5), "endsOn": day(-1), "base": { "options": 1 } });
    done(Method::PUT, &at_closed, over).await;
    let stale = json!({ "endsOn": "", "base": { "options": 1 } });
    assert_eq!(refused(Method::PUT, &at_closed, stale).await, (409, "EDIT_CONFLICT".into()));
    let show = format!("{at_closed}/show");
    assert_eq!(refused(Method::POST, &show, Value::Null).await, (409, "PERIOD_OVER".into()));
    assert_eq!(done(Method::PUT, &at_closed, json!({ "endsOn": "" })).await["showing"], "ended");
    assert_eq!(done(Method::POST, &show, Value::Null).await["showing"], "shown");
    assert_eq!(titles(&ask("").await), ["휴관", "주차"]);

    // One from the trash waits for someone to show it again.
    done(Method::DELETE, &at_closed, Value::Null).await;
    assert_eq!(titles(&ask("").await), ["주차"]);
    let back = json!({ "ids": [closed["id"]] });
    let (code, answer) = send(Method::POST, "/api/trash/restore", &admin, back).await;
    assert_eq!((code, &answer["restored"]), (200, &json!([closed["id"]])));
    let restored = done(Method::GET, &at_closed, Value::Null).await;
    assert_eq!((&restored["showing"], &restored["stopped"]["restored"]), (&"ended".into(), &true.into()));
    assert_eq!((&restored["stopped"]["by"], &restored["fields"]["alt"]), (&ADMIN.into(), &"휴관".into()));
    assert_eq!(listed("").await, ["주차", "점검", "휴관"], "below all others");
    assert_eq!(titles(&ask("").await), ["주차"]);
    done(Method::POST, &show, Value::Null).await;
    assert_eq!(titles(&ask("").await), ["주차", "휴관"]);
    let (_, found) = send(Method::GET, "/api/search?q=주차", &member, Value::Null).await;
    assert_eq!(found["total"], 1, "{found}");
}

#[tokio::test]
async fn assembled_system_tells_webhooks_where_banners_went() {
    use reqwest::Method;
    use serde_json::json;

    let mut receiver = start_webhook_receiver().await;
    let server = start().await;
    let client = reqwest::Client::new();
    let (admin, _) = sign_in(&client, &server, ADMIN).await;
    let done = async |method: Method, path: &str, body: Value| {
        let request = client.request(method, server.url(path)).bearer_auth(&admin).json(&body);
        let response = request.send().await.unwrap();
        let (code, answer) = (response.status().as_u16(), response.json::<Value>().await.unwrap());
        assert_eq!(code, 200, "{path}: {answer}");
        answer
    };
    let positions = done(Method::GET, "/api/banners/positions", Value::Null).await;
    let main = positions["positions"][0]["id"].clone();
    let sub = json!({ "name": "하위 페이지", "slug": "sub" });
    let sub = done(Method::POST, "/api/banners/positions", sub).await["id"].clone();
    let mut banners = vec![];
    for (name, starts_on) in [("축제", ""), ("바다", ""), ("예정", "2999-01-01")] {
        let image = "media:0123456789abcdef0123456789abcdef";
        let banner = json!({
            "name": name, "positionId": main, "startsOn": starts_on,
            "fields": { "image": image, "alt": name },
        });
        let banner = done(Method::POST, "/api/banners", banner).await;
        banners.push(format!("/api/banners/{}", banner["id"].as_str().unwrap()));
    }
    let [festival, _, planned] = &banners[..] else { unreachable!() };
    let webhook = json!({
        "name": "사이트", "url": receiver.url, "secret": "0123456789abcdef0123456789abcdef",
        "eventNames": ["content.updated"], "allowPrivateNetworks": true,
    });
    done(Method::POST, "/api/webhooks", webhook).await;
    let mut told = async || {
        let message = tokio::time::timeout(Duration::from_secs(5), receiver.captured.recv());
        let message = message.await.expect("a webhook in time").unwrap();
        let message: Value = serde_json::from_slice(&message.body).unwrap();
        message["payload"]["content"].clone()
    };

    // Nobody sees the planned one, so its place is no news.
    done(Method::POST, &format!("{planned}/move"), json!({ "up": false })).await;
    done(Method::POST, &format!("{festival}/move"), json!({ "up": true })).await;
    let moved = told().await;
    assert_eq!((&moved["title"], &moved["position"]), (&"축제".into(), &"main-top".into()));
    assert_eq!(moved.get("previousPosition"), None);

    // The site has to read the position again that it left.
    done(Method::PUT, festival, json!({ "positionId": sub })).await;
    let moved = told().await;
    assert_eq!((&moved["position"], &moved["previousPosition"]), (&"sub".into(), &"main-top".into()));
    done(Method::PUT, festival, json!({ "name": "시민 축제" })).await;
    let renamed = told().await;
    assert_eq!((&renamed["title"], renamed.get("previousPosition")), (&"시민 축제".into(), None));
}

#[tokio::test]
async fn assembled_system_answers_frequent_questions() {
    use reqwest::Method;
    use serde_json::json;

    let server = start().await;
    let client = reqwest::Client::new();
    let (admin, _) = sign_in(&client, &server, ADMIN).await;
    add_user(&client, &server, &admin, "member").await;
    let (member, _) = sign_in(&client, &server, "member").await;
    let send = async |method: Method, path: &str, token: &str, body: Value| {
        let request = client.request(method, server.url(path)).bearer_auth(token).json(&body);
        let response = request.send().await.unwrap();
        (response.status().as_u16(), response.json::<Value>().await.unwrap_or_default())
    };
    let done = async |method: Method, path: &str, token: &str, body: Value| {
        let (code, answer) = send(method, path, token, body).await;
        assert_eq!(code, 200, "{path}: {answer}");
        answer
    };
    let refused = async |method: Method, path: &str, token: &str, body: Value| {
        let (code, answer) = send(method, path, token, body).await;
        (code, answer["code"].as_str().unwrap_or_default().to_string())
    };
    // Without an account.
    let ask = async |query: &str| {
        let path = format!("/api/faq/public{query}");
        let response = client.get(server.url(&path)).send().await.unwrap();
        assert_eq!(response.status(), 200, "{query}");
        response.json::<Value>().await.unwrap()
    };
    let all = |answer: &Value, key: &str| {
        let questions = answer["questions"].as_array().unwrap().iter();
        questions.map(|question| question[key].clone()).collect::<Vec<_>>()
    };
    let english = json!({ "languages": [{ "code": "en", "public": true }] });
    done(Method::PATCH, "/api/site/settings", &admin, english).await;
    assert_eq!(ask("").await, json!({ "categories": [], "questions": [] }));

    // Only administrators change the categories.
    let categories = "/api/faq/categories";
    let names = json!({ "names": { "ko": "이용 안내", "en": "Visiting" } });
    assert_eq!(send(Method::POST, categories, &member, names.clone()).await.0, 403);
    let visiting = done(Method::POST, categories, &admin, names.clone()).await["id"].clone();
    let members = json!({ "names": { "ko": "회원" } });
    let members = done(Method::POST, categories, &admin, members).await["id"].clone();
    for (names, expected) in [
        (names, (409, "DUPLICATE_CATEGORY")),
        (json!({ "names": { "en": "Tickets" } }), (400, "NAME_REQUIRED")),
    ] {
        let (code, reason) = refused(Method::POST, categories, &admin, names).await;
        assert_eq!((code, reason.as_str()), expected);
    }
    let at_members = format!("{categories}/{}", members.as_str().unwrap());
    let at_visiting = format!("{categories}/{}", visiting.as_str().unwrap());

    // Only a private question can be without an answer.
    let faq = "/api/faq";
    let answer = |words: &str| json!({ "answer": { "html": format!("<p>{words}</p>") } });
    for (question, expected) in [
        (json!({ "title": " ", "public": false }), (400, "INCOMPLETE")),
        (json!({ "title": "환불", "public": true }), (400, "INCOMPLETE")),
        (json!({ "title": "환불", "public": false, "categoryId": "gone" }), (404, "UNKNOWN_CATEGORY")),
    ] {
        let (code, reason) = refused(Method::POST, faq, &member, question.clone()).await;
        assert_eq!((code, reason.as_str()), expected, "{question}");
    }
    let mut made = vec![];
    for (title, category, public) in [
        ("기타", json!(""), true),
        ("관람료", visiting.clone(), true),
        ("환불", members.clone(), false),
        ("주차", visiting.clone(), true),
    ] {
        let fields = if public { answer(title) } else { json!({}) };
        let question = json!({ "title": title, "fields": fields, "categoryId": category, "public": public });
        let question = done(Method::POST, faq, &member, question).await;
        assert_eq!(question["public"], public);
        made.push((question["id"].clone(), format!("{faq}/{}", question["id"].as_str().unwrap())));
    }
    let [_, (fee, at_fee), (_, at_refund), (parking, at_parking)] = &made[..] else { unreachable!() };

    // Visitors get them by category. Those without one come last.
    let shown = ask("").await;
    assert_eq!(all(&shown, "question"), ["관람료", "주차", "기타"]);
    assert_eq!(
        shown["categories"],
        json!([{ "id": visiting, "name": "이용 안내" }, { "id": members, "name": "회원" }])
    );
    assert_eq!(
        shown["questions"][0],
        json!({
            "id": fee, "categoryId": visiting, "question": "관람료",
            "answer": { "html": "<p>관람료</p>" }, "locale": "ko", "translated": true,
        })
    );
    assert_eq!(shown["questions"][2]["categoryId"], Value::Null);
    let list = async |query: &str| done(Method::GET, &format!("{faq}{query}"), &member, Value::Null).await;
    let listed = list("").await;
    assert_eq!(all(&listed, "title"), ["관람료", "주차", "환불", "기타"]);
    assert_eq!(all(&listed, "place"), [1, 2, 1, 1]);
    let counted = |category: usize| listed["categories"][category]["questions"].clone();
    assert_eq!((counted(0), counted(1), &listed["uncategorized"]), (2.into(), 1.into(), &1.into()));
    let of_visiting = format!("?category={}", visiting.as_str().unwrap());
    let narrowed: [(&str, &[&str]); 4] = [
        (&of_visiting, &["관람료", "주차"]),
        ("?category=none", &["기타"]),
        ("?search=주", &["주차"]),
        ("?incomplete=en&pageSize=3&page=2", &["기타"]),
    ];
    for (query, titles) in narrowed {
        assert_eq!(all(&list(query).await, "title"), titles, "{query}");
    }
    assert_eq!(all(&list("?search=주차").await, "place"), [2], "as without the search");
    let gone = refused(Method::GET, "/api/faq?category=gone", &member, Value::Null).await;
    assert_eq!(gone, (404, "UNKNOWN_CATEGORY".into()));

    // The order of the questions, and the one of the categories.
    let up = json!({ "up": true });
    for (at, moved) in [(at_fee, false), (at_parking, true)] {
        let answer = done(Method::POST, &format!("{at}/move"), &member, up.clone()).await;
        assert_eq!(answer["moved"], moved);
    }
    assert_eq!(all(&ask("").await, "question"), ["주차", "관람료", "기타"]);
    let public = json!({ "public": true });
    let unanswered = refused(Method::PUT, at_refund, &member, public).await;
    assert_eq!(unanswered, (400, "INCOMPLETE".into()));
    let answered = json!({ "public": true, "fields": answer("환불") });
    assert_eq!(done(Method::PUT, at_refund, &member, answered).await["public"], true);
    let move_members = format!("{at_members}/move");
    assert_eq!(send(Method::POST, &move_members, &member, up.clone()).await.0, 403);
    done(Method::POST, &move_members, &admin, up).await;
    assert_eq!(all(&ask("").await, "question"), ["환불", "주차", "관람료", "기타"]);

    // One that goes to another category comes last there.
    let elsewhere = json!({ "categoryId": members });
    let moved = done(Method::PUT, at_parking, &member, elsewhere).await;
    assert_eq!((&moved["categoryId"], &moved["place"]), (&members, &2.into()));
    let stale = json!({ "categoryId": "", "base": { "options": 0 } });
    let stale = refused(Method::PUT, at_parking, &member, stale).await;
    assert_eq!(stale, (409, "EDIT_CONFLICT".into()));

    // Whoever hides a question can take its answer away as well.
    let blank = json!({ "fields": {} });
    let blank = refused(Method::PUT, at_fee, &member, blank).await;
    assert_eq!(blank, (400, "INCOMPLETE".into()));
    let hidden = json!({ "public": false, "fields": {} });
    assert_eq!(done(Method::PUT, at_fee, &member, hidden).await["public"], false);
    assert_eq!(all(&ask("").await, "question"), ["환불", "주차", "기타"]);

    // Languages share the category, which outdates no translation.
    let translated = format!("{at_parking}/translations/en");
    let mut translation = json!({ "title": "Parking", "fields": answer("Parking"), "complete": false });
    done(Method::PUT, &translated, &member, translation.clone()).await;
    assert_eq!(all(&ask("?locale=en").await, "question"), ["환불", "주차", "기타"]);
    translation["complete"] = true.into();
    done(Method::PUT, &translated, &member, translation).await;
    let shown = ask("?locale=en").await;
    assert_eq!(all(&shown, "question"), ["환불", "Parking", "기타"]);
    assert_eq!(all(&shown, "translated"), [false, true, false]);
    let names = [&shown["categories"][0]["name"], &shown["categories"][1]["name"]];
    assert_eq!(names, ["회원", "Visiting"], "the default language stands in");
    let state = |question: &Value| question["languages"][1]["state"].clone();
    let back = json!({ "categoryId": visiting });
    let back = done(Method::PUT, at_parking, &member, back).await;
    assert_eq!((state(&back), &back["place"]), ("complete".into(), &2.into()));
    let renamed = json!({ "title": "주차장" });
    let renamed = done(Method::PUT, at_parking, &member, renamed).await;
    assert_eq!(state(&renamed), "outdated");
    let empty = json!({ "missingTranslation": "empty" });
    done(Method::PATCH, "/api/site/settings", &admin, empty).await;
    assert_eq!(all(&ask("?locale=en").await, "question"), ["Parking"]);

    // Questions stay when their category goes.
    assert_eq!(send(Method::DELETE, &at_members, &member, Value::Null).await.0, 403);
    let deleted = done(Method::DELETE, &at_members, &admin, Value::Null).await;
    assert_eq!(deleted["questions"], 1);
    assert_eq!(all(&ask("").await, "question"), ["주차장", "기타", "환불"]);

    // From the trash, a question comes back private, and without a category that is gone.
    let restored = async || {
        let back = json!({ "ids": [parking] });
        let answer = done(Method::POST, "/api/trash/restore", &admin, back).await;
        assert_eq!(answer["restored"], json!([parking]));
        done(Method::GET, at_parking, &member, Value::Null).await
    };
    done(Method::DELETE, at_parking, &member, Value::Null).await;
    assert_eq!(all(&ask("").await, "question"), ["기타", "환불"]);
    let question = restored().await;
    assert_eq!((&question["public"], &question["categoryId"]), (&false.into(), &visiting));
    assert_eq!(question["place"], 2, "below the others");
    assert_eq!(all(&ask("").await, "question"), ["기타", "환불"]);
    done(Method::DELETE, at_parking, &member, Value::Null).await;
    done(Method::DELETE, &at_visiting, &admin, Value::Null).await;
    assert_eq!(restored().await["categoryId"], Value::Null);
    assert_eq!(all(&list("").await, "title"), ["기타", "환불", "관람료", "주차장"]);
    let found = done(Method::GET, "/api/search?q=환불", &member, Value::Null).await;
    assert_eq!(found["total"], 1, "{found}");
}

#[tokio::test]
async fn assembled_system_keeps_versions_of_policies() {
    use reqwest::Method;
    use serde_json::json;

    let server = start().await;
    let client = reqwest::Client::new();
    let (admin, _) = sign_in(&client, &server, ADMIN).await;
    add_user(&client, &server, &admin, "member").await;
    let (member, _) = sign_in(&client, &server, "member").await;
    let send = async |method: Method, path: &str, token: &str, body: Value| {
        let request = client.request(method, server.url(path)).bearer_auth(token).json(&body);
        let response = request.send().await.unwrap();
        (response.status().as_u16(), response.json::<Value>().await.unwrap_or_default())
    };
    let done = async |method: Method, path: &str, body: Value| {
        let (code, answer) = send(method, path, &admin, body).await;
        assert_eq!(code, 200, "{path}: {answer}");
        answer
    };
    let refused = async |method: Method, path: &str, body: Value| {
        let (code, answer) = send(method, path, &admin, body).await;
        (code, answer["code"].as_str().unwrap_or_default().to_string())
    };
    // Without an account.
    let ask = async |query: &str| {
        let path = format!("/api/policies/public{query}");
        let response = client.get(server.url(&path)).send().await.unwrap();
        (response.status().as_u16(), response.json::<Value>().await.unwrap())
    };
    let is = |code: u16, reason: &str| (code, reason.to_string());
    let says = |words: &str| json!({ "body": { "html": format!("<p>{words}</p>") } });
    let states = |version: &Value| {
        let languages = version["languages"].as_array().unwrap().iter();
        languages.map(|language| language["state"].clone()).collect::<Vec<_>>()
    };
    let settings = "/api/site/settings";
    done(Method::PATCH, settings, json!({ "languages": [{ "code": "en", "public": true }] })).await;

    // Most sites need these two.
    let policies = "/api/policies";
    assert_eq!(send(Method::GET, policies, &member, Value::Null).await.0, 403);
    let list = done(Method::GET, policies, Value::Null).await["policies"].clone();
    let slugs: Vec<_> = list.as_array().unwrap().iter().map(|kind| &kind["slug"]).collect();
    assert_eq!(slugs, ["terms", "privacy"]);
    let terms = list[0]["id"].as_str().unwrap();
    let at_terms = format!("{policies}/{terms}");
    assert_eq!(ask("").await, (200, json!({ "policies": [] })));

    // Nobody outside gets a version without a day, and none without a text has a day.
    let versions = "/api/policies/versions";
    let blank = json!({ "kindId": terms, "effectiveOn": "2020-01-01" });
    assert_eq!(refused(Method::POST, versions, blank).await, is(400, "INCOMPLETE"));
    let first = done(Method::POST, versions, json!({ "kindId": terms, "fields": says("처음") })).await;
    assert_eq!((&first["number"], &first["status"]), (&1.into(), &"draft".into()));
    let at_first = format!("{versions}/{}", first["id"].as_str().unwrap());
    assert_eq!(ask("/policy?slug=terms&version=1").await.0, 404);
    let another = json!({ "kindId": terms });
    assert_eq!(refused(Method::POST, versions, another.clone()).await, is(409, "VERSION_EXISTS"));

    // On a day that has come it is in force at once, and stays as it is.
    let started = done(Method::PUT, &at_first, json!({ "effectiveOn": "2020-01-01" })).await;
    assert_eq!(started["status"], "inForce");
    for (method, path, body, reason) in [
        (Method::PUT, &at_first, json!({ "fields": says("다르게") }), "IN_FORCE"),
        (Method::PUT, &at_first, json!({ "effectiveOn": "" }), "IN_FORCE"),
        (Method::DELETE, &at_first, Value::Null, "IN_FORCE"),
        (Method::PATCH, &at_terms, json!({ "slug": "agreement" }), "SLUG_LOCKED"),
        (Method::DELETE, &at_terms, Value::Null, "HAS_VERSIONS"),
    ] {
        assert_eq!(refused(method, path, body.clone()).await, is(409, reason), "{path} {body}");
    }
    let english = async |version: &str, words: &str, complete: bool| {
        let body = json!({ "fields": says(words), "complete": complete });
        send(Method::PUT, &format!("{version}/translations/en"), &admin, body).await
    };
    let shown = async |query: &str| {
        let (code, policy) = ask(&format!("/policy?slug=terms{query}")).await;
        assert_eq!(code, 200, "{query}: {policy}");
        let words = policy["body"]["html"].as_str().unwrap().to_string();
        (words, policy["locale"].as_str().unwrap().to_string(), policy["translated"] == true)
    };
    let text = |words: &str, locale: &str, translated: bool| {
        (format!("<p>{words}</p>"), locale.to_string(), translated)
    };
    // A translation can still come until visitors have read it.
    assert_eq!(shown("&locale=en").await, text("처음", "ko", false));
    // Nobody has read a finished one either while the site does not show the language.
    let show_english = async |public: bool| {
        let languages = json!({ "languages": [{ "code": "en", "public": public }] });
        done(Method::PATCH, settings, languages).await
    };
    show_english(false).await;
    assert_eq!(english(&at_first, "Frist", true).await.1["locked"], false);
    let hidden = done(Method::GET, &at_first, Value::Null).await;
    assert_eq!((&hidden["publicIn"], states(&hidden)), (&json!(["ko"]), vec!["complete".into(), "complete".into()]));
    show_english(true).await;
    assert_eq!(english(&at_first, "Other", true).await.1["code"], "IN_FORCE");
    show_english(false).await;
    assert_eq!(english(&at_first, "Fir", false).await.1["locked"], false);
    show_english(true).await;
    assert_eq!(english(&at_first, "First", true).await.1["locked"], true);
    assert_eq!(english(&at_first, "Other", true).await.1["code"], "IN_FORCE");
    assert_eq!(shown("&locale=en").await, text("First", "en", true));

    // The next one begins with every language, but its translation is an old one now.
    let next = json!({ "kindId": terms, "fields": says("다음"), "effectiveOn": "2019-12-31" });
    assert_eq!(refused(Method::POST, versions, next).await, is(400, "NOT_AFTER_CURRENT"));
    let next = json!({ "kindId": terms, "fields": says("다음"), "effectiveOn": "2999-01-01" });
    let second = done(Method::POST, versions, next).await;
    assert_eq!((&second["number"], &second["status"]), (&2.into(), &"planned".into()));
    assert_eq!(states(&second), ["complete", "outdated"]);
    let at_second = format!("{versions}/{}", second["id"].as_str().unwrap());
    assert_eq!(shown("&version=2&locale=en").await, text("다음", "ko", false));
    let (_, public) = ask("?locale=en").await;
    let days = json!({ "version": 2, "effectiveOn": "2999-01-01", "endedOn": null });
    assert_eq!((&public["policies"][0]["name"], &public["policies"][0]["next"]), (&"Terms of service".into(), &days));
    assert_eq!(english(&at_second, "Second", true).await.0, 200);
    assert_eq!(shown("&version=2&locale=en").await, text("Second", "en", true));
    assert_eq!(shown("").await, text("처음", "ko", true));

    // Two people set the day at the same time.
    let seen = json!({ "effectiveOn": "2999-02-01", "base": { "options": 0 } });
    assert_eq!(refused(Method::PUT, &at_second, seen).await, is(409, "EDIT_CONFLICT"));
    let draft = done(Method::PUT, &at_second, json!({ "effectiveOn": "" })).await;
    assert_eq!((&draft["status"], &draft["effectiveOn"]), (&"draft".into(), &Value::Null));
    assert_eq!(ask("/policy?slug=terms&version=2").await.0, 404);

    // It comes back from the trash if no other version is in the way.
    done(Method::PUT, &at_second, json!({ "effectiveOn": "2999-01-01" })).await;
    done(Method::DELETE, &at_second, Value::Null).await;
    let other = done(Method::POST, versions, another).await;
    assert_eq!((&other["number"], states(&other)), (&2.into(), vec!["complete".into(), "complete".into()]));
    let restore = json!({ "ids": [second["id"]] });
    let answer = done(Method::POST, "/api/trash/restore", restore.clone()).await;
    let href = format!("/policies?edit={}", other["id"].as_str().unwrap());
    assert_eq!(answer["blocked"][0]["open"]["href"], href, "{answer}");
    done(Method::DELETE, &format!("{versions}/{}", other["id"].as_str().unwrap()), Value::Null).await;
    done(Method::POST, "/api/trash/restore", restore).await;
    let restored = done(Method::GET, &at_second, Value::Null).await;
    assert_eq!((&restored["status"], &restored["effectiveOn"]), (&"draft".into(), &Value::Null));

    // The version before stays for the record, also in another default language.
    done(Method::PUT, &at_second, json!({ "effectiveOn": "2021-01-01" })).await;
    let past = done(Method::GET, &at_first, Value::Null).await;
    assert_eq!((&past["status"], &past["endedOn"]), (&"past".into(), &"2020-12-31".into()));
    let (_, policy) = ask("/policy?slug=terms").await;
    let numbers: Vec<_> =
        policy["versions"].as_array().unwrap().iter().map(|own| &own["version"]).collect();
    assert_eq!((&policy["version"], numbers), (&2.into(), vec![&2.into(), &1.into()]));
    assert_eq!(english(&at_first, "Other", true).await.1["code"], "IN_FORCE");
    let third = json!({ "kindId": terms, "fields": says("한국어만"), "effectiveOn": "2022-01-01" });
    let third = done(Method::POST, versions, third).await;
    let default = json!({ "defaultLocale": "en" });
    let reason = "DEFAULT_LANGUAGE_INCOMPLETE";
    assert_eq!(refused(Method::PATCH, settings, default.clone()).await, is(409, reason));
    let fourth = json!({ "kindId": terms, "fields": says("넷째"), "effectiveOn": "2023-01-01" });
    let fourth = done(Method::POST, versions, fourth).await;
    let at_fourth = format!("{versions}/{}", fourth["id"].as_str().unwrap());
    assert_eq!(english(&at_fourth, "Fourth", true).await.0, 200);
    // Only administrators find a version, by the name of its kind and its number.
    let search = "/api/search?q=fourth";
    let (code, found) = send(Method::GET, search, &member, Value::Null).await;
    assert_eq!((code, &found["total"]), (200, &0.into()));
    assert_eq!(done(Method::GET, search, Value::Null).await["results"][0]["title"], "이용약관 v4");
    // The third one never got its translation, and nobody has to write it now.
    done(Method::PATCH, settings, default).await;
    assert_eq!(shown("").await, text("Fourth", "en", true));
    assert_eq!(shown("&version=1").await, text("First", "en", true));
    assert_eq!(shown("&version=1&locale=ko").await, text("처음", "ko", true));
    assert_eq!(shown("&version=3").await, text("한국어만", "ko", false));
    let third = done(Method::GET, &format!("{versions}/{}", third["id"].as_str().unwrap()), Value::Null).await;
    assert_eq!((&third["shownIn"], states(&third)), (&json!(["ko"]), vec!["outdated".into(), "complete".into()]));
    let listed = done(Method::GET, &format!("{versions}?kind={terms}&before=4&pageSize=2"), Value::Null).await;
    assert_eq!((&listed["total"], &listed["versions"][0]["number"]), (&3.into(), &3.into()));

    // Someone goes back to an earlier version. Its English was never on the site.
    let back = json!({ "kindId": terms, "from": third["id"], "fields": says("Third") });
    let back = done(Method::POST, versions, back).await;
    assert_eq!((&back["number"], states(&back)), (&5.into(), vec!["complete".into(), "outdated".into()]));
    let gone = json!({ "kindId": list[1]["id"], "from": third["id"] });
    assert_eq!(refused(Method::POST, versions, gone).await, is(404, "NOT_FOUND"));
    // A kind takes the version with it that nobody has set a day for.
    let location = json!({ "names": { "en": "Location terms" }, "slug": "location" });
    let location = done(Method::POST, policies, location).await["id"].clone();
    let own = json!({ "kindId": location, "fields": says("Where"), "effectiveOn": "2999-01-01" });
    let own = done(Method::POST, versions, own).await;
    done(Method::DELETE, &format!("{policies}/{}", location.as_str().unwrap()), Value::Null).await;
    assert_eq!(ask("/policy?slug=location&version=1").await.0, 404);
    done(Method::POST, "/api/trash/restore", json!({ "ids": [location] })).await;
    let own = done(Method::GET, &format!("{versions}/{}", own["id"].as_str().unwrap()), Value::Null).await;
    assert_eq!((&own["status"], &own["fields"]), (&"draft".into(), &says("Where")));

    // What ends before the site shows a language was never there in that one.
    done(Method::PATCH, settings, json!({ "languages": [{ "code": "ko", "public": false }] })).await;
    let on = |day: &str| json!({ "kindId": list[1]["id"], "fields": says(day), "effectiveOn": day });
    let old = done(Method::POST, versions, on("2020-01-01")).await["id"].clone();
    let at_old = format!("{versions}/{}", old.as_str().unwrap());
    let korean = json!({ "fields": says("처음"), "complete": true });
    done(Method::PUT, &format!("{at_old}/translations/ko"), korean).await;
    done(Method::POST, versions, on("2021-01-01")).await;
    let old = done(Method::GET, &at_old, Value::Null).await;
    assert_eq!((&old["shownIn"], states(&old)), (&json!(["en"]), vec!["complete".into(), "complete".into()]));
}

#[tokio::test]
async fn assembled_system_tells_webhooks_of_versions_of_policies() {
    use reqwest::Method;
    use serde_json::json;

    let mut receiver = start_webhook_receiver().await;
    let server = start().await;
    let client = reqwest::Client::new();
    let (admin, _) = sign_in(&client, &server, ADMIN).await;
    let done = async |method: Method, path: &str, body: Value| {
        let request = client.request(method, server.url(path)).bearer_auth(&admin).json(&body);
        let response = request.send().await.unwrap();
        let (code, answer) = (response.status().as_u16(), response.json::<Value>().await.unwrap());
        assert_eq!(code, 200, "{path}: {answer}");
        answer
    };
    let says = |words: &str| json!({ "body": { "html": format!("<p>{words}</p>") } });
    let zone = async |name: &str| {
        done(Method::PATCH, "/api/site/settings", json!({ "timeZone": name })).await;
    };
    // The last place of the world where a day begins, 25 hours after the first one.
    zone("Pacific/Pago_Pago").await;
    let there = chrono::Utc::now() + chrono::Duration::hours(14);
    let tomorrow = there.date_naive().to_string();

    let kinds = done(Method::GET, "/api/policies", Value::Null).await;
    let version = json!({ "kindId": kinds["policies"][1]["id"], "fields": says("준비") });
    let version = done(Method::POST, "/api/policies/versions", version).await;
    let version = format!("/api/policies/versions/{}", version["id"].as_str().unwrap());
    let webhook = json!({
        "name": "사이트", "url": receiver.url, "secret": "0123456789abcdef0123456789abcdef",
        "eventNames": ["content.deleted", "content.published", "content.unpublished", "content.updated"],
        "allowPrivateNetworks": true,
    });
    done(Method::POST, "/api/webhooks", webhook).await;
    // The day comes by itself, so this waits for the job that looks for it.
    let mut told = async || {
        let message = tokio::time::timeout(Duration::from_secs(20), receiver.captured.recv());
        let message = message.await.expect("a webhook in time").unwrap();
        let message: Value = serde_json::from_slice(&message.body).unwrap();
        let content = &message["payload"]["content"];
        assert_eq!(content["collection"], "policies");
        let address = (content["slug"].clone(), content["version"].clone());
        assert_eq!(address, ("privacy".into(), 1.into()), "{message}");
        message["name"].as_str().unwrap().to_string()
    };

    // One save is one message, and nobody outside hears of a draft.
    done(Method::PUT, &version, json!({ "fields": says("초안") })).await;
    done(Method::PUT, &version, json!({ "fields": says("내용"), "effectiveOn": "2999-01-01" })).await;
    assert_eq!(told().await, "content.published");
    done(Method::PUT, &version, json!({ "fields": says("고침"), "effectiveOn": "2999-02-01" })).await;
    assert_eq!(told().await, "content.updated");
    done(Method::PUT, &version, json!({ "effectiveOn": "", "fields": says("다시") })).await;
    assert_eq!(told().await, "content.unpublished");
    let planned = done(Method::PUT, &version, json!({ "effectiveOn": tomorrow })).await;
    assert_eq!((told().await.as_str(), &planned["status"]), ("content.published", &"planned".into()));

    zone("Pacific/Kiritimati").await;
    assert_eq!(told().await, "content.updated", "it is in force");
    // Another time zone does not open it again.
    zone("Pacific/Pago_Pago").await;
    assert_eq!(done(Method::GET, &version, Value::Null).await["status"], "inForce");
}

#[tokio::test]
async fn assembled_system_tells_webhooks_of_public_questions() {
    use reqwest::Method;
    use serde_json::json;

    let mut receiver = start_webhook_receiver().await;
    let server = start().await;
    let client = reqwest::Client::new();
    let (admin, _) = sign_in(&client, &server, ADMIN).await;
    let done = async |method: Method, path: &str, body: Value| {
        let request = client.request(method, server.url(path)).bearer_auth(&admin).json(&body);
        let response = request.send().await.unwrap();
        let (code, answer) = (response.status().as_u16(), response.json::<Value>().await.unwrap());
        assert_eq!(code, 200, "{path}: {answer}");
        answer
    };
    let answer = |words: &str| json!({ "answer": { "html": format!("<p>{words}</p>") } });
    let mut questions = vec![];
    for (title, public) in [("관람료", true), ("주차", false)] {
        let question = json!({ "title": title, "fields": answer(title), "public": public });
        let question = done(Method::POST, "/api/faq", question).await;
        questions.push(format!("/api/faq/{}", question["id"].as_str().unwrap()));
    }
    let parking = &questions[1];
    let webhook = json!({
        "name": "사이트", "url": receiver.url, "secret": "0123456789abcdef0123456789abcdef",
        "eventNames": ["content.deleted", "content.published", "content.unpublished", "content.updated"],
        "allowPrivateNetworks": true,
    });
    done(Method::POST, "/api/webhooks", webhook).await;
    let mut told = async || {
        let message = tokio::time::timeout(Duration::from_secs(5), receiver.captured.recv());
        let message = message.await.expect("a webhook in time").unwrap();
        let message: Value = serde_json::from_slice(&message.body).unwrap();
        let content = message["payload"]["content"].clone();
        assert_eq!((&content["collection"], content.get("slug")), (&"faq".into(), None));
        (message["name"].as_str().unwrap().to_string(), content)
    };

    // One save is one message, and nobody outside gets what someone wrote while hiding it.
    let title = "주차할 수 있나요?";
    done(Method::PUT, parking, json!({ "title": "주차 안내", "fields": answer("준비 중") })).await;
    done(Method::PUT, parking, json!({ "title": title, "fields": answer("지하"), "public": true })).await;
    let (name, content) = told().await;
    assert_eq!((name.as_str(), &content["title"]), ("content.published", &title.into()));
    assert_eq!(content["fields"], answer("지하"));
    done(Method::POST, &format!("{parking}/move"), json!({ "up": true })).await;
    assert_eq!(told().await.0, "content.updated");
    done(Method::PUT, parking, json!({ "public": false, "fields": answer("공사 중") })).await;
    let (name, content) = told().await;
    assert_eq!((name.as_str(), content.get("fields")), ("content.unpublished", None));
    done(Method::PUT, parking, json!({ "public": true })).await;
    assert_eq!(told().await.0, "content.published", "and nothing in between");
    done(Method::DELETE, parking, Value::Null).await;
    assert_eq!(told().await.0, "content.deleted");
}

#[tokio::test]
async fn assembled_system_keeps_deleted_things_in_the_trash() {
    use reqwest::{multipart, Method};

    let server = start().await;
    let client = reqwest::Client::new();
    let (admin, _) = sign_in(&client, &server, ADMIN).await;
    add_user(&client, &server, &admin, "haneul").await;
    let (member, _) = sign_in(&client, &server, "haneul").await;
    let send = async |method: Method, path: &str, token: &str, body: Value| {
        let request = client.request(method, server.url(path)).bearer_auth(token);
        let response = request.json(&body).send().await.unwrap();
        (response.status().as_u16(), response.json::<Value>().await.unwrap_or_default())
    };
    let page = async |title: &str| {
        let fields = serde_json::json!({ "excerpt": "", "body": "본문", "heroImage": null });
        let page = serde_json::json!({ "title": title, "slug": "about", "fields": fields });
        let (code, page) = send(Method::POST, "/api/content/pages", &member, page).await;
        assert_eq!(code, 200, "{page}");
        page["id"].as_str().unwrap().to_string()
    };
    let png = [b"\x89PNG\r\n\x1a\n".as_slice(), &[0; 1016]].concat();
    let part = multipart::Part::bytes(png).file_name("logo.png").mime_str("image/png").unwrap();
    let upload = client
        .post(server.url("/api/media"))
        .bearer_auth(&member)
        .multipart(multipart::Form::new().part("file", part));
    let file: Value = upload.send().await.unwrap().json().await.unwrap();
    let file_id = file["id"].as_str().unwrap();
    let opens = async || {
        let address = server.url(file["url"].as_str().unwrap());
        client.get(address).send().await.unwrap().status().as_u16()
    };
    let usage = async || {
        let (_, usage) =
            send(Method::GET, "/api/dashboard/widgets/media.usage", &admin, Value::Null).await;
        let number = &usage["number"];
        (number["value"].as_f64().unwrap(), number["note"]["ko"].as_str().map(str::to_string))
    };

    // Staff may delete, and nobody finds what they deleted.
    let first = page("소개").await;
    let entry = format!("/api/content/pages/{first}");
    let publish = format!("{entry}/publish");
    assert_eq!(send(Method::POST, &publish, &member, Value::Null).await.0, 200);
    assert_eq!(opens().await, 200);
    assert_eq!(send(Method::DELETE, &entry, &member, Value::Null).await.0, 200);
    let media = format!("/api/media/{file_id}");
    assert_eq!(send(Method::DELETE, &media, &member, Value::Null).await.0, 200);
    let public = "/api/content/pages/published?slug=about";
    assert_eq!(send(Method::GET, public, "", Value::Null).await.0, 404);
    assert_eq!(opens().await, 404);
    let note = Some("휴지통 1KB 포함".to_string());
    assert_eq!(usage().await, (1.0, note), "the file still takes up space");
    let (code, gone) = send(Method::GET, &entry, &member, Value::Null).await;
    assert_eq!((code, &gone["restorable"]), (410, &true.into()));

    // Only administrators see the trash.
    let trash = "/api/trash";
    assert_eq!(send(Method::GET, trash, &member, Value::Null).await.0, 403);
    let both = serde_json::json!({ "ids": [first, file_id] });
    for path in ["/api/trash/restore", "/api/trash/purge"] {
        assert_eq!(send(Method::POST, path, &member, both.clone()).await.0, 403);
    }
    let (_, listed) = send(Method::GET, trash, &admin, Value::Null).await;
    assert_eq!(listed["total"], 2);
    let newest = &listed["items"][0];
    assert_eq!((&newest["name"], &newest["deletedBy"]), (&"logo.png".into(), &"haneul".into()));
    let kinds: Vec<_> = listed["kinds"].as_array().unwrap().iter().map(|kind| &kind["name"]).collect();
    assert_eq!(kinds, ["content.pages", "content.faq", "boards", "content.posts", "content.banners", "content.popups", "media", "policies", "content.policies"]);
    for (query, name) in [("kind=content.pages", "소개"), ("search=LOGO", "logo.png"), ("order=asc", "소개")] {
        let (_, found) = send(Method::GET, &format!("{trash}?{query}"), &admin, Value::Null).await;
        assert_eq!(found["items"][0]["name"], name, "{query}");
    }

    // Another page uses the slug by now, so only the file comes back.
    let second = page("새 소개").await;
    let (code, answer) = send(Method::POST, "/api/trash/restore", &admin, both.clone()).await;
    assert_eq!((code, &answer["restored"]), (200, &serde_json::json!([file_id])));
    let taken = serde_json::json!({ "id": first, "name": "소개", "slug": "about", "suggestion": "about-2" });
    assert_eq!(answer["taken"], serde_json::json!([taken]));
    assert_eq!(opens().await, 200, "at the address it had");
    let renamed = serde_json::json!({ "ids": [first], "slug": "about-2" });
    let (_, answer) = send(Method::POST, "/api/trash/restore", &admin, renamed.clone()).await;
    assert_eq!(answer["restored"], serde_json::json!([first]));
    let (_, restored) = send(Method::GET, &entry, &member, Value::Null).await;
    assert_eq!((&restored["status"], &restored["slug"]), (&"draft".into(), &"about-2".into()));
    let (_, found) = send(Method::GET, "/api/search?q=소개", &member, Value::Null).await;
    assert_eq!(found["total"], 2, "the search finds it again: {found}");
    // Someone else was faster.
    let (_, answer) = send(Method::POST, "/api/trash/restore", &admin, renamed).await;
    assert_eq!(answer, serde_json::json!({ "restored": [], "taken": [], "blocked": [] }));

    // Deleted for good, with the file.
    assert_eq!(send(Method::DELETE, &media, &member, Value::Null).await.0, 200);
    let second = format!("/api/content/pages/{second}");
    assert_eq!(send(Method::DELETE, &second, &member, Value::Null).await.0, 200);
    let ids = serde_json::json!({ "ids": [file_id, second.rsplit('/').next().unwrap(), "unknown"] });
    let (_, answer) = send(Method::POST, "/api/trash/purge", &admin, ids).await;
    assert_eq!(answer["purged"], 2);
    assert_eq!(send(Method::GET, trash, &admin, Value::Null).await.1["total"], 0);
    assert_eq!(usage().await, (0.0, None));
    let (code, gone) = send(Method::GET, &second, &member, Value::Null).await;
    assert_eq!((code, &gone["restorable"]), (410, &Value::Null));
    let (_, log) = send(Method::GET, "/api/audit-log?kind=change", &admin, Value::Null).await;
    let done: Vec<_> = log["events"].as_array().unwrap()[..6]
        .iter()
        .map(|event| event["action"].as_str().unwrap())
        .collect();
    assert_eq!(done, ["purged", "purged", "deleted", "deleted", "restored", "restored"]);
}

#[tokio::test]
async fn assembled_system_keeps_the_settings_that_someone_else_changed() {
    let server = start().await;
    let client = reqwest::Client::new();
    let (admin, _) = sign_in(&client, &server, ADMIN).await;
    let change = async |path: &str, changes: Value| {
        let request = client.patch(server.url(path)).bearer_auth(&admin).json(&changes);
        let response = request.send().await.unwrap();
        (response.status().as_u16(), response.json::<Value>().await.unwrap_or_default())
    };

    // Two people have the page open. One hides English, and the other one, who
    // still sees it as public, saves another name.
    let site = "/api/site/settings";
    let english = |public: bool| serde_json::json!([{ "code": "en", "public": public }]);
    let first = serde_json::json!({ "name": "한빛", "languages": english(true) });
    assert_eq!(change(site, first).await.0, 200);
    let hidden = serde_json::json!({ "languages": { "set": english(false) } });
    assert_eq!(change(site, hidden).await.0, 200);
    let (code, saved) = change(site, serde_json::json!({ "name": "한빛문화재단" })).await;
    assert_eq!((code, &saved["languages"]), (200, &english(false)));

    // One allows an address while the other one sets the time to stay signed in.
    let security = "/api/auth/security";
    let allowing = |range: &str, remove: &[&str]| {
        serde_json::json!({ "settings": { "allowedAddresses": {
            "set": [{ "range": range, "note": "지사" }], "remove": remove,
        } } })
    };
    assert_eq!(change(security, allowing("198.51.100.17", &[])).await.0, 200);
    let idle = serde_json::json!({ "settings": { "idleMinutes": 60 } });
    let (code, saved) = change(security, idle).await;
    assert_eq!((code, &saved["settings"]["idleMinutes"]), (200, &60.into()));
    assert_eq!(saved["settings"]["allowedAddresses"][0]["range"], "198.51.100.17");
    let (_, saved) = change(security, allowing("203.0.113.24", &["192.0.2.45"])).await;
    assert_eq!(saved["settings"]["allowedAddresses"].as_array().unwrap().len(), 2);

    // Nobody believes that a misspelled setting was saved.
    let misspelled = serde_json::json!({ "titel": "한빛" });
    assert_eq!(change(site, misspelled.clone()).await.0, 400);
    let misspelled = serde_json::json!({ "settings": misspelled });
    assert_eq!(change(security, misspelled).await.0, 400);

    // Everyone answers only for what they changed themselves.
    let log: Value = client
        .get(server.url("/api/audit-log?eventName=settings.changed"))
        .bearer_auth(&admin)
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    let changed = log["events"][0]["payload"]["changes"].as_array().unwrap();
    assert_eq!((changed.len(), &changed[0]["key"]), (1, &"name".into()));
}

#[tokio::test]
async fn assembled_system_arranges_the_dashboard() {
    let server = start().await;
    let client = reqwest::Client::new();
    let (admin, _) = sign_in(&client, &server, ADMIN).await;
    add_user(&client, &server, &admin, "haneul").await;
    let (member, _) = sign_in(&client, &server, "haneul").await;
    let get = async |path: &str, token: &str| {
        let response = client
            .get(server.url(path))
            .bearer_auth(token)
            .send()
            .await
            .unwrap();
        (response.status().as_u16(), response.json::<Value>().await.unwrap_or_default())
    };
    let save = async |body: Value, token: &str| {
        client
            .patch(server.url("/api/dashboard/settings"))
            .bearer_auth(token)
            .json(&body)
            .send()
            .await
            .unwrap()
            .status()
            .as_u16()
    };
    let ids = |body: &Value| -> Vec<String> {
        body["widgets"]
            .as_array()
            .unwrap()
            .iter()
            .map(|widget| widget["id"].as_str().unwrap().to_string())
            .collect()
    };

    // Numbers show at once. Charts and shortcuts wait for an administrator.
    let numbers =
        ["content.draft-pages", "media.usage", "forms.new-responses", "inquiries.waiting"];
    let (code, first) = get("/api/dashboard", &member).await;
    assert_eq!(code, 200);
    assert_eq!(ids(&first), numbers);

    // Only administrators arrange it, and everyone sees the result.
    let arrangement = serde_json::json!({
        "widgets": [
            { "id": "dashboard.shortcuts", "shown": true },
            { "id": "forms.response-trend", "shown": true },
            { "id": "media.usage", "shown": false },
            { "id": "content.draft-pages", "shown": true },
        ],
        "shortcuts": [
            { "name": "Visits", "address": "https://analytics.google.com/", "shown": true },
            { "name": "Later", "address": "/forms", "shown": false },
        ],
    });
    assert_eq!(get("/api/dashboard/arrangement", &member).await.0, 403);
    assert_eq!(save(arrangement.clone(), &member).await, 403);
    let mut unsafe_link = arrangement.clone();
    unsafe_link["shortcuts"][0]["address"] = "javascript:alert(1)".into();
    assert_eq!(save(unsafe_link, &admin).await, 400);
    assert_eq!(save(arrangement, &admin).await, 200);

    let (_, shown) = get("/api/dashboard", &member).await;
    assert_eq!(
        ids(&shown),
        [
            "dashboard.shortcuts",
            "forms.response-trend",
            "content.draft-pages",
            // Not part of what was saved, so it counts as newly installed.
            "forms.new-responses",
            "inquiries.waiting",
        ]
    );
    assert_eq!(shown["shortcuts"].as_array().unwrap().len(), 1);
    let (_, every) = get("/api/dashboard/arrangement", &admin).await;
    let every = every["widgets"].as_array().unwrap();
    let trend = every.iter().find(|own| own["id"] == "members.sign-up-trend").unwrap();
    assert_eq!(trend["new"], true);
    assert_eq!(trend["shown"], false, "a chart waits for an administrator");
    let last = every.last().unwrap();
    assert_eq!((&last["id"], &last["shown"]), (&"backup.failed-backups".into(), &true.into()));

    let (_, history) = get("/api/audit-log?eventName=settings.changed", &admin).await;
    assert_eq!(history["total"], 1);
    assert_eq!(history["events"][0]["payload"]["plugin"], "dashboard");

    // Two people had it open. One shows a widget, and the other deletes a shortcut.
    for changes in [
        serde_json::json!({ "widgets": { "set": [{ "id": "media.usage", "shown": true }] } }),
        serde_json::json!({ "shortcuts": { "remove": ["2"] } }),
    ] {
        assert_eq!(save(changes, &admin).await, 200);
    }
    let (_, every) = get("/api/dashboard/arrangement", &admin).await;
    let usage = &every["widgets"][2];
    assert_eq!((&usage["id"], &usage["shown"]), (&"media.usage".into(), &true.into()));
    let shortcuts = every["shortcuts"].as_array().unwrap();
    assert_eq!((shortcuts.len(), &shortcuts[0]["name"]), (1, &"Visits".into()));

    // Responses of today show up in the number and at the end of the chart.
    let form: Value = client
        .post(server.url("/api/forms"))
        .bearer_auth(&admin)
        .json(&serde_json::json!({
            "name": "Contact", "description": "", "successMessage": "Thanks",
            "enabled": true, "maxSubmissionsPerHour": 10,
            "fields": [{
                "id": "email", "kind": "email", "label": "Email",
                "options": [], "placeholder": "", "required": true,
            }],
        }))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    for _ in 0..2 {
        let sent = client
            .post(server.url("/api/forms/submit"))
            .json(&serde_json::json!({
                "formId": form["id"], "values": { "email": "visitor@example.com" },
            }))
            .send()
            .await
            .unwrap();
        assert!(sent.status().is_success());
    }
    let (_, number) = get("/api/dashboard/widgets/forms.new-responses", &member).await;
    assert_eq!(number["number"]["value"], 2.0);
    let trend = "/api/dashboard/widgets/forms.response-trend";
    let (_, chart) = get(trend, &member).await;
    let days = chart["chart"]["days"].as_array().unwrap();
    assert_eq!((days.len(), &days[29]["count"]), (30, &2.into()));
    assert_eq!(chart["previousTotal"], 0);

    // A period that ended before today leaves them out.
    let (from, to) = (days[0]["date"].as_str().unwrap(), days[28]["date"].as_str().unwrap());
    let (_, earlier) = get(&format!("{trend}?from={from}&to={to}"), &member).await;
    let earlier = earlier["chart"]["days"].as_array().unwrap();
    assert_eq!(earlier.len(), 29);
    assert!(earlier.iter().all(|day| day["count"] == 0));

    assert_eq!(get(&format!("{trend}?days=5000"), &member).await.0, 400);
    assert_eq!(get("/api/dashboard/widgets/gone.widget", &member).await.0, 404);
}

/// Numbers and charts of what goes one day tell what they leave out.
#[tokio::test]
async fn assembled_system_counts_inquiries_and_members_on_the_dashboard() {
    let server = start().await;
    let client = reqwest::Client::new();
    let (admin, _) = sign_in(&client, &server, ADMIN).await;
    add_user(&client, &server, &admin, "haneul").await;
    let (helper, _) = sign_in(&client, &server, "haneul").await;

    let now = chrono::Utc::now();
    let ago = |days: i64| (now - chrono::Duration::days(days)).to_rfc3339();
    let inquiries = [("a", "received", 0), ("b", "received", 3), ("c", "working", 0), ("d", "done", 3)];
    let members = [("m", 0, None), ("n", 3, None), ("left", 3, Some(1)), ("old", 40, None)];
    let database = Database::connect(server.writable_database_url()).await.unwrap();
    let kind = "SELECT id FROM members_kinds LIMIT 1";
    for (number, (id, state, days)) in inquiries.into_iter().enumerate() {
        let sql = format!(
            "INSERT INTO inquiries_entries
                 (id, number, name, email, title, body, consent, consent_details, state, created_at)
             VALUES ('{id}', {number}, '김하늘', '{id}@example.com', '주차', '내용', '', '', '{state}', '{}')",
            ago(days),
        );
        database.execute_unprepared(&sql).await.unwrap();
    }
    for (id, joined, left) in members {
        let left = left.map_or("NULL".to_string(), |days| format!("'{}'", ago(days)));
        let sql = format!(
            "INSERT INTO members_accounts (id, kind_id, joined_at, left_at)
             VALUES ('{id}', ({kind}), '{}', {left})",
            ago(joined),
        );
        database.execute_unprepared(&sql).await.unwrap();
    }

    let widget = async |id: &str| -> Value {
        let path = server.url(&format!("/api/dashboard/widgets/{id}"));
        // Whoever works with the lists behind them sees them as well.
        let response = client.get(path).bearer_auth(&helper).send().await.unwrap();
        assert_eq!(response.status(), 200, "{id}");
        response.json().await.unwrap()
    };
    let waiting = widget("inquiries.waiting").await;
    assert_eq!(waiting["number"]["value"], 2.0);
    assert_eq!(waiting["number"]["note"]["ko"], "오늘 접수 1건");
    assert_eq!(waiting["number"]["note"]["en"], "1 received today");
    let listed: Value = client
        .post(server.url("/api/inquiries/search"))
        .bearer_auth(&helper)
        .json(&serde_json::json!({ "conditions": { "state": "received" } }))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(listed["total"], 2, "the list that the number leads to");

    for (id, note, expected) in [
        ("inquiries.inquiry-trend", "지우거나 파기한 문의는 세지 않습니다.", [2, 2]),
        ("members.sign-up-trend", "탈퇴한 회원은 세지 않습니다.", [1, 1]),
        ("forms.response-trend", "지우거나 파기한 응답은 세지 않습니다.", [0, 0]),
    ] {
        let chart = widget(id).await["chart"].clone();
        assert_eq!(chart["note"]["ko"], note);
        let days = chart["days"].as_array().unwrap();
        let count = |day: usize| days[day]["count"].as_u64().unwrap();
        assert_eq!([count(26), count(29)], expected, "{id}: {days:?}");
        let total: u64 = (0..days.len()).map(count).sum();
        assert_eq!(total, expected.iter().sum::<u64>(), "{id}");
    }
}

#[tokio::test]
async fn assembled_system_shows_boards_on_the_dashboard() {
    use reqwest::Method;

    let server = start().await;
    let client = reqwest::Client::new();
    let (admin, _) = sign_in(&client, &server, ADMIN).await;
    add_user(&client, &server, &admin, "haneul").await;
    let (member, _) = sign_in(&client, &server, "haneul").await;
    let done = async |method: Method, path: &str, token: &str, body: Value| {
        let request = client.request(method, server.url(path)).bearer_auth(token).json(&body);
        let response = request.send().await.unwrap();
        let (code, answer) = (response.status().as_u16(), response.json::<Value>().await.unwrap());
        assert_eq!(code, 200, "{path}: {answer}");
        answer
    };
    let make = async |slug: &str, name: &str| {
        let board = serde_json::json!({ "slug": slug, "names": { "ko": name } });
        let board = done(Method::POST, "/api/boards", &admin, board).await;
        board["id"].as_str().unwrap().to_string()
    };
    let write = async |board: &str, more: Value| {
        let mut post = serde_json::json!({
            "boardId": board, "title": "글", "fields": { "body": "본문", "heroImage": null },
        });
        post.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
        let post = done(Method::POST, "/api/boards/posts", &member, post).await;
        format!("/api/boards/posts/{}", post["id"].as_str().unwrap())
    };
    let ids = |body: &Value| -> Vec<String> {
        let widgets = body["widgets"].as_array().unwrap().iter();
        widgets.map(|widget| widget["id"].as_str().unwrap().to_string()).collect()
    };
    let dashboard = async || done(Method::GET, "/api/dashboard", &member, Value::Null).await;
    let arrangement = async || done(Method::GET, "/api/dashboard/arrangement", &admin, Value::Null).await;
    let notice = make("notice", "공지사항").await;
    let press = make("press", "보도자료").await;

    // The number is there as long as somebody has to approve something.
    let requests = "boards.review-requests".to_string();
    assert!(!ids(&dashboard().await).contains(&requests));
    let every = ids(&arrangement().await);
    assert!(!every.contains(&requests) && every.contains(&"boards.post-trend".to_string()));
    let at_press = format!("/api/boards/{press}");
    let approving = |on: bool| serde_json::json!({ "approvalEnabled": on });
    done(Method::PATCH, &at_press, &admin, approving(true)).await;
    assert!(ids(&dashboard().await).contains(&requests));
    let waiting = write(&press, serde_json::json!({})).await;
    done(Method::POST, &format!("{waiting}/review"), &member, Value::Null).await;
    let number = done(Method::GET, "/api/dashboard/widgets/boards.review-requests", &member, Value::Null).await;
    assert_eq!(number["number"]["value"], 1.0);
    done(Method::PATCH, &at_press, &admin, approving(false)).await;
    assert!(!ids(&dashboard().await).contains(&requests));

    // Counts what is published, of one board or of all. Drafts, planned posts, and those
    // that were taken down do not count, but those whose last day is over do.
    let trend = async |query: &str| {
        let path = format!("/api/dashboard/widgets/boards.post-trend{query}");
        let answer = done(Method::GET, &path, &member, Value::Null).await;
        let days = answer["chart"]["days"].as_array().unwrap();
        let count = |day: &Value| day["count"].as_u64().unwrap();
        // By the name of the board, each with as many days as the whole.
        let parts = answer["parts"]["items"].as_array().cloned().unwrap_or_default();
        let parts: Vec<_> = parts
            .iter()
            .map(|part| {
                let counts = part["counts"].as_array().unwrap();
                assert_eq!(counts.len(), days.len());
                let sum: u64 = counts.iter().map(|count| count.as_u64().unwrap()).sum();
                (part["name"]["ko"].as_str().unwrap().to_string(), sum)
            })
            .collect();
        (days.iter().map(count).sum::<u64>(), count(days.last().unwrap()), parts)
    };
    let boards = |notice: u64, press: u64| {
        vec![("공지사항".to_string(), notice), ("보도자료".to_string(), press)]
    };
    let later = serde_json::json!({ "publishAt": "2999-01-01T09:00" });
    let (first, second) = (write(&notice, serde_json::json!({})).await, write(&notice, serde_json::json!({})).await);
    for post in [&first, &second, &waiting, &write(&notice, later).await] {
        done(Method::POST, &format!("{post}/publish"), &member, Value::Null).await;
    }
    write(&notice, serde_json::json!({})).await;
    assert_eq!(trend("").await, (3, 3, vec![]));
    assert_eq!(trend("?parts=true&days=7").await, (3, 3, boards(2, 1)));
    done(Method::POST, &format!("{second}/unpublish"), &member, Value::Null).await;
    assert_eq!(trend("?parts=true").await, (2, 2, boards(1, 1)));
    done(Method::DELETE, &first, &member, Value::Null).await;
    assert_eq!(trend("?parts=true").await, (1, 1, boards(0, 1)));

    // Every board has a shortcut that an administrator can turn on. It follows the board.
    let shortcut = format!("boards.new-post.{notice}");
    let offered = arrangement().await["shortcuts"].clone();
    assert_eq!(offered.as_array().unwrap().len(), 2);
    assert_eq!((&offered[0]["id"], &offered[0]["shown"]), (&shortcut.as_str().into(), &false.into()));
    let offer = &offered[0]["offered"];
    assert_eq!((&offer["kind"]["ko"], &offer["owner"]["ko"]), (&"게시판".into(), &"공지사항".into()));
    let on = serde_json::json!({
        "widgets": [{ "id": "dashboard.shortcuts", "shown": true }],
        "shortcuts": [
            { "id": shortcut, "name": "공지사항 새 글 쓰기", "address": "/", "shown": true },
            { "name": "Visits", "address": "https://analytics.google.com/", "shown": true },
        ],
    });
    done(Method::PATCH, "/api/dashboard/settings", &admin, on).await;
    let at_notice = format!("/api/boards/{notice}");
    let moved = serde_json::json!({ "slug": "news", "names": { "ko": "새 소식" } });
    done(Method::PATCH, &at_notice, &admin, moved).await;
    let link = serde_json::json!({
        "id": shortcut,
        "name": { "en": "New post in 새 소식", "ko": "새 소식 새 글 쓰기" },
        "address": "/boards?board=news&edit=new",
    });
    assert_eq!(dashboard().await["shortcuts"][0], link);
    done(Method::DELETE, &at_notice, &admin, Value::Null).await;
    let left = dashboard().await["shortcuts"].clone();
    assert_eq!((left.as_array().unwrap().len(), &left[0]["name"]["ko"]), (1, &"Visits".into()));
    let back = serde_json::json!({ "ids": [notice] });
    done(Method::POST, "/api/trash/restore", &admin, back).await;
    assert_eq!(dashboard().await["shortcuts"][0], link);
}

#[tokio::test]
async fn assembled_system_translates_content() {
    let server = start().await;
    let client = reqwest::Client::new();
    let (admin, _) = sign_in(&client, &server, ADMIN).await;
    add_user(&client, &server, &admin, "haneul").await;
    let (member, _) = sign_in(&client, &server, "haneul").await;
    let send = async |method: reqwest::Method, path: &str, token: &str, body: Value| {
        let response = client
            .request(method, server.url(path))
            .bearer_auth(token)
            .json(&body)
            .send()
            .await
            .unwrap();
        (response.status().as_u16(), response.json::<Value>().await.unwrap_or_default())
    };
    use reqwest::Method;

    let site = serde_json::json!({
        "name": "한빛문화재단", "defaultLocale": "ko", "timeZone": "Asia/Seoul",
        "languages": [{ "code": "en", "public": true }, { "code": "ja", "public": false }],
    });
    let (code, _) = send(Method::PATCH, "/api/site/settings", &admin, site).await;
    assert_eq!(code, 200);
    let public_site: Value = client
        .get(server.url("/api/site/public"))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(public_site["languages"].as_array().unwrap().len(), 1);

    // Without content the default language is free to change.
    let site = async |default: &str, other: &str| {
        let site = serde_json::json!({
            "name": "한빛문화재단", "defaultLocale": default, "timeZone": "Asia/Seoul",
            "languages": [{ "code": other, "public": true }, { "code": "ja", "public": false }],
        });
        send(Method::PATCH, "/api/site/settings", &admin, site).await
    };
    assert_eq!(site("en", "ko").await.0, 200);
    assert_eq!(site("ko", "en").await.0, 200);

    // A draft may lack everything but its slug.
    let empty = serde_json::json!({ "excerpt": "", "body": "", "heroImage": null });
    let draft = serde_json::json!({ "title": "", "slug": "about", "fields": empty });
    let (code, draft) = send(Method::POST, "/api/content/pages", &member, draft).await;
    assert_eq!(code, 200, "{draft}");
    let entry = format!("/api/content/pages/{}", draft["id"].as_str().unwrap());
    let (code, refused) =
        send(Method::POST, &format!("{entry}/publish"), &member, Value::Null).await;
    assert_eq!((code, &refused["code"]), (400, &"INCOMPLETE".into()));
    assert_eq!(refused["missing"], serde_json::json!(["title", "body"]));

    let korean = serde_json::json!({
        "title": "기관 소개",
        "fields": { "excerpt": "요약", "body": "본문", "heroImage": null },
    });
    assert_eq!(send(Method::PUT, &entry, &member, korean).await.0, 200);
    let (code, _) = send(Method::POST, &format!("{entry}/publish"), &member, Value::Null).await;
    assert_eq!(code, 200);

    let english = format!("{entry}/translations/en");
    let (code, blank) = send(Method::GET, &english, &member, Value::Null).await;
    assert_eq!((code, &blank["state"]), (200, &"missing".into()));
    let translation = serde_json::json!({
        "title": "About us", "complete": true, "sourceRevision": blank["sourceRevision"],
        "fields": { "excerpt": "", "body": "Body", "heroImage": null },
    });
    let (code, saved) = send(Method::PUT, &english, &member, translation).await;
    assert_eq!((code, &saved["state"]), (200, &"complete".into()), "{saved}");
    let unknown = format!("{entry}/translations/fr");
    let (code, unknown) = send(Method::GET, &unknown, &member, Value::Null).await;
    assert_eq!((code, &unknown["code"]), (404, &"UNKNOWN_LANGUAGE".into()));

    let public = async |locale: &str| -> Value {
        client
            .get(server.url(&format!("/api/content/pages/published?slug=about{locale}")))
            .send()
            .await
            .unwrap()
            .json()
            .await
            .unwrap()
    };
    let english = public("&locale=en").await;
    assert_eq!((&english["title"], &english["translated"]), (&"About us".into(), &true.into()));
    let japanese = public("&locale=ja").await;
    assert_eq!((&japanese["locale"], &japanese["translated"]), (&"ko".into(), &false.into()));
    assert_eq!(public("").await["title"], "기관 소개");
    let mut names: Vec<_> = english.as_object().unwrap().keys().map(String::as_str).collect();
    names.sort_unstable();
    assert_eq!(
        names,
        ["fields", "locale", "publishedAt", "slug", "title", "translated", "updatedAt"],
        "anyone can read this, so accounts must stay out"
    );

    // Another page without English keeps it from becoming the default language.
    let visit = serde_json::json!({
        "title": "오시는 길", "slug": "visit",
        "fields": { "excerpt": "", "body": "본문", "heroImage": null },
    });
    let (_, visit) = send(Method::POST, "/api/content/pages", &member, visit).await;
    let visit = format!("/api/content/pages/{}", visit["id"].as_str().unwrap());
    let (code, refused) = site("en", "ko").await;
    assert_eq!((code, &refused["code"]), (409, &"DEFAULT_LANGUAGE_INCOMPLETE".into()));
    assert_eq!(public("").await["locale"], "ko");
    assert_eq!(site("ko", "en").await.0, 200, "other settings can still change");
    let progress = "/api/site/languages/progress";
    assert_eq!(send(Method::GET, progress, &member, Value::Null).await.0, 403);
    let (_, told) = send(Method::GET, progress, &admin, Value::Null).await;
    let english = &told["languages"][1];
    assert_eq!((&english["code"], &english["incomplete"]), (&"en".into(), &1.into()), "{told}");
    assert_eq!(english["collections"][0]["labelKo"], "페이지");

    let translation = serde_json::json!({
        "title": "Visit us", "complete": true, "sourceRevision": null,
        "fields": { "excerpt": "", "body": "Body", "heroImage": null },
    });
    let english = format!("{visit}/translations/en");
    assert_eq!(send(Method::PUT, &english, &member, translation).await.0, 200);
    // One setting is enough. The old default language stays public.
    let default = async |code: &str| {
        let change = serde_json::json!({ "defaultLocale": code });
        send(Method::PATCH, "/api/site/settings", &admin, change).await
    };
    let (code, saved) = default("en").await;
    assert_eq!(code, 200, "{saved}");
    let korean = serde_json::json!({ "code": "ko", "public": true });
    assert!(saved["languages"].as_array().unwrap().contains(&korean), "{saved}");
    assert_eq!(public("").await["title"], "About us");
    assert_eq!(public("&locale=ko").await["title"], "기관 소개");
    let (_, found) = send(Method::GET, "/api/search?q=About", &member, Value::Null).await;
    assert_eq!(found["total"], 1, "the search follows the default language: {found}");
    assert_eq!(default("ko").await.0, 200);
    assert_eq!(public("").await["title"], "기관 소개");

    let (_, listed) = send(Method::GET, "/api/content/pages", &member, Value::Null).await;
    let languages = &listed["entries"][0]["languages"];
    for state in [
        serde_json::json!({ "locale": "ko", "state": "complete" }),
        serde_json::json!({ "locale": "en", "state": "complete" }),
        serde_json::json!({ "locale": "ja", "state": "missing" }),
    ] {
        assert!(languages.as_array().unwrap().contains(&state), "{languages}");
    }
    assert_eq!(languages[0]["locale"], "ko", "the default language comes first");
    assert_eq!(listed["entries"][0]["updatedBy"], "haneul");
    let history = "/api/audit-log?eventName=content.translation_saved";
    let (_, history) = send(Method::GET, history, &admin, Value::Null).await;
    assert_eq!(history["events"][0]["payload"]["locale"], "en");
}

/// A server for mails that takes everything, except for some addresses, and remembers it.
struct MailServer {
    port: u16,
    /// Accounts and mails as they came in.
    heard: std::sync::Arc<std::sync::Mutex<Vec<String>>>,
}

impl MailServer {
    async fn start() -> Self {
        use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};

        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = listener.local_addr().unwrap().port();
        let heard = std::sync::Arc::new(std::sync::Mutex::new(vec![]));
        let ears = heard.clone();
        tokio::spawn(async move {
            while let Ok((stream, _)) = listener.accept().await {
                let ears = ears.clone();
                tokio::spawn(async move {
                    let (read, mut write) = stream.into_split();
                    let mut lines = BufReader::new(read).lines();
                    write.write_all(b"220 mail.test\r\n").await.unwrap();
                    let mut mail = None::<String>;
                    while let Ok(Some(line)) = lines.next_line().await {
                        if let Some(text) = &mut mail {
                            if line != "." {
                                text.push_str(&line);
                                text.push('\n');
                                continue;
                            }
                            ears.lock().unwrap().push(mail.take().unwrap());
                            if write.write_all(b"250 2.0.0 I have it\r\n").await.is_err() {
                                return;
                            }
                            continue;
                        }
                        let command = line.to_uppercase();
                        let answer = match command.split([' ', ':']).next().unwrap_or_default() {
                            "EHLO" => "250-mail.test\r\n250 AUTH PLAIN",
                            "AUTH" => {
                                ears.lock().unwrap().push(line);
                                "235 2.7.0 Welcome"
                            }
                            "RCPT" if command.contains("NOBODY@") => "550 5.1.1 No such user",
                            "RCPT" if command.contains("BUSY@") => "451 4.7.1 Come back later",
                            "DATA" => {
                                mail = Some(String::new());
                                "354 Go on"
                            }
                            "QUIT" => "221 Bye",
                            "MAIL" | "RCPT" => "250 2.0.0 Fine",
                            _ => "500 5.5.2 What?",
                        };
                        // Nobody has to wait for the goodbye.
                        if write.write_all(format!("{answer}\r\n").as_bytes()).await.is_err() {
                            return;
                        }
                    }
                });
            }
        });
        Self { port, heard }
    }

    fn heard(&self) -> Vec<String> {
        self.heard.lock().unwrap().clone()
    }
}

#[tokio::test]
async fn assembled_system_sends_mails_of_plugins() {
    use reqwest::Method;
    use serde_json::json;

    let server = start().await;
    let post_office = MailServer::start().await;
    let client = reqwest::Client::new();
    let (admin, _) = sign_in(&client, &server, ADMIN).await;
    add_user(&client, &server, &admin, "member").await;
    let (member, _) = sign_in(&client, &server, "member").await;
    let send = async |method: Method, path: &str, token: &str, body: Value| {
        let request = client.request(method, server.url(path)).bearer_auth(token).json(&body);
        let response = request.send().await.unwrap();
        (response.status().as_u16(), response.json::<Value>().await.unwrap_or_default())
    };
    let done = async |method: Method, path: &str, body: Value| {
        let (code, answer) = send(method, path, &admin, body).await;
        assert_eq!(code, 200, "{path}: {answer}");
        answer
    };
    let refused = async |method: Method, path: &str, body: Value| {
        let (code, answer) = send(method, path, &admin, body).await;
        (code, answer["code"].as_str().unwrap_or_default().to_string())
    };
    let is = |code: u16, reason: &str| (code, reason.to_string());
    let (mail, settings, search) = ("/api/mail", "/api/mail/settings", "/api/mail/messages/search");

    // Only administrators have to do with mails.
    let menus = done(Method::GET, "/api/menus", Value::Null).await;
    let entries: Vec<_> = menus.as_array().expect("menus").iter().filter(|menu| menu["plugin"] == "mail").collect();
    assert_eq!(entries[0]["items"][0]["adminOnly"], true, "{menus}");
    for (method, path) in [
        (Method::GET, mail),
        (Method::GET, "/api/mail/forms-received"),
        (Method::GET, settings),
        (Method::PATCH, settings),
        (Method::POST, search),
        (Method::POST, "/api/mail/messages/1/send"),
    ] {
        assert_eq!(send(method, path, &member, json!({})).await.0, 403, "{path}");
    }

    // A site can begin in any language, also in one that no plugin brings words in. Then it
    // is the English ones that are sent.
    let default = async |code: &str, others: &[&str]| {
        let languages: Vec<_> =
            others.iter().map(|code| json!({ "code": code, "public": true })).collect();
        let changes = json!({ "defaultLocale": code, "languages": languages });
        done(Method::PATCH, "/api/site/settings", changes).await;
        let list = done(Method::GET, mail, Value::Null).await;
        let template = &list["templates"][0];
        (template["title"].clone(), template["languages"][0]["state"].clone())
    };
    let english = "[{{site-name}}] New response to {{form-name}}";
    assert_eq!(default("en", &["ko"]).await, (english.into(), "complete".into()));
    assert_eq!(default("ja", &["ko"]).await, ("".into(), "missing".into()));
    let korean = "[{{site-name}}] {{form-name}}에 새 응답이 들어왔습니다";
    assert_eq!(default("ko", &["en"]).await, (korean.into(), "complete".into()));

    // Plugins bring their words, which are finished in the languages of the site.
    let languages = json!({ "languages": [{ "code": "en", "public": true }, { "code": "ja", "public": true }] });
    done(Method::PATCH, "/api/site/settings", languages).await;
    let list = done(Method::GET, mail, Value::Null).await;
    let template = &list["templates"][0];
    assert_eq!((&list["isSetUp"], &template["id"]), (&false.into(), &"forms-received".into()));
    assert_eq!(template["inDefaultLanguage"], true, "it goes to administrators");
    let states: Vec<_> =
        template["languages"].as_array().unwrap().iter().map(|own| &own["state"]).collect();
    assert_eq!(states, ["complete", "complete", "missing"]);
    let received = "/api/mail/forms-received";
    let words = |title: &str, body: &str| json!({ "title": title, "fields": { "body": { "html": body } } });
    // What they bring is right as it is.
    let first = json!({ "title": template["title"], "fields": template["fields"] });
    assert_eq!(done(Method::PUT, received, first).await["contentEdit"], template["contentEdit"]);
    for (title, body, reason) in [
        ("{{폼이름}}", "<p>{{응답 링크}}</p>", "UNKNOWN_VALUE"),
        ("New", "<p>{{폼 이름}</p><p>{{응답 링크}}</p>", "UNKNOWN_VALUE"),
        ("New", "<p>{{폼 이름}}</p>", "VALUE_NEEDED"),
        ("", "<p>{{응답 링크}}</p>", "INCOMPLETE"),
    ] {
        assert_eq!(refused(Method::PUT, received, words(title, body)).await, is(400, reason));
    }
    let ours = words("[{{Site name}}] {{폼 이름}}", "<p>Number {{응답 <strong>번호</strong>}} at {{Response link}}</p>");
    let saved = done(Method::PUT, received, ours).await;
    assert_eq!(saved["title"], "[{{site-name}}] {{form-name}}");
    assert_eq!(saved["fields"]["body"]["html"], "<p>Number {{response-number}} at {{response-link}}</p>");
    done(Method::PATCH, "/api/site/settings", json!({ "texts": { "ko": { "name": "Hanbit" } } })).await;

    // What a plugin brings in another language stays until someone looks at it.
    let states: Vec<_> =
        saved["languages"].as_array().unwrap().iter().map(|own| &own["state"]).collect();
    assert_eq!(states, ["complete", "outdated", "missing"]);
    let english = done(Method::GET, "/api/mail/forms-received/translations/en", Value::Null).await;
    assert_eq!((&english["complete"], &english["revision"]), (&true.into(), &0.into()));
    let ours = json!({ "title": english["title"], "fields": english["fields"], "complete": true, "revision": 0 });
    let english = done(Method::PUT, "/api/mail/forms-received/translations/en", ours).await;
    assert_eq!((&english["state"], &english["revision"]), (&"complete".into(), &1.into()));

    // Without a server for mails they fail, but responses arrive all the same.
    let form = json!({
        "name": "Visits", "fields": [{ "id": "name", "label": "Name", "kind": "text" }],
        "notify": ["skylark@example.com", "nobody@example.com", "busy@example.com"],
    });
    let form = done(Method::POST, "/api/forms", form).await["id"].clone();
    let submit = async || {
        let response = json!({ "formId": form, "values": { "name": "Very Private" } });
        let sent = client.post(server.url("/api/forms/submit")).json(&response).send().await.unwrap();
        assert_eq!(sent.status(), 200);
    };
    submit().await;
    // The mails with these results, once nothing waits for its first attempt anymore.
    let history = async |request: Value| {
        for _ in 0..60 {
            let found = done(Method::POST, search, request.clone()).await;
            let mails = found["mails"].as_array().unwrap();
            let waits = |own: &Value| own["status"] == "sending" && own["attempts"] == 0;
            if !mails.is_empty() && !mails.iter().any(waits) {
                return found;
            }
            tokio::time::sleep(std::time::Duration::from_millis(500)).await;
        }
        panic!("the mails still wait");
    };
    let found = history(json!({})).await;
    for own in found["mails"].as_array().unwrap() {
        assert_eq!((&own["status"], &own["reason"]), (&"failed".into(), &"noSettings".into()), "{own}");
    }
    let to_skylark = json!({ "recipient": " Skylark@example.com" });
    let found = history(to_skylark.clone()).await;
    let ours = found["mails"][0].clone();
    assert_eq!((&found["total"], &ours["recipient"]), (&1.into(), &"sk***@example.com".into()));
    assert_eq!(done(Method::POST, search, json!({ "recipient": "skylark" })).await["total"], 0);
    let again = format!("/api/mail/messages/{}/send", ours["id"].as_str().unwrap());
    assert_eq!(refused(Method::POST, &again, Value::Null).await, is(409, "NO_SETTINGS"));
    let test = "/api/mail/test";
    let to = json!({ "to": "harin@example.com" });
    assert_eq!(refused(Method::POST, test, to.clone()).await, is(409, "NO_SETTINGS"));

    // Someone tries the settings before saving them.
    let ours = json!({
        "fromAddress": "no-reply@example.com", "replyTo": "info@example.com",
        "adminUrl": "https://cms.example.com/", "host": "127.0.0.1", "port": post_office.port,
        "security": "none", "username": "sender", "password": "top-secret",
    });
    let unsaved = json!({ "to": "harin@example.com", "settings": ours });
    assert_eq!(done(Method::POST, test, unsaved).await["sent"], true);
    assert_eq!(done(Method::GET, settings, Value::Null).await["isSetUp"], false);
    let saved = done(Method::PATCH, settings, ours).await;
    assert_eq!((&saved["isSetUp"], &saved["hasPassword"]), (&true.into(), &true.into()));
    assert!(!saved.to_string().contains("top-secret"));
    // Nobody can have the password sent to a server of their own.
    let theirs = json!({ "host": "smtp.attacker.example" });
    assert_eq!(refused(Method::PATCH, settings, theirs.clone()).await, is(400, "PASSWORD_REQUIRED"));
    let theirs = json!({ "to": "harin@example.com", "settings": theirs });
    assert_eq!(refused(Method::POST, test, theirs).await, is(400, "PASSWORD_REQUIRED"));
    let closed = json!({ "to": "harin@example.com", "settings": { "port": 1 } });
    let answer = done(Method::POST, test, closed).await;
    assert_eq!((&answer["sent"], &answer["reason"]), (&false.into(), &"unreachable".into()));
    let example = json!({ "to": "harin@example.com", "template": {
        "id": "forms-received", "locale": "en", "title": "Try {{Form name}}",
        "fields": { "body": { "html": "<p>{{Response link}}</p>" } },
    } });
    assert_eq!(done(Method::POST, test, example).await["sent"], true);

    // What failed goes out when someone asks for it, with a link to the admin and without
    // what the visitor wrote.
    done(Method::POST, &again, Value::Null).await;
    let found = history(to_skylark.clone()).await;
    assert_eq!((&found["mails"][0]["status"], &found["mails"][0]["attempts"]), (&"sent".into(), &1.into()));
    assert_eq!(refused(Method::POST, &again, Value::Null).await, is(409, "NOT_FAILED"));
    let heard = post_office.heard();
    let last = heard.last().unwrap();
    for part in [
        "Subject: [Hanbit] Visits",
        "To: skylark@example.com",
        "Reply-To: info@example.com",
        "Number 1 at ",
        "https://cms.example.com/forms/submissions?form=",
    ] {
        assert!(last.contains(part), "{part} is not in {last}: {heard:?}");
    }
    assert!(!last.contains("Very Private"), "{last}");
    assert!(heard.iter().any(|text| text.contains("Subject: Try Group visits")), "{heard:?}");

    // Servers say who does not exist, and who has to wait.
    submit().await;
    let found = history(json!({ "recipient": "nobody@example.com" })).await;
    let nobody = &found["mails"][0];
    assert_eq!((&nobody["reason"], &nobody["attempts"]), (&"unknownAddress".into(), &1.into()));
    let found = history(json!({ "recipient": "busy@example.com" })).await;
    let busy = &found["mails"][0];
    assert_eq!((&busy["reason"], &busy["attempts"]), (&"noAnswer".into(), &1.into()));
    let failed = done(Method::POST, search, json!({ "status": "failed", "days": 7 })).await;
    let widget = done(Method::GET, "/api/dashboard/widgets/mail.failed-mails", Value::Null).await;
    assert_eq!(widget["number"]["value"].as_f64(), failed["total"].as_f64(), "{widget}");

    // The activity log knows who did it, but neither the password nor a whole address.
    let log = done(Method::GET, "/api/audit-log?pageSize=100", Value::Null).await;
    for record in log["events"].as_array().expect("events") {
        assert!(!record["action"].is_null(), "nobody can look for {record} by what was done");
    }
    let log = log.to_string();
    for event in ["mail.settings_changed", "mail.template_changed", "mail.tested", "mail.sent_again"] {
        assert!(log.contains(event), "{event} is not in {log}");
    }
    for secret in ["top-secret", "harin@example.com", "skylark@example.com"] {
        assert!(!log.contains(secret), "{secret} is in the log");
    }

    // The site can have another default language once the templates are finished in it.
    let japanese = json!({ "defaultLocale": "ja" });
    let reason = "DEFAULT_LANGUAGE_INCOMPLETE";
    assert_eq!(refused(Method::PATCH, "/api/site/settings", japanese.clone()).await, is(409, reason));
    let ours = json!({
        "title": "{{form-name}}", "complete": true,
        "fields": { "body": { "html": "<p>{{response-link}}</p>" } },
    });
    done(Method::PUT, "/api/mail/forms-received/translations/ja", ours).await;
    assert_eq!(send(Method::GET, "/api/search?q=visits", &admin, Value::Null).await.1["total"], 0);
}

/// A mail that waits since some seconds ago, as if a form had handed it in.
fn waiting_mail(id: &str, values: &str, seconds: u32) -> String {
    let time = |past: u32| format!("strftime('%Y-%m-%dT%H:%M:%f+00:00', 'now', '-{past} seconds')");
    format!(
        "INSERT INTO mail_messages \
         (id, template, recipient, \"values\", status, attempts, next_attempt_at, created_at) \
         VALUES ('{id}', 'forms-received', '{id}@example.com', '{values}', 'sending', 0, {}, {})",
        time(seconds),
        time(seconds),
    )
}

#[tokio::test]
async fn assembled_system_stores_secrets_encrypted() {
    use reqwest::Method;
    use serde_json::json;

    const PASSWORD_FOR_MAILS: &str = "a-password-for-mails";
    const SIGNING_SECRET: &str = "a-signing-secret-of-32-characters";
    let server = start().await;
    let mut receiver = start_webhook_receiver().await;
    let client = reqwest::Client::new();
    let send = async |server: &Server, method: Method, path: &str, body: Value| {
        let (token, _) = sign_in(&client, server, ADMIN).await;
        let request = client.request(method, server.url(path)).bearer_auth(token).json(&body);
        let response = request.send().await.unwrap();
        (response.status().as_u16(), response.json::<Value>().await.unwrap_or_default())
    };
    let stored = async |server: &Server| {
        let db = Database::connect(server.writable_database_url()).await.unwrap();
        let query = "SELECT password AS secret FROM mail_servers \
                     UNION ALL SELECT secret FROM webhook_endpoints";
        let query = Statement::from_string(DbBackend::Sqlite, query);
        let rows = db.query_all_raw(query).await.unwrap();
        db.close().await.unwrap();
        rows.iter().map(|row| row.try_get("", "secret").unwrap()).collect::<Vec<String>>()
    };
    // A page that is published, and what the webhook gets for it.
    let mut publish = async |server: &Server, slug: &str| {
        let page = json!({ "title": slug, "slug": slug, "fields": { "excerpt": "", "body": "Text", "heroImage": null } });
        let (code, page) = send(server, Method::POST, "/api/content/pages", page).await;
        assert_eq!(code, 200, "{page}");
        let path = format!("/api/content/pages/{}/publish", page["id"].as_str().unwrap());
        assert_eq!(send(server, Method::POST, &path, Value::Null).await.0, 200);
        tokio::time::timeout(Duration::from_secs(5), receiver.captured.recv()).await.ok().flatten()
    };
    let is_signed = |captured: Option<CapturedWebhook>| {
        let captured = captured.expect("the webhook got nothing");
        let expected = format!("sha256={}", webhook_signature(SIGNING_SECRET, &captured.body));
        assert_eq!(captured.headers["x-yeollin-signature"], expected);
    };
    let history = async |server: &Server, id: &str| {
        for _ in 0..60 {
            let request = json!({ "recipient": format!("{id}@example.com") });
            let (_, found) = send(server, Method::POST, "/api/mail/messages/search", request).await;
            if found["mails"][0]["attempts"] == 1 {
                return found["mails"][0].clone();
            }
            tokio::time::sleep(Duration::from_millis(500)).await;
        }
        panic!("the mail to {id} still waits");
    };

    // Nothing in the files of the server has a secret as it is.
    let mail = json!({
        "fromAddress": "no-reply@example.com", "adminUrl": "https://cms.example.com",
        "host": "127.0.0.1", "port": 1, "security": "none",
        "username": "sender", "password": PASSWORD_FOR_MAILS,
    });
    let settings = "/api/mail/settings";
    assert_eq!(send(&server, Method::PATCH, settings, mail).await.0, 200);
    let webhook = json!({
        "name": "Site", "url": receiver.url, "secret": SIGNING_SECRET,
        "eventNames": ["content.published"], "allowPrivateNetworks": true,
    });
    let (code, webhook) = send(&server, Method::POST, "/api/webhooks", webhook).await;
    assert_eq!(code, 200, "{webhook}");
    is_signed(publish(&server, "first").await);
    let secrets = stored(&server).await;
    assert_eq!(secrets.len(), 2);
    assert!(secrets.iter().all(|secret| secret.starts_with("sealed:v1:")), "{secrets:?}");
    for file in std::fs::read_dir(server._workdir.path()).unwrap() {
        let path = file.unwrap().path();
        let Ok(content) = std::fs::read(&path) else { continue };
        for secret in [PASSWORD_FOR_MAILS, SIGNING_SECRET] {
            let found = content.windows(secret.len()).any(|part| part == secret.as_bytes());
            assert!(!found, "{} has a secret", path.display());
        }
    }
    // Everyone may know whether mails go out, to choose who gets one.
    let (code, state) = send(&server, Method::GET, "/api/mail-state", Value::Null).await;
    assert_eq!((code, &state["state"]), (200, &"ready".into()));
    // The same secret again is no change.
    let path = format!("/api/webhooks/{}", webhook["id"].as_str().unwrap());
    let same = json!({ "secret": SIGNING_SECRET });
    assert_eq!(send(&server, Method::PATCH, &path, same).await.0, 200);
    assert_eq!(stored(&server).await, secrets);

    // What an earlier version stored is encrypted with the upgrade and still works. A mail
    // that nobody can read does not hold up the one behind it.
    let server = restart_after(
        server,
        &[
            &format!("UPDATE webhook_endpoints SET secret = '{SIGNING_SECRET}'"),
            &waiting_mail("unreadable", r#"{"no":"list"}"#, 60),
            &waiting_mail("behind", "[]", 30),
        ],
    )
    .await;
    let unreadable = history(&server, "unreadable").await;
    assert_eq!((&unreadable["status"], &unreadable["reason"]), (&"failed".into(), &"failed".into()));
    let behind = history(&server, "behind").await;
    assert_eq!((&behind["status"], &behind["reason"]), (&"sending".into(), &"unreachable".into()));
    let secrets = stored(&server).await;
    assert!(secrets.iter().all(|secret| secret.starts_with("sealed:v1:")), "{secrets:?}");
    is_signed(publish(&server, "second").await);

    // With another key they have to be entered again, and nothing goes out without them.
    let other = [("JWT_SECRET", "fedcba9876543210fedcba9876543210")];
    let server = restart_with(server, &[&waiting_mail("later", "[]", 30)], &other).await;
    let later = history(&server, "later").await;
    assert_eq!((&later["status"], &later["reason"]), (&"failed".into(), &"noPassword".into()));
    let (_, shown) = send(&server, Method::GET, settings, Value::Null).await;
    assert_eq!((&shown["username"], &shown["hasPassword"]), (&"sender".into(), &false.into()));
    let (code, answer) = send(&server, Method::PATCH, settings, json!({ "port": 2 })).await;
    assert_eq!((code, &answer["code"]), (400, &"PASSWORD_REQUIRED".into()));
    let (_, templates) = send(&server, Method::GET, "/api/mail", Value::Null).await;
    assert_eq!((&templates["isSetUp"], &templates["needsPassword"]), (&true.into(), &true.into()));
    let (_, state) = send(&server, Method::GET, "/api/mail-state", Value::Null).await;
    assert_eq!(state["state"], "needsPassword");
    let again = format!("/api/mail/messages/{}/send", later["id"].as_str().unwrap());
    let (code, answer) = send(&server, Method::POST, &again, Value::Null).await;
    assert_eq!((code, &answer["code"]), (409, &"NO_PASSWORD".into()));
    assert!(publish(&server, "third").await.is_none(), "sent without a signature");
    let (_, list) = send(&server, Method::GET, "/api/webhooks", Value::Null).await;
    assert_eq!(list["webhooks"][0]["latestDelivery"]["failure"], "secret_unreadable", "{list}");
    assert_eq!(list["webhooks"][0]["needsSecret"], true);
    // It can be turned off without the secret, but does not forget that it needs one.
    let (code, webhook) = send(&server, Method::PATCH, &path, json!({ "timeoutSeconds": 3 })).await;
    assert_eq!((code, &webhook["needsSecret"]), (200, &true.into()));

    let again = json!({ "password": PASSWORD_FOR_MAILS });
    let (code, shown) = send(&server, Method::PATCH, settings, again).await;
    assert_eq!((code, &shown["hasPassword"]), (200, &true.into()));
    let again = json!({ "secret": SIGNING_SECRET });
    let (code, webhook) = send(&server, Method::PATCH, &path, again).await;
    assert_eq!((code, &webhook["needsSecret"]), (200, &false.into()));
    let (_, found) = send(&server, Method::POST, "/api/mail/messages/search", json!({})).await;
    assert_eq!(found["needsPassword"], false);
    is_signed(publish(&server, "fourth").await);
}

/// Someone joins on the site, forgets the password, and leaves.
#[tokio::test]
async fn assembled_system_has_members() {
    use reqwest::Method;
    use serde_json::json;

    let server = start().await;
    let post_office = MailServer::start().await;
    let client = reqwest::Client::new();
    let (admin, _) = sign_in(&client, &server, ADMIN).await;
    let send = async |method: Method, path: &str, token: &str, body: Value| {
        let mut request = client.request(method, server.url(path)).json(&body);
        if !token.is_empty() {
            request = request.bearer_auth(token);
        }
        let response = request.send().await.unwrap();
        (response.status().as_u16(), response.json::<Value>().await.unwrap_or_default())
    };
    let site = async |path: &str, token: &str, body: Value| {
        send(Method::POST, &format!("/api/members/public{path}"), token, body).await
    };
    let me = async |token: &str| send(Method::GET, "/api/members/public/me", token, Value::Null).await;
    let someone = |username: &str, email: &str| {
        json!({
            "username": username, "name": "김하늘", "email": email, "phone": "010-1234-5678",
            "password": "blue-door 27", "isFourteenOrOlder": true, "locale": "en",
        })
    };

    // Nobody can join before the site has a page for people who forget their password.
    let sky = someone("Sky1004", "Sky@example.com");
    let (code, answer) = site("/join", "", sky.clone()).await;
    assert_eq!((code, &answer["code"]), (403, &"SIGN_UP_OFF".into()));
    let settings = "/api/members/settings";
    let on = |url: &str| json!({ "passwordSignUp": true, "resetUrl": url });
    let (code, answer) = send(Method::PATCH, settings, &admin, on("")).await;
    assert_eq!((code, &answer["code"]), (400, &"RESET_URL_MISSING".into()));
    let page = "https://www.example.com/reset";
    assert_eq!(send(Method::PATCH, settings, &admin, on(page)).await.0, 200);

    // Everything that is wrong comes at once.
    let wrong = json!({ "username": "하늘", "name": " ", "email": "sky", "password": "1234567890" });
    let (code, answer) = site("/join", "", wrong).await;
    assert_eq!((code, &answer["code"]), (400, &"INVALID_FIELDS".into()));
    let problems = json!({
        "username": "format", "name": "missing", "email": "format", "password": "obvious",
        "isFourteenOrOlder": "missing",
    });
    assert_eq!(answer["problems"], problems);

    let (code, joined) = site("/join", "", sky).await;
    assert_eq!(code, 200, "{joined}");
    // The page stays as long as someone needs it, also if nobody else can join.
    let off = json!({ "passwordSignUp": false, "resetUrl": "" });
    assert_eq!(send(Method::PATCH, settings, &admin, off).await.1["code"], "RESET_URL_IN_USE");
    let first = joined["token"].as_str().unwrap().to_string();
    let (code, shown) = me(&first).await;
    assert_eq!((code, &shown["username"], &shown["kind"]), (200, &"sky1004".into(), &"general".into()));
    assert_eq!((&shown["email"], &shown["phone"]), (&"Sky@example.com".into(), &"01012345678".into()));
    assert!(!shown.to_string().contains("argon2"));
    // A member is no administrator, and the other way around.
    assert_eq!(send(Method::GET, settings, &first, Value::Null).await.0, 401);
    assert_eq!(me(&admin).await.0, 401);
    let (code, answer) = site("/join", "", someone("sky1004", "sky@EXAMPLE.com")).await;
    assert_eq!((code, &answer["problems"]), (400, &json!({ "username": "taken", "email": "taken" })));

    // Five wrong passwords stop the member for a while, but not a link in a mail.
    let enter = |password: &str| json!({ "username": "SKY1004", "password": password });
    assert_eq!(site("/sign-in", "", enter("blue-door 27")).await.0, 200);
    for attempt in 1..=5 {
        let (code, answer) = site("/sign-in", "", enter("wrong")).await;
        let expected = if attempt < 5 { (401, "WRONG_PASSWORD") } else { (429, "LOCKED") };
        assert_eq!((code, answer["code"].as_str().unwrap()), expected, "attempt {attempt}");
    }
    let (code, answer) = site("/sign-in", "", enter("blue-door 27")).await;
    assert_eq!((code, &answer["lockMinutes"]), (429, &5.into()));
    let nobody = json!({ "username": "nobody", "password": "wrong" });
    assert_eq!(site("/sign-in", "", nobody).await.1["code"], "WRONG_PASSWORD");

    let ours = json!({
        "fromAddress": "no-reply@example.com", "adminUrl": "https://cms.example.com/",
        "host": "127.0.0.1", "port": post_office.port, "security": "none",
    });
    assert_eq!(send(Method::PATCH, "/api/mail/settings", &admin, ours).await.0, 200);
    let unknown = site("/forgot", "", json!({ "email": "stranger@example.com" })).await;
    for _ in 0..4 {
        let known = site("/forgot", "", json!({ "email": "sky@example.com", "locale": "en" })).await;
        assert_eq!(known, unknown, "nobody learns who is a member");
    }
    let links = || {
        let text = post_office.heard().join("\n").replace("=\n", "").replace("=3D", "=");
        let found = text.split("https://www.example.com/reset?token=").skip(1);
        let mut found: Vec<String> = found.map(|rest| rest.chars().take(64).collect()).collect();
        found.sort();
        found.dedup();
        found
    };
    for _ in 0..150 {
        if links().len() >= 3 {
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(200)).await;
    }
    let sent = links();
    assert_eq!(sent.len(), 3, "three an hour: {:?}", post_office.heard());
    let again = |token: &str, password: &str| json!({ "token": token, "password": password });
    let (code, answer) = site("/reset", "", again(&sent[0], "sky1004")).await;
    assert_eq!((code, &answer["problems"]["password"]), (400, &"tooShort".into()));
    assert_eq!(site("/reset", "", again(&sent[0], "green-door 28")).await.0, 200);
    for link in &sent {
        let (code, answer) = site("/reset", "", again(link, "green-door 29")).await;
        assert_eq!((code, &answer["code"]), (400, &"RESET_OVER".into()), "every link is over");
    }
    assert_eq!(me(&first).await.0, 401, "every session has ended");
    let (code, back) = site("/sign-in", "", enter("green-door 28")).await;
    assert_eq!(code, 200, "the lock is gone: {back}");
    let token = back["token"].as_str().unwrap();

    // The address changes, but only to one that nobody has, and with the password.
    let (code, other) = site("/join", "", someone("cloud", "cloud@example.com")).await;
    assert_eq!(code, 200, "{other}");
    let change = |email: &str, password: &str| json!({ "email": email, "password": password });
    // A link that went to the address before is over then.
    assert_eq!(site("/forgot", "", json!({ "email": "cloud@example.com" })).await.0, 200);
    let mut to_cloud = None;
    for _ in 0..150 {
        to_cloud = links().into_iter().find(|link| !sent.contains(link));
        if to_cloud.is_some() {
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(200)).await;
    }
    let to_cloud = to_cloud.expect("a link for the other member");
    let mails = async |address: &str| {
        let search = json!({ "recipient": address });
        send(Method::POST, "/api/mail/messages/search", &admin, search).await.1["total"].clone()
    };
    let their = other["token"].as_str().unwrap();
    assert_eq!(site("/email", their, change("rain@example.com", "blue-door 27")).await.0, 200);
    assert_eq!(site("/reset", "", again(&to_cloud, "green-door 28")).await.1["code"], "RESET_OVER");
    assert_eq!(site("/email", their, change("cloud@example.com", "blue-door 27")).await.0, 200);
    assert_eq!((mails("sky@example.com").await, mails("cloud@example.com").await), (3.into(), 1.into()));
    let (_, answer) = site("/email", token, change("Cloud@example.com", "green-door 28")).await;
    assert_eq!(answer["problems"]["email"], "taken");
    assert_eq!(site("/email", token, change("new@example.com", "wrong")).await.0, 401);
    let (code, answer) = site("/email", token, change("new@example.com", "green-door 28")).await;
    assert_eq!((code, &answer["email"]), (200, &"new@example.com".into()));
    let (code, answer) = send(Method::PATCH, settings, &admin, json!({ "usernames": "email" })).await;
    assert_eq!((code, &answer["code"]), (400, &"HAS_MEMBERS".into()));

    // Someone who leaves is gone at once. The address is free, but the username is not.
    assert_eq!(site("/leave", token, json!({ "password": "wrong" })).await.0, 401);
    assert_eq!(site("/leave", token, json!({ "password": "green-door 28" })).await.0, 200);
    assert_eq!(me(token).await.0, 401);
    assert_eq!(site("/sign-in", "", enter("green-door 28")).await.1["code"], "WRONG_PASSWORD");
    // The history of mails has nothing left of the person, whose address was another one then.
    assert_eq!((mails("sky@example.com").await, mails("cloud@example.com").await), (0.into(), 1.into()));
    let (_, answer) = site("/join", "", someone("sky1004", "new@example.com")).await;
    assert_eq!(answer["problems"], json!({ "username": "taken" }));
    assert_eq!(site("/join", "", someone("sky1005", "new@example.com")).await.0, 200);
    assert_eq!(me(other["token"].as_str().unwrap()).await.0, 200, "others stay");
}

/// Members agree to policies when they join, and again after one has changed.
#[tokio::test]
async fn assembled_system_asks_members_to_agree() {
    use reqwest::Method;
    use serde_json::json;

    let server = start().await;
    let client = reqwest::Client::new();
    let (admin, _) = sign_in(&client, &server, ADMIN).await;
    add_user(&client, &server, &admin, "helper").await;
    let (helper, _) = sign_in(&client, &server, "helper").await;
    let send = async |method: Method, path: &str, token: &str, body: Value| {
        let mut request = client.request(method, server.url(path)).json(&body);
        if !token.is_empty() {
            request = request.bearer_auth(token);
        }
        let response = request.send().await.unwrap();
        (response.status().as_u16(), response.json::<Value>().await.unwrap_or_default())
    };
    let done = async |method: Method, path: &str, body: Value| {
        let (code, answer) = send(method, path, &admin, body).await;
        assert_eq!(code, 200, "{path}: {answer}");
        answer
    };
    let refused = async |method: Method, path: &str, body: Value| {
        let (code, answer) = send(method, path, &admin, body).await;
        (code, answer["code"].as_str().unwrap_or_default().to_string())
    };
    let asked = async || {
        let (_, answer) = send(Method::GET, "/api/members/public", "", Value::Null).await;
        answer["documents"].clone()
    };
    let agrees = |slug: &str, version: i32, agreed: bool| {
        json!({ "slug": slug, "version": version, "agreed": agreed })
    };
    let settings = json!({ "passwordSignUp": true, "resetUrl": "https://www.example.com/reset" });
    done(Method::PATCH, "/api/members/settings", settings).await;

    // The terms need an answer from the beginning. Anything else is up to administrators.
    let policies = "/api/policies";
    let add = async |slug: &str| {
        let kind = json!({ "names": { "ko": slug }, "slug": slug });
        done(Method::POST, policies, kind).await["id"].as_str().unwrap().to_string()
    };
    let news = add("news").await;
    let documents = "/api/members/documents";
    let at = |id: &str| format!("{documents}/{id}");
    assert_eq!(send(Method::GET, documents, &helper, Value::Null).await.0, 403);
    let list = done(Method::GET, documents, Value::Null).await;
    let first = list["documents"].as_array().unwrap().iter();
    let first: Vec<_> = first.map(|own| own["asks"].as_str().unwrap()).collect();
    assert_eq!(first, ["required", "nothing", "nothing"]);
    assert_eq!(list["members"], 0);
    let terms = list["documents"][0]["kindId"].as_str().unwrap();
    let privacy = list["documents"][1]["kindId"].as_str().unwrap();
    let optional = json!({ "asks": "optional" });
    assert_eq!(send(Method::PATCH, &at(&news), &helper, optional.clone()).await.0, 403);
    assert_eq!(done(Method::PATCH, &at(&news), optional).await["asks"], "optional");
    assert_eq!(refused(Method::PATCH, &at("nothing"), json!({})).await, (404, "UNKNOWN_KIND".into()));

    // Nobody is asked before there is something to read.
    assert_eq!(asked().await, json!([]));
    let versions = "/api/policies/versions";
    let draft = async |kind: &str| {
        let fields = json!({ "body": { "html": "<p>내용</p>" } });
        let version = json!({ "kindId": kind, "fields": fields });
        done(Method::POST, versions, version).await["id"].as_str().unwrap().to_string()
    };
    let begin = async |version: &str, day: &str| {
        done(Method::PUT, &format!("{versions}/{version}"), json!({ "effectiveOn": day })).await
    };
    for kind in [terms, privacy, &news] {
        begin(&draft(kind).await, "2020-01-01").await;
    }
    let questions = asked().await;
    let questions: Vec<_> = questions
        .as_array()
        .unwrap()
        .iter()
        .map(|own| (own["slug"].as_str().unwrap(), own["required"] == true, own["version"].clone()))
        .collect();
    assert_eq!(questions, [("terms", true, 1.into()), ("news", false, 1.into())]);

    let join = async |email: &str, consents: Value| {
        let person = json!({
            "username": email.split('@').next(), "name": "김하늘", "email": email,
            "password": "blue-door 27", "isFourteenOrOlder": true, "consents": consents,
        });
        send(Method::POST, "/api/members/public/join", "", person).await
    };
    for (consents, reason) in [
        (Value::Null, "missing"),
        (json!([agrees("news", 1, true)]), "missing"),
        (json!([agrees("terms", 1, false)]), "missing"),
        (json!([agrees("terms", 2, true)]), "outdated"),
        (json!([agrees("terms", 1, true), agrees("privacy", 1, true)]), "outdated"),
    ] {
        let (code, answer) = join("cloud@example.com", consents.clone()).await;
        assert_eq!((code, &answer["problems"]), (400, &json!({ "consents": reason })), "{consents}");
    }
    let both = json!([agrees("terms", 1, true), agrees("news", 1, false)]);
    let (code, joined) = join("cloud@example.com", both).await;
    assert_eq!(code, 200, "{joined}");
    let token = joined["token"].as_str().unwrap();
    let said = |member: &Value| {
        let consents = member["consents"].as_array().unwrap().iter();
        consents
            .map(|own| format!("{} {} {}", own["slug"], own["version"], own["decision"]).replace('"', ""))
            .collect::<Vec<_>>()
    };
    let waits = |answer: &Value| {
        let documents = answer["pending"]["documents"].as_array().unwrap().iter();
        documents
            .map(|own| format!("{} {}", own["slug"], own["version"]).replace('"', ""))
            .collect::<Vec<_>>()
    };
    let nothing: Vec<String> = vec![];
    let (_, member) = send(Method::GET, "/api/members/public/me", token, Value::Null).await;
    assert_eq!((said(&member), waits(&member)), (vec!["terms 1 agreed".into(), "news 1 refused".into()], nothing.clone()));
    assert_eq!(member["pending"]["age"], false);

    // From now on it stays what they have said yes or no to.
    let list = done(Method::GET, documents, Value::Null).await;
    let counts: Vec<_> = list["documents"]
        .as_array()
        .unwrap()
        .iter()
        .map(|own| (own["locked"] == true, own["withoutConsent"].clone()))
        .collect();
    assert_eq!(list["members"], 1);
    assert_eq!(counts, [(true, 0.into()), (false, 1.into()), (true, 1.into())]);
    let free = json!({ "asks": "nothing" });
    assert_eq!(refused(Method::PATCH, &at(terms), free).await, (409, "HAS_ANSWERS".into()));

    // What someone agreed to freely can be taken back, unlike the terms.
    let answer = async |consents: Value| {
        let body = json!({ "consents": consents });
        send(Method::POST, "/api/members/public/consents", token, body).await
    };
    assert_eq!(said(&answer(json!([agrees("news", 1, true)])).await.1)[1], "news 1 agreed");
    assert_eq!(said(&answer(json!([agrees("news", 1, false)])).await.1)[1], "news 1 withdrawn");
    let (code, problem) = answer(json!([agrees("terms", 1, false)])).await;
    assert_eq!((code, &problem["problems"]["consents"]), (400, &"missing".into()));

    // Only a typo: whoever has agreed is not asked again.
    let enter = async || {
        let person = json!({ "username": "cloud", "password": "blue-door 27" });
        send(Method::POST, "/api/members/public/sign-in", "", person).await.1
    };
    let version = |id: &str| format!("{documents}/versions/{id}");
    let quietly = json!({ "asksAgain": false });
    let second = draft(terms).await;
    assert_eq!(done(Method::GET, &version(&second), Value::Null).await["asksAgain"], true);
    assert_eq!(done(Method::PATCH, &version(&second), quietly.clone()).await["asksAgain"], false);
    begin(&second, "2021-01-01").await;
    assert_eq!(waits(&enter().await), nothing);
    let again = json!({ "asksAgain": true });
    let late = refused(Method::PATCH, &version(&second), again).await;
    assert_eq!(late, (409, "ALREADY_STARTED".into()));
    assert_eq!(refused(Method::GET, &version("nothing"), Value::Null).await, (404, "UNKNOWN_VERSION".into()));

    // The next version gets the number of one that was deleted, but not what was said of it.
    let deleted = draft(terms).await;
    done(Method::PATCH, &version(&deleted), quietly).await;
    done(Method::DELETE, &format!("{versions}/{deleted}"), Value::Null).await;
    let third = draft(terms).await;
    assert_eq!(done(Method::GET, &version(&third), Value::Null).await["asksAgain"], true);
    begin(&third, "2022-01-01").await;
    assert_eq!(waits(&enter().await), ["terms 3"]);
    // Taking something back does not have to wait for that.
    let (code, member) = answer(json!([agrees("news", 1, false)])).await;
    assert_eq!((code, waits(&member)), (200, vec!["terms 3".into()]));
    assert_eq!(answer(json!([agrees("terms", 2, true)])).await.1["problems"]["consents"], "outdated");
    let (_, member) = answer(json!([agrees("terms", 3, true)])).await;
    assert_eq!((&said(&member)[0], waits(&member)), (&"terms 3 agreed".into(), nothing));

    // A policy that is new asks everyone who is a member already.
    let rules = add("rules").await;
    let asks = done(Method::PATCH, &at(&rules), json!({ "asks": "required" })).await;
    assert_eq!((&asks["inForce"], &asks["withoutConsent"]), (&false.into(), &1.into()));
    begin(&draft(&rules).await, "2023-01-01").await;
    assert_eq!(waits(&enter().await), ["rules 1"]);
}

/// Administrators find members, look at them, keep them out for a while, and let them go.
#[tokio::test]
async fn assembled_system_lets_administrators_look_after_members() {
    use reqwest::Method;
    use serde_json::json;

    let server = start().await;
    let client = reqwest::Client::new();
    let (admin, _) = sign_in(&client, &server, ADMIN).await;
    add_user(&client, &server, &admin, "helper").await;
    let (helper, _) = sign_in(&client, &server, "helper").await;
    let send = async |method: Method, path: &str, token: &str, body: Value| {
        let mut request = client.request(method, server.url(path)).json(&body);
        if !token.is_empty() {
            request = request.bearer_auth(token);
        }
        let response = request.send().await.unwrap();
        (response.status().as_u16(), response.json::<Value>().await.unwrap_or_default())
    };
    let post = async |path: &str, token: &str, body: Value| {
        send(Method::POST, &format!("/api/members{path}"), token, body).await
    };
    let settings = "/api/members/settings";
    let on = json!({ "passwordSignUp": true, "resetUrl": "https://www.example.com/reset" });
    assert_eq!(send(Method::PATCH, settings, &admin, on).await.0, 200);
    let join = async |username: &str, name: &str, phone: &str| {
        let person = json!({
            "username": username, "name": name, "email": format!("{username}@example.com"),
            "phone": phone, "password": "blue-door 27", "isFourteenOrOlder": true,
        });
        post("/public/join", "", person).await
    };
    let mut tokens = vec![];
    for (username, name, phone) in
        [("sky1", "김하늘", "010-1234-5678"), ("rain", "이비", ""), ("snow", "남궁눈", "010-1111-2222")]
    {
        let (code, joined) = join(username, name, phone).await;
        assert_eq!(code, 200, "{joined}");
        tokens.push(joined["token"].as_str().unwrap().to_string());
    }

    // The list hides what it takes to know someone, until an administrator wants to see it.
    let search = async |token: &str, conditions: Value| {
        let (code, found) = post("/accounts/search", token, json!({ "conditions": conditions })).await;
        assert_eq!(code, 200, "{found}");
        found
    };
    let names = |found: &Value| {
        let members = found["members"].as_array().unwrap().iter();
        let mut names: Vec<_> = members.map(|own| own["name"].as_str().unwrap().to_string()).collect();
        names.sort();
        names
    };
    assert_eq!(post("/accounts/search", "", json!({})).await.0, 401);
    assert_eq!(post("/accounts/search", &tokens[0], json!({})).await.0, 401, "no administrator");
    let found = search(&helper, json!({})).await;
    assert_eq!((names(&found), &found["total"]), (vec!["김*늘".into(), "남*눈".into(), "이*".into()], &3.into()));
    let found = search(&helper, json!({ "search": "5678" })).await;
    let sky = &found["members"][0];
    assert_eq!((&found["total"], &sky["email"], &sky["phone"]), (&1.into(), &"sk***@example.com".into(), &"010-****-5678".into()));
    assert_eq!((&sky["username"], &sky["status"], &sky["password"]), (&"sky1".into(), &"active".into(), &true.into()));
    assert_eq!((&found["kinds"][0]["slug"], &found["services"]), (&"general".into(), &false.into()));
    let sky = sky["id"].as_str().unwrap().to_string();
    let id_of = async |name: &str| {
        search(&helper, json!({ "search": name })).await["members"][0]["id"].as_str().unwrap().to_string()
    };
    let (rain, snow) = (id_of("이비").await, id_of("snow").await);
    let unmasked = json!({ "maskList": false });
    assert_eq!(send(Method::PATCH, settings, &admin, unmasked).await.0, 200);
    assert_eq!(names(&search(&helper, json!({ "search": "RAIN@" })).await), ["이비"]);

    // Whoever opens a member is on record, but the record does not say who the member is.
    let open = async |token: &str, id: &str| {
        send(Method::GET, &format!("/api/members/accounts/{id}"), token, Value::Null).await
    };
    let (code, detail) = open(&helper, &sky).await;
    assert_eq!((code, &detail["member"]["email"]), (200, &"sky1@example.com".into()));
    assert_eq!((&detail["leaving"], &detail["kinds"]), (&Value::Null, &found["kinds"]));
    assert_eq!((detail["ageCheckedAt"].is_string(), &detail["registered"]), (true, &false.into()));
    let now = json!({ "eraseOn": null, "barredUntil": null });
    assert_eq!(open(&admin, &sky).await.1["leaving"], now);
    assert_eq!(open(&helper, "nobody").await.0, 404);
    let logged = async |name: &str| {
        let path = format!("/api/audit-log?eventName={name}");
        send(Method::GET, &path, &admin, Value::Null).await.1["events"].clone()
    };
    let views = logged("members.viewed").await;
    assert_eq!(views.as_array().unwrap().len(), 2);
    assert_eq!((&views[1]["actor"], &views[1]["payload"]["memberId"]), (&"helper".into(), &sky.as_str().into()));
    assert!(!views.to_string().contains("sky1") && !views.to_string().contains("하늘"));

    // Being kept out ends every session at once. The person hears why when signing in.
    let (code, answer) = post("/restrictions", &helper, json!({ "ids": [sky], "until": "2020-01-01" })).await;
    assert_eq!((code, &answer["problems"]), (400, &json!({ "reason": "missing", "until": "past" })));
    let (_, answer) = post("/restrictions", &helper, json!({ "ids": [sky], "reason": "광고" })).await;
    assert_eq!(answer["problems"], json!({ "until": "missing" }));
    let some = json!({ "ids": [sky, rain], "reason": "광고", "until": "2999-01-31" });
    let (_, answer) = post("/restrictions", &helper, some).await;
    assert_eq!(answer, json!({ "restricted": 2, "skipped": 0 }));
    let more = json!({ "ids": [sky, snow, "nobody"], "reason": "비방", "endless": true });
    let (_, answer) = post("/restrictions", &helper, more).await;
    assert_eq!(answer, json!({ "restricted": 1, "skipped": 2 }));
    assert_eq!(send(Method::GET, "/api/members/public/me", &tokens[0], Value::Null).await.0, 401);
    let enter = async |username: &str| {
        post("/public/sign-in", "", json!({ "username": username, "password": "blue-door 27" })).await.1
    };
    let refused = enter("sky1").await;
    let notice = json!({ "reason": "광고", "until": "2999-01-31" });
    assert_eq!((&refused["token"], &refused["restriction"]), (&Value::Null, &notice));
    assert_eq!(search(&helper, json!({ "status": "restricted" })).await["total"], 3);
    assert_eq!(search(&helper, json!({ "status": "active" })).await["total"], 0);
    let (_, detail) = open(&helper, &sky).await;
    let restriction = &detail["restrictions"][0];
    assert_eq!((&restriction["status"], &restriction["until"]), (&"current".into(), &"2999-01-31".into()));
    let lift = json!({ "memberId": sky });
    assert_eq!(post("/restrictions/lift", &helper, lift.clone()).await.0, 200);
    assert_eq!(post("/restrictions/lift", &helper, lift).await.1["code"], "NOT_RESTRICTED");
    let before = send(Method::GET, "/api/members/public/me", &tokens[0], Value::Null).await.0;
    assert_eq!(before, 401, "a session from before does not come back");
    assert!(enter("sky1").await["token"].is_string());
    let (_, detail) = open(&helper, &sky).await;
    let restriction = &detail["restrictions"][0];
    assert_eq!((&restriction["status"], &restriction["liftedBy"]), (&"lifted".into(), &"helper".into()));

    // Everyone reads a note, and only its author changes it.
    let (_, answer) = post("/notes", &helper, json!({ "memberId": sky, "text": " " })).await;
    assert_eq!(answer["problems"], json!({ "text": "missing" }));
    let (code, note) = post("/notes", &helper, json!({ "memberId": sky, "text": "전화함" })).await;
    assert_eq!((code, &note["author"], &note["editedAt"]), (200, &"helper".into(), &Value::Null));
    let note = format!("/api/members/notes/{}", note["id"]);
    let other = json!({ "text": "메일 보냄" });
    assert_eq!(send(Method::PATCH, &note, &admin, other.clone()).await.1["code"], "NOT_YOURS");
    assert_eq!(send(Method::DELETE, &note, &admin, Value::Null).await.1["code"], "NOT_YOURS");
    let (_, changed) = send(Method::PATCH, &note, &helper, other).await;
    assert_eq!((&changed["text"], changed["editedAt"].is_string()), (&"메일 보냄".into(), true));
    assert_eq!(open(&admin, &sky).await.1["notes"][0]["text"], "메일 보냄");
    assert_eq!(send(Method::DELETE, &note, &helper, Value::Null).await.0, 200);
    assert_eq!(open(&admin, &sky).await.1["notes"], json!([]));

    // Files have everything, once the reason is on record. The text of a search is not.
    assert_ne!(post("/accounts/export", &helper, json!({})).await.0, 200);
    let conditions = json!({ "search": "sky1", "login": "password", "kindId": found["kinds"][0]["id"] });
    let export = json!({ "conditions": conditions, "reason": "work" });
    let (code, file) = post("/accounts/export", &helper, export).await;
    assert_eq!((code, &file["members"][0]["phone"]), (200, &"01012345678".into()));
    let exports = logged("members.exported").await;
    let payload = &exports[0]["payload"];
    assert_eq!((&payload["searched"], &payload["count"]), (&true.into(), &1.into()));
    assert_eq!((&payload["login"], &payload["kind"]), (&"password".into(), &"일반".into()));
    assert!(!exports.to_string().contains("sky1"));

    // A kind that someone is of stays, and so does what sites know it by.
    let kinds = "/api/members/kinds";
    assert_eq!(send(Method::GET, kinds, &helper, Value::Null).await.0, 403);
    let general = found["kinds"][0]["id"].as_str().unwrap();
    let group = json!({ "slug": "group", "name": "기관" });
    let both = json!({ "kinds": [{ "id": general, "name": "개인", "slug": "people" }, group] });
    let (code, saved) = send(Method::PUT, kinds, &admin, both).await;
    assert_eq!(code, 200, "{saved}");
    let first = &saved["kinds"][0];
    assert_eq!((&first["name"], &first["slug"], &first["isDefault"]), (&"개인".into(), &"general".into(), &true.into()));
    assert_eq!((&first["members"], &saved["kinds"][1]["inUse"]), (&3.into(), &false.into()));
    let group = saved["kinds"][1]["id"].as_str().unwrap();
    let change = json!({ "ids": [sky, rain, "nobody"], "kindId": group });
    assert_eq!(post("/kinds/members", &helper, change).await.1, json!({ "changed": 2, "skipped": 1 }));
    assert_eq!(logged("members.kind_changed").await[0]["payload"]["changes"][0]["after"], "기관");
    let kinds_of = open(&helper, &sky).await.1["kinds"].as_array().unwrap().len();
    assert_eq!(kinds_of, 2);
    let (_, me) = send(Method::GET, "/api/members/public/me", enter("sky1").await["token"].as_str().unwrap(), Value::Null).await;
    assert_eq!(me["kind"], "group");
    let without = json!({ "kinds": [], "deleted": [group] });
    assert_eq!(send(Method::PUT, kinds, &admin, without).await.1["code"], "KIND_IN_USE");
    let swapped = json!({
        "kinds": [{ "id": group, "name": "개인" }, { "id": general, "name": "기관" }], "ordered": true,
    });
    let (code, saved) = send(Method::PUT, kinds, &admin, swapped).await;
    assert_eq!((code, &saved["kinds"][0]["name"], &saved["kinds"][1]["isDefault"]), (200, &"개인".into(), &true.into()));
    // Whoever only adds one does not bring back old names or an old order.
    let more = json!({ "kinds": [{ "id": general }, { "id": group }, { "slug": "teacher", "name": "교원" }] });
    let (_, saved) = send(Method::PUT, kinds, &admin, more).await;
    let own: Vec<_> = saved["kinds"].as_array().unwrap().iter().map(|own| own["name"].as_str().unwrap()).collect();
    assert_eq!(own, ["개인", "기관", "교원"]);
    let same = json!({ "kinds": [{ "slug": "other", "name": "기관" }] });
    let (_, answer) = send(Method::PUT, kinds, &admin, same).await;
    assert_eq!(answer["code"], "INVALID_FIELDS");

    // Only administrators end a membership, as nobody can take that back.
    let leave = async |token: &str, id: &str, reason: &str| {
        post(&format!("/accounts/{id}/leave"), token, json!({ "reason": reason })).await
    };
    assert_eq!(leave(&helper, &sky, "본인 요청").await.0, 403);
    assert_eq!(leave(&admin, &sky, "").await.1["problems"], json!({ "reason": "missing" }));
    assert_eq!(leave(&admin, &sky, "본인 요청").await, (200, json!({ "eraseOn": null, "stillConnected": [] })));
    assert_eq!(open(&admin, &sky).await.0, 404);
    let ended = logged("members.ended").await;
    assert_eq!(ended[0]["payload"]["reason"], "본인 요청");
    assert_eq!(join("sky2", "김하늘", "").await.0, 200);
    let again = json!({ "username": "sky3", "name": "김하늘", "email": "sky1@example.com", "password": "blue-door 27", "isFourteenOrOlder": true });
    assert_eq!(post("/public/join", "", again).await.0, 200, "the address is free again");

    // Whoever is kept out does not come back by leaving. A year is the longest.
    let barred = open(&admin, &snow).await.1["leaving"]["barredUntil"].clone();
    let until: chrono::NaiveDate = barred.as_str().unwrap().parse().unwrap();
    let days = (until - chrono::Utc::now().date_naive()).num_days();
    assert!((363..=366).contains(&days), "{days}");
    assert_eq!(leave(&admin, &snow, "본인 요청").await.0, 200);
    let again = json!({ "username": "snow2", "name": "남궁눈", "email": "snow@example.com", "password": "blue-door 27", "isFourteenOrOlder": true });
    assert_eq!(post("/public/join", "", again).await.1["problems"], json!({ "email": "taken" }));
}

/// An administrator registers people from a file, all of them or nobody.
#[tokio::test]
async fn assembled_system_registers_members_from_a_file() {
    use reqwest::Method;
    use serde_json::json;

    let server = start().await;
    let client = reqwest::Client::new();
    let (admin, _) = sign_in(&client, &server, ADMIN).await;
    add_user(&client, &server, &admin, "helper").await;
    let (helper, _) = sign_in(&client, &server, "helper").await;
    let send = async |method: Method, path: &str, token: &str, body: Value| {
        let mut request = client.request(method, server.url(path)).json(&body);
        if !token.is_empty() {
            request = request.bearer_auth(token);
        }
        let response = request.send().await.unwrap();
        (response.status().as_u16(), response.json::<Value>().await.unwrap_or_default())
    };
    // Without the page for a password nobody who is registered could ever sign in.
    let imports = "/api/members/imports";
    let one = json!({ "rows": [{ "line": 2, "username": "rain" }] });
    assert_eq!(send(Method::GET, imports, &helper, Value::Null).await.1["hasResetUrl"], false);
    assert_eq!(send(Method::POST, imports, &helper, one).await.1["code"], "RESET_URL_MISSING");
    let on = json!({ "passwordSignUp": true, "resetUrl": "https://www.example.com/reset" });
    assert_eq!(send(Method::PATCH, "/api/members/settings", &admin, on).await.0, 200);
    let join = async |username: &str| {
        let person = json!({
            "username": username, "name": "김하늘", "email": format!("{username}@example.com"),
            "password": "blue-door 27", "isFourteenOrOlder": true,
        });
        send(Method::POST, "/api/members/public/join", "", person).await
    };
    let at = |id: &Value, more: &str| format!("{imports}/{}{more}", id.as_str().unwrap());
    let row = |line: u32, username: &str| {
        let email = format!("{username}@example.com");
        json!({ "line": line, "username": username, "name": "이비", "email": email, "phone": "010-1234-5678" })
    };
    // It answers at once, and tells how far it is when someone asks.
    let checked = async |id: &Value| {
        for _ in 0..300 {
            let (code, found) = send(Method::GET, &at(id, ""), &helper, Value::Null).await;
            assert_eq!(code, 200, "{found}");
            if found["status"] != "checking" {
                assert_eq!(found["checked"], found["total"]);
                return found;
            }
            tokio::time::sleep(std::time::Duration::from_millis(100)).await;
        }
        panic!("the check does not end");
    };
    let upload = async |rows: Value| {
        let (code, begun) = send(Method::POST, imports, &helper, json!({ "rows": rows })).await;
        assert_eq!(code, 200, "{begun}");
        checked(&begun["id"]).await
    };
    let register = async |id: &Value| {
        send(Method::POST, &at(id, "/register"), &helper, Value::Null).await
    };
    let members = async || {
        send(Method::POST, "/api/members/accounts/search", &helper, json!({})).await.1["total"].clone()
    };

    assert_eq!(send(Method::GET, imports, "", Value::Null).await.0, 401);
    let (_, rules) = send(Method::GET, imports, &helper, Value::Null).await;
    assert_eq!((&rules["usernames"], rules["mostRows"].is_u64()), (&"chosen".into(), true));
    let nobody = send(Method::POST, imports, &helper, json!({ "rows": [] })).await;
    assert_eq!(nobody.1["code"], "NOBODY");
    let many: Vec<_> = (0..=rules["mostRows"].as_u64().unwrap()).map(|line| json!({ "line": line })).collect();
    let many = send(Method::POST, imports, &helper, json!({ "rows": many })).await;
    assert_eq!(many.1["code"], "TOO_MANY_ROWS");

    // Rows that are wrong stay out, and the others can be registered.
    assert_eq!(join("sky1004").await.0, 200);
    let found = upload(json!([row(2, "rain"), row(3, "sky1004"), row(4, "snow")])).await;
    assert_eq!((&found["status"], &found["people"]), (&"checked".into(), &2.into()));
    let problems = json!([
        { "line": 3, "field": "username", "problem": "taken", "sameAs": null, "repeats": null },
        { "line": 3, "field": "email", "problem": "taken", "sameAs": null, "repeats": null },
    ]);
    assert_eq!(found["problems"], problems);
    let someone = send(Method::GET, &at(&found["id"], ""), &admin, Value::Null).await;
    assert_eq!(someone.1["code"], "IMPORT_OVER", "it has personal data, so only its owner sees it");
    // Asking twice, also at the same time, registers everyone once.
    let (first, second) = tokio::join!(register(&found["id"]), register(&found["id"]));
    assert_eq!((first.0, second.0), (200, 200), "{first:?} {second:?}");
    let (_, after) = register(&found["id"]).await;
    assert_eq!((&after["status"], &after["people"]), (&"registered".into(), &2.into()));
    assert_eq!(members().await, 3);
    let kept = send(Method::GET, "/api/audit-log?eventName=members.registered", &admin, Value::Null).await.1;
    assert_eq!((&kept["total"], &kept["events"][0]["payload"]["count"]), (&1.into(), &2.into()));

    // Someone joins between the check and the end: nobody is registered before another check.
    let found = upload(json!([row(2, "wind"), row(3, "cloud")])).await;
    assert_eq!(join("wind").await.0, 200, "a file does not use up how many can join");
    assert_eq!(register(&found["id"]).await.1["status"], "outdated");
    assert_eq!(members().await, 4);
    assert_eq!(send(Method::POST, &at(&found["id"], "/check"), &helper, Value::Null).await.0, 200);
    let found = checked(&found["id"]).await;
    assert_eq!((&found["people"], &found["problems"][0]["line"]), (&1.into(), &2.into()));
    assert_eq!(register(&found["id"]).await.1["people"], 1);

    // Closing the window forgets the people.
    let found = upload(json!([row(2, "storm")])).await;
    assert_eq!(send(Method::DELETE, &at(&found["id"], ""), &helper, Value::Null).await.0, 200);
    assert_eq!(register(&found["id"]).await.1["code"], "IMPORT_OVER");
    assert_eq!(members().await, 5);

    // Whoever left while being restricted comes back, and the log tells that there was someone.
    let find = json!({ "conditions": { "search": "cloud" } });
    let (_, cloud) = send(Method::POST, "/api/members/accounts/search", &helper, find).await;
    let cloud = cloud["members"][0]["id"].clone();
    let restrict = json!({ "ids": [cloud], "reason": "광고", "endless": true });
    assert_eq!(send(Method::POST, "/api/members/restrictions", &helper, restrict).await.0, 200);
    let leave = format!("/api/members/accounts/{}/leave", cloud.as_str().unwrap());
    assert_eq!(send(Method::POST, &leave, &admin, json!({ "reason": "본인 요청" })).await.0, 200);
    let again = json!({ "line": 2, "username": "cloud2", "name": "이비", "email": "cloud@example.com" });
    let found = upload(json!([again, row(3, "cloud"), row(4, "storm")])).await;
    assert_eq!((&found["people"], &found["returning"]), (&1.into(), &json!([])));
    let twice = json!({ "line": 2, "field": "email", "problem": "repeated", "sameAs": 3, "repeats": 1 });
    assert_eq!(found["problems"][0], twice);
    let found = upload(json!([again, row(4, "storm")])).await;
    assert_eq!((&found["people"], &found["returning"]), (&2.into(), &json!([2])));
    assert_eq!(register(&found["id"]).await.1["people"], 2);
    let kept = send(Method::GET, "/api/audit-log?eventName=members.registered", &admin, Value::Null).await.1;
    let last = &kept["events"][0]["payload"];
    assert_eq!((&last["count"], &last["returning"]), (&2.into(), &1.into()));
    assert!(!kept.to_string().contains("cloud"));

    // Nobody has a password for them. They choose one with a link, and say their age then.
    let person = json!({ "username": "rain", "password": "blue-door 27" });
    assert_eq!(send(Method::POST, "/api/members/public/sign-in", "", person).await.1["code"], "WRONG_PASSWORD");
    let find = json!({ "conditions": { "search": "rain" } });
    let (_, rain) = send(Method::POST, "/api/members/accounts/search", &helper, find).await;
    assert_eq!((&rain["members"][0]["password"], &rain["members"][0]["signedInAt"]), (&true.into(), &Value::Null));
    let path = format!("/api/members/accounts/{}", rain["members"][0]["id"].as_str().unwrap());
    let (_, rain) = send(Method::GET, &path, &helper, Value::Null).await;
    assert_eq!((&rain["registered"], &rain["ageCheckedAt"]), (&true.into(), &Value::Null));
}
