//! Goes back to a backup with the real binary.
//!
//! Unit tests cover how files change places. This one is about what the site has after it, and
//! what must not come back.

use std::{fs::File, net::TcpListener, path::PathBuf, time::Duration};

use sea_orm::{ConnectionTrait, Database, DatabaseConnection, DbBackend, Statement};
use serde_json::{json, Value};
use tempfile::TempDir;
use tokio::process::{Child, Command};
use yeollin::{Backup, BackupKind, Backups, SiteBackups, RuntimeStorage, Seal};

const PASSWORD: &str = "system-test-password";
const SECRET: &str = "0123456789abcdef0123456789abcdef0123456789abcdef";

struct Site {
    folder: TempDir,
    server: Option<(Child, String)>,
}

impl Site {
    async fn new() -> Self {
        let mut site = Self { folder: TempDir::new().unwrap(), server: None };
        site.start().await;
        site
    }

    async fn start(&mut self) {
        let port = TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port();
        let path = self.folder.path().join("server.log");
        let log = File::options().create(true).append(true).open(path).unwrap();
        let mut child = Command::new(env!("CARGO_BIN_EXE_example-app"))
            .current_dir(self.folder.path())
            .env("PORT", port.to_string())
            .env("JWT_SECRET", SECRET)
            .env("NO_COLOR", "1")
            .env("YEOLLIN_ADMIN_USERNAME", "admin")
            .env("YEOLLIN_ADMIN_PASSWORD", PASSWORD)
            .stdout(log.try_clone().unwrap())
            .stderr(log)
            .kill_on_drop(true)
            .spawn()
            .unwrap();
        let base = format!("http://127.0.0.1:{port}");
        for _ in 0..240 {
            assert!(child.try_wait().unwrap().is_none(), "it stopped: {}", self.log());
            if reqwest::get(format!("{base}/health")).await.is_ok_and(|own| own.status() == 200) {
                self.server = Some((child, base));
                return;
            }
            tokio::time::sleep(Duration::from_millis(125)).await;
        }
        panic!("the server did not become ready: {}", self.log());
    }

    /// As if the power went off.
    async fn stop(&mut self) {
        let (mut child, _) = self.server.take().unwrap();
        child.kill().await.unwrap();
    }

    fn log(&self) -> String {
        std::fs::read_to_string(self.folder.path().join("server.log")).unwrap()
    }

    fn restoring(&self) -> SiteBackups {
        let storage = RuntimeStorage::new(self.folder.path().join("storage"));
        let database = self.folder.path().join("db.sqlite");
        SiteBackups { database, backups: Backups::new(storage, None) }
    }

    async fn database(&self) -> DatabaseConnection {
        let path: PathBuf = self.folder.path().join("db.sqlite");
        Database::connect(format!("sqlite://{}?mode=rw", path.display())).await.unwrap()
    }

    async fn back_up(&self) -> Backup {
        let db = self.database().await;
        let (own, seal) = (self.restoring().backups, Seal::new(SECRET));
        own.make(&db, &seal, BackupKind::Manual).await.unwrap()
    }

    async fn run(&self, sql: &str) {
        self.database().await.execute_unprepared(sql).await.unwrap();
    }

    async fn ask(&self, sql: &str) -> Value {
        let row = Statement::from_string(DbBackend::Sqlite, format!("SELECT json({sql})"));
        let row = self.database().await.query_one_raw(row).await.unwrap().unwrap();
        row.try_get_by_index(0).unwrap()
    }

    async fn send(&self, method: &str, path: &str, token: &str, body: Value) -> (u16, Value) {
        let (_, base) = self.server.as_ref().unwrap();
        let request = reqwest::Client::new()
            .request(method.parse().unwrap(), format!("{base}{path}"))
            .bearer_auth(token)
            .json(&body);
        let response = request.send().await.unwrap();
        (response.status().as_u16(), response.json().await.unwrap_or_default())
    }

    async fn done(&self, method: &str, path: &str, token: &str, body: Value) -> Value {
        let (status, answer) = self.send(method, path, token, body).await;
        assert_eq!(status, 200, "{method} {path}: {answer}");
        answer
    }

    async fn sign_in(&self) -> String {
        let person = json!({ "username": "admin", "password": PASSWORD });
        let tokens = self.done("POST", "/api/auth/login", "", person).await;
        tokens["access_token"].as_str().unwrap().to_string()
    }
}

const PAGE: &str = "/api/content/pages";

fn page(title: &str) -> Value {
    let fields = json!({ "excerpt": "", "body": "본문", "heroImage": null });
    json!({ "title": title, "slug": "about", "fields": fields })
}

/// People and what they have sent. `b` leaves after the backup, and `c` is erased.
const PEOPLE: &str = "
    INSERT INTO members_accounts (id, username, username_key, email, email_key, kind_id, joined_at)
        SELECT value, 'name-' || value, 'name-' || value, value || '@example.com',
            value || '@example.com', (SELECT id FROM members_kinds LIMIT 1), '2026-12-01T00:00:00Z'
        FROM json_each('[\"a\",\"b\",\"c\"]');
    INSERT INTO inquiries_entries (id, number, name, email, title, body, consent, consent_details, state)
        VALUES ('stays', 1, '김하늘', 'a@example.com', '주차', '내용', '', '', 'received'),
            ('goes', 2, '이도윤', 'b@example.com', '환불', '내용', '', '', 'received');
    INSERT INTO webhook_endpoints (id, name, url, secret, event_names, enabled)
        VALUES ('hook', 'hook', 'http://127.0.0.1:9/', '', '[\"content.published\"]', 1);
    INSERT INTO events (id, name, payload, available_at)
        VALUES (1000, 'content.published', '{}', '2099-01-01T00:00:00Z');
    INSERT INTO webhook_deliveries (id, webhook_id, event_id, event_name, status, attempts)
        VALUES ('waits', 'hook', 1000, 'content.published', 'pending', 1);";

#[tokio::test]
async fn what_was_erased_since_the_backup_stays_gone() {
    let mut site = Site::new().await;
    let token = site.sign_in().await;
    let about = site.done("POST", PAGE, &token, page("소개")).await;
    let about = format!("{PAGE}/{}", about["id"].as_str().unwrap());
    let form = json!({
        "name": "문의",
        "fields": [{ "id": "email", "label": "이메일", "kind": "email", "required": true }],
    });
    let form = site.done("POST", "/api/forms", &token, form).await;
    let answer = json!({ "formId": form["id"], "values": { "email": "ada@example.com" } });
    let first = site.done("POST", "/api/forms/submit", "", answer.clone()).await;
    site.done("POST", "/api/forms/submit", "", answer).await;
    site.run(PEOPLE).await;
    let backup = site.back_up().await;

    // Everything goes on, and some of it goes.
    site.done("PUT", &about, &token, page("새 소개")).await;
    let response = format!("/api/forms/submissions/{}", first["submissionId"].as_str().unwrap());
    site.done("DELETE", &response, &token, Value::Null).await;
    site.done("DELETE", "/api/inquiries/goes", &token, Value::Null).await;
    for (id, months) in [("c", 0), ("b", 12)] {
        // Without a period everything goes at once.
        let period = format!(
            "INSERT INTO retention_periods (kind, months) VALUES ('members', {months})
             ON CONFLICT DO UPDATE SET months = {months}"
        );
        site.run(&period).await;
        let leave = format!("/api/members/accounts/{id}/leave");
        site.done("POST", &leave, &token, json!({ "reason": "본인 요청" })).await;
    }

    // The power goes off, so the last erasures are only in the database.
    site.stop().await;
    site.restoring().plan(&backup.id, Some("admin".to_string()), &BTreeMap::new()).await.unwrap();
    site.start().await;

    let (refused, _) = site.send("GET", &about, &token, Value::Null).await;
    assert_eq!(refused, 401, "everyone signs in again");
    let token = site.sign_in().await;
    assert_eq!(site.done("GET", &about, &token, Value::Null).await["title"], "소개");
    let left = "(SELECT json_group_array(id ORDER BY id) FROM inquiries_entries)";
    assert_eq!(site.ask(left).await, json!(["stays"]));
    let left = "(SELECT json_group_array(id) FROM forms_submissions)";
    let responses = site.ask(left).await;
    assert_eq!(responses.as_array().unwrap().len(), 1);
    assert_ne!(responses[0], first["submissionId"]);
    let members = "(SELECT json_group_array(id ORDER BY id) FROM members_accounts
        WHERE left_at IS NULL)";
    assert_eq!(site.ask(members).await, json!(["a"]));
    let kept = "(SELECT json_group_array(id) FROM members_accounts WHERE erase_at IS NOT NULL)";
    assert_eq!(site.ask(kept).await, json!(["b"]), "until the day that it was told");
    let waits = "(SELECT json_array(status, last_error) FROM webhook_deliveries)";
    assert_eq!(site.ask(waits).await, json!(["dead_letter", "restored"]));
    let done = "(SELECT done FROM restores)";
    let expected = ["auth", "forms", "inquiries", "mail", "members", "webhooks"];
    let mut done: Vec<_> =
        site.ask(done).await.as_array().unwrap().iter().map(|own| own.to_string()).collect();
    done.sort();
    assert_eq!(done, expected.map(|name| format!("\"{name}\"")));

    // What was there before is a backup itself, to change one's mind.
    let mut kept = None;
    for _ in 0..80 {
        let all = site.restoring().backups.list().await.unwrap();
        kept = all.into_iter().find(|own| own.kind == BackupKind::BeforeRestore);
        if kept.is_some() {
            break;
        }
        tokio::time::sleep(Duration::from_millis(125)).await;
    }
    let kept = kept.expect("a backup from right before the restore");
    site.stop().await;
    site.restoring().plan(&kept.id, None, &BTreeMap::new()).await.unwrap();
    site.start().await;
    let token = site.sign_in().await;
    assert_eq!(site.done("GET", &about, &token, Value::Null).await["title"], "새 소개");
    assert_eq!(site.ask(members).await, json!(["a"]));
}

/// A plugin that was not there at the restore erases its part once it is.
#[tokio::test]
async fn a_plugin_does_its_part_whenever_it_comes_back() {
    let mut site = Site::new().await;
    let token = site.sign_in().await;
    site.run(PEOPLE).await;
    let backup = site.back_up().await;
    site.done("DELETE", "/api/inquiries/goes", &token, Value::Null).await;
    site.stop().await;
    site.restoring().plan(&backup.id, None, &BTreeMap::new()).await.unwrap();
    site.start().await;
    // As it would be if the application had no inquiries then.
    site.stop().await;
    site.run(
        "UPDATE restores SET done = '[\"auth\",\"forms\",\"mail\",\"members\",\"webhooks\"]';
        INSERT INTO inquiries_entries (id, number, name, email, title, body, consent, consent_details, state)
            VALUES ('goes', 2, '이도윤', 'b@example.com', '환불', '내용', '', '', 'received');",
    )
    .await;
    site.start().await;
    let left = "(SELECT json_group_array(id) FROM inquiries_entries)";
    assert_eq!(site.ask(left).await, json!(["stays"]));
}

#[tokio::test]
async fn a_site_that_does_not_work_with_the_backup_keeps_what_it_has() {
    let mut site = Site::new().await;
    let token = site.sign_in().await;
    let about = site.done("POST", PAGE, &token, page("소개")).await;
    let about = format!("{PAGE}/{}", about["id"].as_str().unwrap());
    let backup = site.back_up().await;
    site.done("PUT", &about, &token, page("새 소개")).await;
    site.stop().await;
    site.restoring().plan(&backup.id, None, &BTreeMap::new()).await.unwrap();
    // Whole, but the plugin cannot work with it.
    let next = site.folder.path().join("db.sqlite.next");
    let next = Database::connect(format!("sqlite://{}?mode=rw", next.display())).await.unwrap();
    next.execute_unprepared("DROP TABLE webhook_deliveries").await.unwrap();
    next.close().await.unwrap();

    site.start().await;
    let token = site.sign_in().await;
    assert_eq!(site.done("GET", &about, &token, Value::Null).await["title"], "새 소개");
    assert!(site.log().contains("goes back to what it had"), "{}", site.log());
    assert_eq!(site.ask("(SELECT json_group_array(id) FROM restores)").await, json!([]));
    site.restoring().backups.check(&backup.id).await.unwrap();
}
