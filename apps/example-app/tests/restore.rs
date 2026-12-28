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
    /// Of the backups, if someone has chosen one.
    disk: Option<PathBuf>,
    secret: &'static str,
}

impl Site {
    async fn new() -> Self {
        Self::with(None).await
    }

    async fn with(disk: Option<PathBuf>) -> Self {
        let mut site = Self { folder: TempDir::new().unwrap(), server: None, disk, secret: SECRET };
        site.start().await;
        site
    }

    /// The server, or one of its commands.
    fn program(&self) -> Command {
        let mut program = Command::new(env!("CARGO_BIN_EXE_example-app"));
        program.current_dir(self.folder.path()).env("JWT_SECRET", self.secret).env("NO_COLOR", "1");
        if let Some(disk) = &self.disk {
            program.env("YEOLLIN_BACKUP_DIR", disk);
        }
        program
    }

    /// Answers what a command says.
    async fn command(&self, arguments: &[&str]) -> Result<String, String> {
        let output = self.program().args(arguments).output().await.unwrap();
        let text = |bytes: &[u8]| String::from_utf8_lossy(bytes).into_owned();
        if output.status.success() { Ok(text(&output.stdout)) } else { Err(text(&output.stderr)) }
    }

    async fn start(&mut self) {
        let port = TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port();
        let path = self.folder.path().join("server.log");
        let log = File::options().create(true).append(true).open(path).unwrap();
        let mut child = self
            .program()
            .env("PORT", port.to_string())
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

    /// What the screen shows once this is so.
    async fn until(&self, token: &str, is_so: impl Fn(&Value) -> bool) -> Value {
        let mut answer = Value::Null;
        for _ in 0..240 {
            answer = self.done("GET", "/api/backup", token, Value::Null).await;
            if is_so(&answer) {
                return answer;
            }
            tokio::time::sleep(Duration::from_millis(125)).await;
        }
        panic!("it never was: {answer}\n{}", self.log());
    }

    /// As if the server had been off since the day before yesterday.
    fn miss_a_night(&self) {
        let path = self.folder.path().join("storage/backup-record.json");
        let text = std::fs::read(&path).unwrap();
        let mut record: Value = serde_json::from_slice(&text).unwrap();
        let before = chrono::Utc::now() - chrono::Duration::days(2);
        record["lookedAt"] = json!(before.to_rfc3339());
        std::fs::write(path, record.to_string()).unwrap();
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
    site.restoring().plan(&backup.id, Some("admin".to_string()), None).await.unwrap();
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
    let expected = ["auth", "backup", "forms", "inquiries", "mail", "members", "webhooks"];
    let mut done: Vec<_> =
        site.ask(done).await.as_array().unwrap().iter().map(|own| own.to_string()).collect();
    done.sort();
    assert_eq!(done, expected.map(|name| format!("\"{name}\"")));

    // What was there before is a backup itself, to change one's mind.
    let mut kept = None;
    for _ in 0..80 {
        let all = site.restoring().backups.list().await.unwrap();
        kept = all.into_iter().find(|own| own.kind == BackupKind::BeforeRestore);
        if kept.is_some() && !site.restoring().has_waiting().await.unwrap() {
            break;
        }
        tokio::time::sleep(Duration::from_millis(125)).await;
    }
    let kept = kept.expect("a backup from right before the restore");
    site.stop().await;
    site.restoring().plan(&kept.id, None, None).await.unwrap();
    site.start().await;
    let token = site.sign_in().await;
    assert_eq!(site.done("GET", &about, &token, Value::Null).await["title"], "새 소개");
    assert_eq!(site.ask(members).await, json!(["a"]));
}

/// Someone changes a password or is restricted after the backup, which ends every sign-in.
#[tokio::test]
async fn nobody_is_signed_in_after_a_restore() {
    const TOKEN: &str = "token-of-a-member";
    const HASH: &str = "21f95fbfd1b05e36082becd6fb598a200634e2df19ec0e31e0c605c9aa7045ef";
    let mut site = Site::new().await;
    site.run(PEOPLE).await;
    let signed_in = format!(
        "INSERT INTO members_sessions (member_id, token_hash, stays, used_at, expires_at)
            VALUES ('a', '{HASH}', 1, '2026-12-01T00:00:00+00:00', '2099-01-01T00:00:00+00:00')"
    );
    site.run(&signed_in).await;
    let me = "/api/members/public/me";
    assert_eq!(site.send("GET", me, TOKEN, Value::Null).await.0, 200);
    let backup = site.back_up().await;
    site.done("POST", "/api/members/public/sign-out", TOKEN, json!({})).await;
    assert_eq!(site.send("GET", me, TOKEN, Value::Null).await.0, 401);

    site.stop().await;
    site.restoring().plan(&backup.id, None, None).await.unwrap();
    site.start().await;
    assert_eq!(site.send("GET", me, TOKEN, Value::Null).await.0, 401);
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
    site.restoring().plan(&backup.id, None, None).await.unwrap();
    site.start().await;
    // As it would be if the application had no inquiries then.
    site.stop().await;
    site.run(
        "UPDATE restores SET done = '[\"auth\",\"backup\",\"forms\",\"mail\",\"members\",\"webhooks\"]';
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
    site.restoring().plan(&backup.id, None, None).await.unwrap();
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

/// As after an upgrade that someone wants to undo. Only the way back is open.
#[tokio::test]
async fn a_server_leaves_the_database_of_a_newer_version_alone() {
    let mut site = Site::new().await;
    let token = site.sign_in().await;
    let about = site.done("POST", PAGE, &token, page("소개")).await;
    let about = format!("{PAGE}/{}", about["id"].as_str().unwrap());
    let before = site.back_up().await;
    site.done("PUT", &about, &token, page("새 소개")).await;
    // A plugin that this application does not have is another matter.
    site.run("CREATE TABLE shop_vespertide_version (version INTEGER PRIMARY KEY);
        INSERT INTO shop_vespertide_version VALUES (9);").await;
    site.stop().await;
    site.start().await;
    site.stop().await;

    let tables = "(SELECT json_group_array(name) FROM sqlite_master
        WHERE name LIKE '%vespertide_version' AND name NOT LIKE 'shop%')";
    let tables = site.ask(tables).await;
    let tables: Vec<_> = tables.as_array().unwrap().iter().map(|own| own.as_str().unwrap()).collect();
    assert!(tables.len() > 10, "{tables:?}");
    for table in &tables {
        site.run(&format!("INSERT INTO {table} (version) SELECT MAX(version) + 1 FROM {table}")).await;
        let refused = site.command(&["auth", "allow-every-address"]).await.unwrap_err();
        assert!(refused.contains(&format!("({table} is at ")), "{table}: {refused}");
        site.run(&format!("DELETE FROM {table} WHERE version = (SELECT MAX(version) FROM {table})")).await;
    }
    site.command(&["auth", "allow-every-address"]).await.unwrap();

    site.run("INSERT INTO auth_vespertide_version (version) VALUES (99)").await;
    let after = site.back_up().await;
    let refused = site.command(&[]).await.unwrap_err();
    for told in ["is at 99 instead of", "Put the newer one back", "`backup restore <ID>`"] {
        assert!(refused.contains(told), "{told}: {refused}");
    }
    let listed = site.command(&["backup", "list"]).await.unwrap();
    assert!(listed.contains(&before.id) && listed.contains(&after.id), "{listed}");
    let refused = site.command(&["backup", "restore", &after.id, "--yes"]).await.unwrap_err();
    assert!(refused.contains("a newer version of the application has made it"), "{refused}");

    let ready = site.command(&["backup", "restore", &before.id, "--yes"]).await.unwrap();
    assert!(ready.contains("Everything is ready"), "{ready}");
    site.start().await;
    let token = site.sign_in().await;
    assert_eq!(site.done("GET", &about, &token, Value::Null).await["title"], "소개");
}

/// All of it as on the screen: the same process goes on with the backup.
#[tokio::test]
async fn an_administrator_goes_back_to_a_backup() {
    let mut site = Site::new().await;
    let token = site.sign_in().await;
    let about = site.done("POST", PAGE, &token, page("소개")).await;
    let about = format!("{PAGE}/{}", about["id"].as_str().unwrap());
    let begun = site.done("POST", "/api/backup", &token, Value::Null).await;
    assert_eq!(begun, json!({ "room": null }));
    let is_made = |own: &Value| own["work"].is_null() && own["backups"][0]["id"].is_string();
    let all = site.until(&token, is_made).await;
    let backup = &all["backups"][0];
    assert_eq!((&backup["kind"], &backup["isDamaged"]), (&json!("manual"), &json!(false)));
    assert_eq!(all["lastSuccessAt"], Value::Null, "only of automatic ones");
    let id = backup["id"].as_str().unwrap();
    let room = site.done("GET", &format!("/api/backup/{id}/room"), &token, Value::Null).await;
    assert!(room["frees"].as_u64().unwrap() > 0);
    site.done("PUT", &about, &token, page("새 소개")).await;

    let check = format!("/api/backup/restores/{id}/check");
    let outlook = site.done("POST", &check, &token, Value::Null).await;
    assert_eq!((&outlook["state"], &outlook["otherKey"]), (&json!("ready"), &json!(false)));
    assert_eq!(outlook["missingPlugins"], json!([]));
    let erased: Vec<_> =
        outlook["staysErased"].as_array().unwrap().iter().map(|own| &own["ko"]).collect();
    assert_eq!(erased, ["탈퇴하거나 파기한 회원", "지운 폼과 폼 응답", "지운 1:1 문의"]);
    assert_eq!(outlook["comesBack"], json!([]));
    let goes_back = outlook["goesBack"][0]["ko"].as_str().unwrap();
    assert!(goes_back.starts_with("회원도 모두 로그아웃되고"), "{goes_back}");

    let process = site.server.as_ref().unwrap().0.id();
    site.done("POST", &format!("/api/backup/restores/{id}"), &token, Value::Null).await;
    // Somewhere on the way nothing answers, and after that everyone is signed out.
    let (_, base) = site.server.as_ref().unwrap();
    let client = reqwest::Client::new();
    let mut last = 0;
    for _ in 0..240 {
        let asked = client.get(format!("{base}/api/backup")).bearer_auth(&token).send().await;
        last = asked.map(|answer| answer.status().as_u16()).unwrap_or_default();
        if last == 401 {
            break;
        }
        assert!([0, 200, 503].contains(&last), "{last}: {}", site.log());
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    assert_eq!(last, 401, "{}", site.log());
    let server = &mut site.server.as_mut().unwrap().0;
    assert!(server.try_wait().unwrap().is_none(), "it never stopped");
    assert_eq!(server.id(), process);
    let state = site.done("GET", "/api/restore", "", Value::Null).await;
    assert_eq!(state, json!({ "restoring": null }));

    let token = site.sign_in().await;
    assert_eq!(site.done("GET", &about, &token, Value::Null).await["title"], "소개");
    // The new one is in the list a moment before the server is done with it.
    let is_kept = |own: &Value| own["work"].is_null() && own["backups"][1].is_object();
    let all = site.until(&token, is_kept).await;
    assert_eq!(all["backups"][0]["kind"], "beforeRestore");
    assert_eq!(all["failedRestore"], Value::Null);
    let noted = "(SELECT json_group_array(json(payload)) FROM events WHERE name = 'backup.restored')";
    let noted = site.ask(noted).await;
    assert_eq!(noted[0]["actor"], "admin");
    assert_eq!(noted.as_array().unwrap().len(), 1);
    assert_eq!(noted[0]["madeAt"].as_str().unwrap()[..19], backup["madeAt"].as_str().unwrap()[..19]);

    site.done("DELETE", &format!("/api/backup/{id}"), &token, Value::Null).await;
    let (status, _) = site.send("POST", &check, &token, Value::Null).await;
    assert_eq!(status, 404);
}

/// Someone takes a backup along to another server.
#[tokio::test]
async fn a_backup_moves_to_another_server() {
    let old = Site::new().await;
    let token = old.sign_in().await;
    old.done("POST", PAGE, &token, page("소개")).await;
    old.done("POST", "/api/backup", &token, Value::Null).await;
    let all = old.until(&token, |own| own["backups"][0]["id"].is_string()).await;
    let id = all["backups"][0]["id"].as_str().unwrap().to_string();
    let ask = format!("/api/backup/downloads/{id}");
    let (status, refused) = old.send("POST", &ask, &token, json!({ "reason": "other" })).await;
    assert_eq!((status, &refused["problems"]["reasonDetail"]), (400, &json!("missing")));
    let link = old.done("POST", &ask, &token, json!({ "reason": "move" })).await;
    let link = link["address"].as_str().unwrap();
    let (_, base) = old.server.as_ref().unwrap();
    let get = async || {
        let asked = reqwest::Client::new().get(format!("{base}{link}")).bearer_auth(&token);
        asked.send().await.unwrap()
    };
    let file = get().await;
    let name = file.headers()["content-disposition"].to_str().unwrap().to_string();
    assert!(name.contains("yeollin%2Dbackup%2D") && name.ends_with("%2Etar"), "{name}");
    let bytes = file.bytes().await.unwrap();
    assert_eq!(get().await.status(), 404, "it works once");
    let noted = "(SELECT json_group_array(json(payload)) FROM events WHERE name = 'backup.downloaded')";
    let noted = old.ask(noted).await;
    assert_eq!((&noted[0]["reason"], &noted[0]["actor"]), (&json!("move"), &json!("admin")));

    let mut new = Site::new().await;
    std::fs::write(new.folder.path().join("site.tar"), &bytes).unwrap();
    let asked = new.command(&["backup", "restore", "site.tar"]).await.unwrap();
    assert!(asked.contains("Nothing has changed yet") && asked.contains("right before you move"), "{asked}");
    assert!(new.command(&["backup", "list"]).await.unwrap().contains(&id));
    let refused = new.command(&["backup", "restore", "nothing.tar"]).await.unwrap_err();
    assert!(refused.contains("there is no such file"), "{refused}");
    let token = new.sign_in().await;
    assert_eq!(new.done("GET", PAGE, &token, Value::Null).await["total"], 0);
    // Nobody here knows what the old server has erased since.
    let check = format!("/api/backup/restores/{id}/check");
    let outlook = new.done("POST", &check, &token, Value::Null).await;
    assert_eq!((&outlook["state"], &outlook["staysErased"]), (&json!("ready"), &json!([])));
    assert_eq!(outlook["comesBack"].as_array().unwrap().len(), 3, "{outlook}");
    let ready = new.command(&["backup", "restore", "site.tar", "--yes"]).await.unwrap();
    assert!(ready.contains("Start the server again within a day"), "{ready}");
    new.stop().await;
    new.start().await;
    let token = new.sign_in().await;
    assert_eq!(new.done("GET", PAGE, &token, Value::Null).await["total"], 1);
}

/// It waits for personal data to go, and the site knows if it does not work.
#[tokio::test]
async fn there_is_a_backup_after_every_night() {
    let disk = TempDir::new().unwrap();
    let folder = disk.path().join("backups");
    let mut site = Site::with(Some(folder.clone())).await;
    let token = site.sign_in().await;
    let form = json!({
        "name": "문의",
        "fields": [{ "id": "email", "label": "이메일", "kind": "email", "required": true }],
    });
    let form = site.done("POST", "/api/forms", &token, form).await;
    let answer = json!({ "formId": form["id"], "values": { "email": "ada@example.com" } });
    site.done("POST", "/api/forms/submit", "", answer).await;
    let all = site.until(&token, |own| own["work"].is_null()).await;
    assert_eq!(all["backups"], json!([]), "the first one waits for the night");
    assert_eq!(all["settings"], json!({ "automatic": true, "keep": 14 }));

    site.stop().await;
    site.run("UPDATE forms_submissions SET erase_at = '2026-01-01T18:00:00+00:00'").await;
    site.miss_a_night();
    site.start().await;
    // The first look may be too early, and the next one is a minute later.
    let mut made = Value::Null;
    for _ in 0..100 {
        made = site.done("GET", "/api/backup", &token, Value::Null).await;
        if made["lastSuccessAt"].is_string() {
            break;
        }
        tokio::time::sleep(Duration::from_secs(1)).await;
    }
    assert_eq!(made["backups"][0]["kind"], "automatic", "{}", site.log());
    assert_eq!(made["failed"], Value::Null);
    let copy = folder.join(made["backups"][0]["id"].as_str().unwrap()).join("db.sqlite");
    let copy = Database::connect(format!("sqlite://{}?mode=ro", copy.display())).await.unwrap();
    let left = "SELECT COUNT(*) FROM forms_submissions".to_string();
    let left = copy.query_one_raw(Statement::from_string(DbBackend::Sqlite, left)).await.unwrap();
    assert_eq!(left.unwrap().try_get_by_index::<i64>(0).unwrap(), 0, "it was gone before");
    copy.close().await.unwrap();

    // Only an empty folder is left where the disk was.
    site.stop().await;
    std::fs::rename(&folder, disk.path().join("away")).unwrap();
    std::fs::create_dir(&folder).unwrap();
    site.miss_a_night();
    site.start().await;
    let failed = site.until(&token, |own| own["failed"].is_object()).await;
    assert_eq!(failed["failed"], json!({ "count": 1, "reason": "folderMissing", "room": null }));
    assert_eq!(failed["folder"]["state"], "missing");
    assert_eq!(failed["lastSuccessAt"], made["lastSuccessAt"], "the server remembers it");
    let (status, refused) = site.send("POST", "/api/backup", &token, Value::Null).await;
    assert_eq!((status, &refused["code"]), (409, &json!("FOLDER_MISSING")));

    std::fs::remove_dir(&folder).unwrap();
    std::fs::rename(disk.path().join("away"), &folder).unwrap();
    let back = site.done("GET", "/api/backup", &token, Value::Null).await;
    assert_eq!(back["backups"], made["backups"]);
    let off = json!({ "automatic": false });
    site.done("PATCH", "/api/backup/settings", &token, off).await;
    let off = site.done("GET", "/api/backup", &token, Value::Null).await;
    assert_eq!(off["failed"], Value::Null, "nobody has to know what is off");
}

/// A disk that breaks often only lets people read. What is there may be all that is left.
#[cfg(unix)]
#[tokio::test]
async fn backups_can_still_be_downloaded_if_nobody_can_write_to_their_folder() {
    use std::{fs::Permissions, os::unix::fs::PermissionsExt};
    let disk = TempDir::new().unwrap();
    let folder = disk.path().join("backups");
    let mut site = Site::with(Some(folder.clone())).await;
    let token = site.sign_in().await;
    site.done("POST", "/api/backup", &token, Value::Null).await;
    let made = site.until(&token, |own| own["backups"][0].is_object()).await;
    assert_eq!(made["folder"]["state"], "ready");
    let id = made["backups"][0]["id"].as_str().unwrap();

    let allow = |mode| std::fs::set_permissions(&folder, Permissions::from_mode(mode)).unwrap();
    site.stop().await;
    site.miss_a_night();
    allow(0o500);
    if std::fs::write(folder.join("probe"), "").is_ok() {
        // Nothing is forbidden to root, who runs the tests in some containers.
        return;
    }
    site.start().await;
    let failed = site.until(&token, |own| own["failed"].is_object()).await;
    assert_eq!(failed["failed"], json!({ "count": 1, "reason": "folderRefused", "room": null }));
    assert_eq!(failed["folder"]["state"], "refused");
    assert_eq!(failed["folder"]["isReadable"], true);
    assert_eq!(failed["backups"], made["backups"], "people still see them");
    for (method, path) in [
        ("POST", "/api/backup".to_string()),
        ("DELETE", format!("/api/backup/{id}")),
        ("POST", format!("/api/backup/restores/{id}/check")),
        ("POST", format!("/api/backup/restores/{id}")),
    ] {
        let (status, refused) = site.send(method, &path, &token, Value::Null).await;
        let code = (status, &refused["code"]);
        assert_eq!(code, (409, &json!("FOLDER_REFUSED")), "{method} {path}");
    }
    let ask = format!("/api/backup/downloads/{id}");
    let link = site.done("POST", &ask, &token, json!({ "reason": "keep" })).await;
    let (_, base) = site.server.as_ref().unwrap();
    let file = format!("{base}{}", link["address"].as_str().unwrap());
    let file = reqwest::Client::new().get(file).bearer_auth(&token).send().await.unwrap();
    let size = made["backups"][0]["size"].as_u64().unwrap();
    assert!(file.bytes().await.unwrap().len() as u64 > size, "all of it");

    allow(0o700);
    let back = site.done("GET", "/api/backup", &token, Value::Null).await;
    assert_eq!(back["folder"]["state"], "ready", "the server does not have to start again");
    assert_eq!(back["failed"]["reason"], "folderRefused", "the next night tries again");
    site.done("DELETE", &format!("/api/backup/{id}"), &token, Value::Null).await;
}

/// The last way back if the site is broken as well, and the way out if the disk cannot be saved.
#[cfg(unix)]
#[tokio::test]
async fn a_command_goes_back_even_if_nobody_can_write_to_the_folder() {
    use std::{fs::Permissions, os::unix::fs::PermissionsExt};
    let disk = TempDir::new().unwrap();
    let folder = disk.path().join("backups");
    let mut site = Site::with(Some(folder.clone())).await;
    let token = site.sign_in().await;
    site.done("POST", "/api/backup", &token, Value::Null).await;
    let made = site.until(&token, |own| own["backups"][0].is_object()).await;
    let id = made["backups"][0]["id"].as_str().unwrap();
    let restore = ["backup", "restore", id, "--yes"];
    let asked = site.command(&restore[..3]).await.unwrap();
    assert!(!asked.contains("Nobody can write"), "{asked}");
    site.done("POST", PAGE, &token, page("소개")).await;

    let allow = |mode| std::fs::set_permissions(&folder, Permissions::from_mode(mode)).unwrap();
    allow(0o500);
    if std::fs::write(folder.join("probe"), "").is_ok() {
        // Nothing is forbidden to root, who runs the tests in some containers.
        return;
    }
    let asked = site.command(&restore[..3]).await.unwrap();
    for part in ["Nobody can write to", "after 30 days it is deleted", "Nothing has changed yet"] {
        assert!(asked.contains(part), "{part}: {asked}");
    }
    let ready = site.command(&restore).await.unwrap();
    assert!(ready.contains("becomes a backup once the server can write to"), "{ready}");
    assert!(!ready.contains("as a backup of its own"), "{ready}");
    site.stop().await;
    site.start().await;
    let token = site.sign_in().await;
    assert_eq!(site.done("GET", PAGE, &token, Value::Null).await["total"], 0);
    let waits = site.until(&token, |own| own["aftermaths"][0].is_object()).await;
    assert_eq!(waits["aftermaths"][0]["state"], "waits");
    assert_eq!(waits["folder"]["state"], "refused");
    let said = site.command(&restore).await.unwrap_err();
    for part in ["can write to it", "set YEOLLIN_BACKUP_DIR to another one"] {
        assert!(said.contains(part), "{part}: {said}");
    }

    site.stop().await;
    site.disk = Some(disk.path().join("another"));
    site.start().await;
    // The server notes that there is a backup once it is there, a moment later.
    let is_over = |own: &Value| own["backups"][0].is_object() && own["aftermaths"] == json!([]);
    let kept = site.until(&token, is_over).await;
    allow(0o700);
    assert_eq!(kept["backups"][0]["kind"], "beforeRestore");
    assert_eq!(kept["folder"]["state"], "ready");
}

/// Someone has lost the old key, and gets the site back all the same.
#[tokio::test]
async fn a_server_with_another_key_tells_what_stops_working() {
    let mut site = Site::new().await;
    let token = site.sign_in().await;
    site.done("POST", PAGE, &token, page("소개")).await;
    let backup = site.back_up().await;
    site.stop().await;
    site.secret = "another-secret-of-at-least-32-bytes-for-this-test";
    site.start().await;
    let token = site.sign_in().await;

    let restore = format!("/api/backup/restores/{}", backup.id);
    let outlook =
        site.done("POST", &format!("{restore}/check"), &token, Value::Null).await;
    assert_eq!((&outlook["state"], &outlook["otherKey"]), (&json!("ready"), &json!(true)));
    let told: Vec<_> = outlook["withoutKey"].as_array().unwrap().iter().collect();
    let begins = ["간편 가입", "메일이", "웹훅이", "관리자는"];
    assert_eq!(told.len(), begins.len());
    for (told, begin) in told.iter().zip(begins) {
        assert!(told["ko"].as_str().unwrap().starts_with(begin), "{told}");
    }
    let said = site.command(&["backup", "restore", &backup.id]).await.unwrap();
    assert!(said.contains("JWT_SECRET is not the one of that time"), "{said}");

    site.done("POST", &restore, &token, Value::Null).await;
    let (_, base) = site.server.as_ref().unwrap();
    let client = reqwest::Client::new();
    let mut last = 0;
    for _ in 0..240 {
        let asked = client.get(format!("{base}/api/backup")).bearer_auth(&token).send().await;
        last = asked.map(|answer| answer.status().as_u16()).unwrap_or_default();
        if last == 401 {
            break;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    assert_eq!(last, 401, "{}", site.log());
    let token = site.sign_in().await;
    assert_eq!(site.done("GET", PAGE, &token, Value::Null).await["total"], 1);
}

/// A server broke, and its disk with the backups goes to a new one.
#[tokio::test]
async fn a_new_server_goes_back_to_a_backup_before_it_takes_over_the_folder() {
    let disk = TempDir::new().unwrap();
    let mut old = Site::with(Some(disk.path().join("backups"))).await;
    let token = old.sign_in().await;
    old.done("POST", PAGE, &token, page("소개")).await;
    old.done("POST", "/api/backup", &token, Value::Null).await;
    let all = old.until(&token, |own| own["backups"][0]["id"].is_string()).await;
    let id = all["backups"][0]["id"].as_str().unwrap().to_string();
    old.stop().await;

    let mut new = Site::with(old.disk.clone()).await;
    let token = new.sign_in().await;
    let is_of_another = |own: &Value| own["folder"]["state"] == "ofAnother";
    new.until(&token, is_of_another).await;
    let listed = new.command(&["backup", "list"]).await.unwrap();
    assert!(listed.contains("of another server") && listed.contains(&id), "{listed}");
    let asked = new.command(&["backup", "use-folder"]).await.unwrap();
    for part in [": 1, and this is the latest", &id, "Go back to one of them first", "Nothing has changed yet"] {
        assert!(asked.contains(part), "{part}: {asked}");
    }
    new.until(&token, is_of_another).await;

    let ready = new.command(&["backup", "restore", &id, "--yes"]).await.unwrap();
    assert!(ready.contains("right before you move") && ready.contains("use-folder"), "{ready}");
    new.stop().await;
    new.start().await;
    let token = new.sign_in().await;
    assert_eq!(new.done("GET", PAGE, &token, Value::Null).await["total"], 1);
    new.until(&token, is_of_another).await;

    let taken = new.command(&["backup", "use-folder", "--yes"]).await.unwrap();
    assert!(taken.contains("belongs to this server now"), "{taken}");
    let all = new.done("GET", "/api/backup", &token, Value::Null).await;
    assert_eq!((&all["folder"]["state"], &all["backups"][0]["id"]), (&json!("ready"), &json!(id)));
    // The folder is of this server now, but not what the other one knew.
    let check = format!("/api/backup/restores/{id}/check");
    let outlook = new.done("POST", &check, &token, Value::Null).await;
    assert_eq!(outlook["staysErased"], json!([]));
    assert_eq!(outlook["comesBack"].as_array().unwrap().len(), 3, "{outlook}");
}

/// Two that members can agree to freely. `again` agrees after withdrawing, `before` had
/// withdrawn already, and `new` joins after the backup.
const CONSENTS: &str = "
    INSERT INTO members_accounts (id, username, kind_id)
        SELECT value, value, (SELECT id FROM members_kinds LIMIT 1)
        FROM json_each('[\"gone\",\"again\",\"before\",\"stays\"]');
    INSERT INTO members_consents (member_id, kind_id, version_id, number, decision, decided_at)
        SELECT value, 'ads', 'v1', 1, 'agreed', '2026-12-01T00:00:00+00:00'
        FROM json_each('[\"gone\",\"again\",\"before\",\"stays\"]');
    INSERT INTO members_consents (member_id, kind_id, version_id, number, decision, decided_at)
        VALUES ('before', 'ads', 'v1', 1, 'withdrawn', '2026-12-02T00:00:00+00:00'),
            ('gone', 'news', 'v1', 1, 'agreed', '2026-12-02T00:00:00+00:00');";

fn said(member: &str, kind: &str, decision: &str) -> String {
    format!(
        "INSERT INTO members_consents (member_id, kind_id, version_id, number, decision, decided_at)
            VALUES ('{member}', '{kind}', 'v1', 1, '{decision}',
                strftime('%Y-%m-%dT%H:%M:%f+00:00', 'now'));"
    )
}

const LAST_SAID: &str = "(SELECT json_group_array(member_id || ' ' || kind_id || ' ' || decision)
    FROM (SELECT * FROM members_consents WHERE id IN
        (SELECT MAX(id) FROM members_consents GROUP BY member_id, kind_id)
        ORDER BY member_id, kind_id))";

/// Whoever went back to a backup must not get rid of what happened since then.
#[tokio::test]
async fn records_go_on_after_a_restore() {
    let mut site = Site::new().await;
    let token = site.sign_in().await;
    site.run(PEOPLE).await;
    site.run(CONSENTS).await;
    let backup = site.back_up().await;
    let about = site.done("POST", PAGE, &token, page("소개")).await;
    assert!(about["id"].is_string());
    for (member, kind, decision) in [
        ("gone", "ads", "withdrawn"),
        ("again", "ads", "withdrawn"),
        ("again", "ads", "agreed"),
        ("stays", "news", "agreed"),
    ] {
        site.run(&said(member, kind, decision)).await;
    }
    // Without a period everything about `c` goes at once, which the history tells.
    for (id, months) in [("c", 0), ("b", 12)] {
        let period = format!(
            "INSERT INTO retention_periods (kind, months) VALUES ('members', {months})
             ON CONFLICT DO UPDATE SET months = {months}"
        );
        site.run(&period).await;
        let leave = format!("/api/members/accounts/{id}/leave");
        site.done("POST", &leave, &token, json!({ "reason": "본인 요청" })).await;
    }
    site.done("DELETE", "/api/inquiries/goes", &token, Value::Null).await;
    // Nobody has heard of this one when the server stops.
    site.run(
        "INSERT INTO events (id, name, payload, audit, created_at, available_at)
            VALUES (9000, 'content.published', '{\"late\":true}', 1,
                strftime('%Y-%m-%dT%H:%M:%f+00:00', 'now'), '2099-01-01T00:00:00Z')",
    )
    .await;
    let log = "(SELECT json_group_array(name) FROM (SELECT name FROM events
        WHERE audit = 1 AND name != 'backup.restored' ORDER BY id))";
    let disposals = "(SELECT json_group_array(kind || ' ' || items || ' ' || reason || ' ' || created_at)
        FROM (SELECT * FROM disposals ORDER BY id))";
    let (logged, disposed) = (site.ask(log).await, site.ask(disposals).await);
    assert!(logged.as_array().unwrap().len() >= 4, "{logged}");
    assert_eq!(disposed.as_array().unwrap().len(), 1);

    site.stop().await;
    site.restoring().plan(&backup.id, Some("admin".to_string()), None).await.unwrap();
    site.start().await;
    let token = site.sign_in().await;
    assert_eq!(site.done("GET", PAGE, &token, Value::Null).await["total"], 0);
    let after = site.ask(log).await;
    let after = &after.as_array().unwrap()[..logged.as_array().unwrap().len()];
    assert_eq!(after, logged.as_array().unwrap().as_slice(), "in the same order");
    assert_eq!(site.ask(disposals).await, disposed, "erasing it again is no news");
    let expected = [
        "again ads agreed",
        "before ads withdrawn",
        "gone ads withdrawn",
        "gone news agreed",
        "stays ads agreed",
    ];
    assert_eq!(site.ask(LAST_SAID).await, json!(expected));
    let waits = "(SELECT json_array(COUNT(*), (SELECT COUNT(*) FROM webhook_deliveries))
        FROM events WHERE id > 1000 AND processed_at IS NULL)";
    assert_eq!(site.ask(waits).await, json!([0, 1]), "nothing goes out again");
    // An administrator did it, but nobody knows who.
    let left = site.done("GET", "/api/members/accounts/b", &token, Value::Null).await;
    assert_eq!((&left["left"]["by"], &left["left"]["byAdmin"]), (&Value::Null, &json!(true)));
    let is_done =
        |own: &Value| own["backups"].as_array().unwrap().len() == 2 && own["work"].is_null();
    let all = site.until(&token, is_done).await;
    assert_eq!(all["aftermaths"], json!([]));

    // Someone has chosen the wrong one, and everything is as it was.
    let kept = all["backups"][0]["id"].as_str().unwrap().to_string();
    site.stop().await;
    site.restoring().plan(&kept, None, None).await.unwrap();
    site.start().await;
    assert_eq!(site.ask(disposals).await, disposed);
    let left = "(SELECT json_array(left_by, left_by_admin) FROM members_accounts WHERE id = 'b')";
    assert_eq!(site.ask(left).await, json!(["admin", 1]));
}

/// People go back to a backup because the database is damaged. Then nothing can come over.
#[tokio::test]
async fn people_hear_what_is_lost() {
    let mut site = Site::new().await;
    site.run(CONSENTS).await;
    let backup = site.back_up().await;
    site.run(&said("gone", "ads", "withdrawn")).await;
    site.stop().await;
    let own = site.restoring();
    own.plan(&backup.id, None, None).await.unwrap();
    std::fs::write(&own.database, "not a database, whatever it was before").unwrap();
    site.start().await;
    let token = site.sign_in().await;
    let is_over = |own: &Value| own["aftermaths"][0]["state"] == "gone";
    let all = site.until(&token, is_over).await;
    let told = &all["aftermaths"][0];
    let words = |all: &Value| -> Vec<String> {
        all.as_array().unwrap().iter().map(|own| own["ko"].as_str().unwrap().to_string()).collect()
    };
    assert_eq!(words(&told["lost"]), ["활동 기록", "파기 내역", "회원이 거둔 동의"]);
    assert_eq!(words(&told["advice"]), ["광고를 보내기 전에 동의를 다시 받으세요."]);
    assert!(told["until"].is_string());
    // Nothing to wait for, so another restore can begin.
    let check = format!("/api/backup/restores/{}/check", backup.id);
    assert_eq!(site.done("POST", &check, &token, Value::Null).await["state"], "ready");
}

/// The disk for backups is gone, and comes back while the server runs.
#[tokio::test]
async fn a_disk_that_comes_back_gets_what_was_there_before() {
    let disk = TempDir::new().unwrap();
    let (folder, away) = (disk.path().join("backups"), disk.path().join("away"));
    let mut site = Site::with(Some(folder.clone())).await;
    let token = site.sign_in().await;
    site.done("POST", "/api/backup", &token, Value::Null).await;
    let all = site.until(&token, |own| own["backups"][0]["id"].is_string()).await;
    let id = all["backups"][0]["id"].as_str().unwrap().to_string();
    site.done("POST", PAGE, &token, page("소개")).await;
    site.command(&["backup", "restore", &id, "--yes"]).await.unwrap();
    site.stop().await;
    std::fs::rename(&folder, &away).unwrap();
    std::fs::create_dir(&folder).unwrap();
    site.start().await;
    let token = site.sign_in().await;
    assert_eq!(site.done("GET", PAGE, &token, Value::Null).await["total"], 0);
    let all = site.until(&token, |own| own["work"].is_null()).await;
    assert_eq!((&all["aftermaths"][0]["state"], &all["aftermaths"][0]["lost"]), (&json!("waits"), &json!([])));

    // Another file would take the place of what still waits.
    std::fs::rename(&away, disk.path().join("other")).unwrap();
    let said = site.command(&["backup", "restore", &id, "--yes"]).await.unwrap_err();
    assert!(said.contains("Is its disk connected?"), "{said}");
    std::fs::rename(disk.path().join("other"), &away).unwrap();

    std::fs::remove_dir(&folder).unwrap();
    std::fs::rename(&away, &folder).unwrap();
    // Someone who wants another restore right now does not have to wait for the next try.
    let check = format!("/api/backup/restores/{id}/check");
    assert_eq!(site.done("POST", &check, &token, Value::Null).await["state"], "ready");
    let all = site.done("GET", "/api/backup", &token, Value::Null).await;
    assert_eq!(all["backups"][0]["kind"], "beforeRestore");
    assert_eq!(all["aftermaths"], json!([]));
}

impl Site {
    /// Change what the server remembers of its backups while it is off.
    fn remember(&self, change: impl FnOnce(&mut Value)) {
        let path = self.folder.path().join("storage/backup-record.json");
        let mut record: Value = serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
        change(&mut record);
        std::fs::write(path, record.to_string()).unwrap();
    }

    /// Whatever stays of a restore that is over.
    fn has_previous(&self) -> bool {
        self.folder.path().join("db.sqlite.previous").exists()
    }
}

/// A restore whose backup of what was there before does not work, as the disk is gone.
async fn restored_without_a_disk(disk: &TempDir) -> (Site, String) {
    let folder = disk.path().join("backups");
    let mut site = Site::with(Some(folder.clone())).await;
    let token = site.sign_in().await;
    site.done("POST", "/api/backup", &token, Value::Null).await;
    let all = site.until(&token, |own| own["backups"][0]["id"].is_string()).await;
    let id = all["backups"][0]["id"].as_str().unwrap().to_string();
    site.command(&["backup", "restore", &id, "--yes"]).await.unwrap();
    site.stop().await;
    std::fs::rename(&folder, disk.path().join("away")).unwrap();
    std::fs::create_dir(&folder).unwrap();
    site.start().await;
    let token = site.sign_in().await;
    site.until(&token, |own| own["aftermaths"][0]["state"] == "waits").await;
    (site, token)
}

/// Nobody has to press anything or to start the server again. What could not come over is still
/// missing then, but people can download it.
#[tokio::test]
async fn the_server_tries_again_by_itself() {
    let disk = TempDir::new().unwrap();
    let (mut site, _) = restored_without_a_disk(&disk).await;
    site.stop().await;
    site.remember(|record| record["aftermaths"][0]["lost"] = json!(["audit-log", "members"]));
    site.start().await;
    let token = site.sign_in().await;
    let waits = site.until(&token, |own| own["work"].is_null()).await;
    assert_eq!(waits["aftermaths"][0]["state"], "waits");
    assert_eq!(waits["aftermaths"][0]["lost"].as_array().unwrap().len(), 2);

    std::fs::remove_dir(disk.path().join("backups")).unwrap();
    std::fs::rename(disk.path().join("away"), disk.path().join("backups")).unwrap();
    let mut told = Value::Null;
    for _ in 0..100 {
        told = site.done("GET", "/api/backup", &token, Value::Null).await;
        // The server deletes the originals once it has noted the backup.
        if told["aftermaths"][0]["state"] == "kept" && !site.has_previous() {
            break;
        }
        tokio::time::sleep(Duration::from_secs(1)).await;
    }
    assert_eq!(told["backups"][0]["kind"], "beforeRestore", "{}", site.log());
    let about = &told["aftermaths"][0];
    assert_eq!((&about["state"], &about["until"]), (&json!("kept"), &told["backups"][0]["goesOn"]));
    assert_eq!(about["lost"].as_array().unwrap().len(), 2, "that is still so");
    assert_eq!(about["advice"][0]["ko"], "옮기지 못한 동의를 확인하기 전에는 광고를 보내지 마세요.");
    assert!(!site.has_previous());

    // Nobody can download it once it is damaged, and once it is gone there is nothing to say.
    let id = told["backups"][0]["id"].as_str().unwrap().to_string();
    assert_eq!(about["backup"], id);
    let copy = disk.path().join("backups").join(&id).join("db.sqlite");
    std::fs::write(copy, "damaged").unwrap();
    let check = format!("/api/backup/restores/{id}/check");
    assert_eq!(site.done("POST", &check, &token, Value::Null).await["state"], "damaged");
    let told = site.done("GET", "/api/backup", &token, Value::Null).await;
    let about = &told["aftermaths"][0];
    assert_eq!(about["state"], "damaged");
    for advice in ["advice", "adviceOnDeleting"] {
        assert_eq!(about[advice][0]["ko"], "광고를 보내기 전에 동의를 다시 받으세요.");
    }
    site.done("DELETE", &format!("/api/backup/{id}"), &token, Value::Null).await;
    let told = site.done("GET", "/api/backup", &token, Value::Null).await;
    assert_eq!(told["aftermaths"], json!([]));
}

/// It has everyone's data, so it goes as a backup would.
#[tokio::test]
async fn what_nobody_could_back_up_goes_after_30_days() {
    let disk = TempDir::new().unwrap();
    let (mut site, _) = restored_without_a_disk(&disk).await;
    for (days, stays) in [(29, true), (32, false)] {
        site.stop().await;
        let then = chrono::Utc::now() - chrono::Duration::days(days);
        site.remember(|record| record["aftermaths"][0]["at"] = json!(then.to_rfc3339()));
        site.start().await;
        let token = site.sign_in().await;
        for _ in 0..40 {
            if site.has_previous() != stays {
                break;
            }
            tokio::time::sleep(Duration::from_millis(125)).await;
        }
        assert_eq!(site.has_previous(), stays, "after {days} days: {}", site.log());
        let all = site.done("GET", "/api/backup", &token, Value::Null).await;
        assert_eq!(all["aftermaths"].as_array().unwrap().is_empty(), !stays);
    }
}

const OTHER_SECRET: &str = "another-secret-of-at-least-32-bytes-for-this-test";

impl Site {
    /// Sign in with whatever comes after the password.
    async fn enter(&self, more: Value) -> (u16, Value) {
        let mut body = json!({ "username": "admin", "password": PASSWORD });
        body.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
        self.send("POST", "/api/auth/login", "", body).await
    }

    /// Answers the secret of the app and the recovery codes.
    async fn connect_app(&self, token: &str, password: Option<&str>) -> (Vec<u8>, Vec<String>) {
        let ask = json!({ "currentPassword": password });
        let started = self.done("POST", "/api/auth/otp/start", token, ask).await;
        let secret = secret_of(&started);
        let first = json!({
            "enrollment": started["enrollment"],
            "code": otp_code(&secret, 0),
            "currentPassword": password,
        });
        let done = self.done("POST", "/api/auth/otp", token, first).await;
        (secret, serde_json::from_value(done["recoveryCodes"].clone()).unwrap())
    }

    async fn start_with(&mut self, secret: &'static str) {
        self.stop().await;
        self.secret = secret;
        self.start().await;
    }
}

fn secret_of(answer: &Value) -> Vec<u8> {
    let secret = answer["secret"].as_str().unwrap();
    data_encoding::BASE32_NOPAD.decode(secret.as_bytes()).unwrap()
}

/// Of the current step, or of one after it.
fn otp_code(secret: &[u8], ahead: i64) -> String {
    auth::otp::code_at(secret, auth::otp::step_at(chrono::Utc::now().timestamp()) + ahead)
}

/// The server has another signing key, after a restore or because someone has changed it. The
/// codes of the app would all be wrong, and lock the recovery codes as well.
#[tokio::test]
async fn an_app_that_no_longer_works_does_not_lock_anyone_out() {
    let mut site = Site::new().await;
    let token = site.sign_in().await;
    let (secret, codes) = site.connect_app(&token, None).await;
    let (status, asked) = site.enter(json!({})).await;
    assert_eq!((status, &asked["code"]), (401, &json!("OTP_REQUIRED")));

    site.start_with(OTHER_SECRET).await;
    for _ in 0..7 {
        let (status, told) = site.enter(json!({ "otpCode": otp_code(&secret, 1) })).await;
        assert_eq!((status, &told["code"]), (401, &json!("OTP_DISCONNECTED")), "it does not count");
    }
    let (status, wrong) = site.enter(json!({ "recoveryCode": "AAAA-AAAA" })).await;
    assert_eq!((status, &wrong["code"]), (401, &json!("OTP_INVALID")));
    assert_eq!(wrong["remainingAttempts"], 4);
    let (status, entered) = site.enter(json!({ "recoveryCode": codes[0] })).await;
    assert_eq!(status, 200, "{entered}");
    let token = entered["access_token"].as_str().unwrap();
    let me = site.done("GET", "/api/auth/me", token, Value::Null).await;
    assert_eq!(me["recoveryCodesLeft"], 9);
    let (status, _) = site.enter(json!({ "recoveryCode": codes[0] })).await;
    assert_eq!(status, 401, "each one works once");

    // Connected again, it works as before, and only this account does.
    let (secret, _) = site.connect_app(token, Some(PASSWORD)).await;
    let me = site.done("GET", "/api/auth/me", token, Value::Null).await;
    assert_eq!(me["recoveryCodesLeft"], Value::Null);
    assert_eq!(site.enter(json!({})).await.1["code"], "OTP_REQUIRED");
    assert_eq!(site.enter(json!({ "otpCode": otp_code(&secret, 1) })).await.0, 200);

    // With the key of that time nothing is wrong anymore.
    site.start_with(SECRET).await;
    assert_eq!(site.enter(json!({})).await.1["code"], "OTP_DISCONNECTED");
    site.start_with(OTHER_SECRET).await;
    assert_eq!(site.enter(json!({})).await.1["code"], "OTP_REQUIRED");
}

/// A phone may load the page anew while its owner is in the app. That must not cost a code.
#[tokio::test]
async fn whoever_has_to_connect_an_app_again_uses_up_one_code() {
    let mut site = Site::new().await;
    let token = site.sign_in().await;
    let (_, codes) = site.connect_app(&token, None).await;
    let require = json!({ "settings": { "requireOtp": true } });
    site.done("PATCH", "/api/auth/security", &token, require).await;
    site.start_with(OTHER_SECRET).await;

    let (status, told) = site.enter(json!({})).await;
    assert_eq!((status, &told["code"]), (401, &json!("OTP_DISCONNECTED")));
    let recovery = json!({ "recoveryCode": codes[0] });
    let (status, asked) = site.enter(recovery.clone()).await;
    assert_eq!((status, &asked["code"]), (401, &json!("OTP_SETUP_REQUIRED")), "{asked}");
    let same = json!({ "recoveryCode": codes[0], "enrollment": asked["enrollment"] });
    let (_, again) = site.enter(same).await;
    assert_eq!(again["secret"], asked["secret"], "the page was loaded again");
    let secret = secret_of(&asked);
    let first = |code: &str| json!({
        "recoveryCode": codes[0], "enrollment": asked["enrollment"], "otpCode": code,
    });
    assert_eq!(site.enter(first("not-a-code")).await.1["code"], "OTP_INVALID");
    // Without a recovery code the password alone would be enough to connect another app.
    let without = json!({ "enrollment": asked["enrollment"], "otpCode": otp_code(&secret, 0) });
    assert_eq!(site.enter(without).await.1["code"], "OTP_DISCONNECTED");
    let (status, entered) = site.enter(first(&otp_code(&secret, 0))).await;
    assert_eq!(status, 200, "{entered}");
    assert_eq!(entered["recovery_codes"].as_array().unwrap().len(), 10);
    assert_eq!(site.enter(recovery).await.1["code"], "OTP_INVALID", "the old ones are gone");
}

/// Nobody can tell which key an app from an earlier version was connected with.
#[tokio::test]
async fn an_app_from_before_tells_its_key_once_it_works() {
    let mut site = Site::new().await;
    let token = site.sign_in().await;
    let (secret, _) = site.connect_app(&token, None).await;
    site.run("UPDATE auth_users SET otp_key = NULL").await;
    site.start_with(OTHER_SECRET).await;
    assert_eq!(site.enter(json!({})).await.1["code"], "OTP_REQUIRED");
    site.start_with(SECRET).await;
    assert_eq!(site.enter(json!({ "otpCode": otp_code(&secret, 1) })).await.0, 200);
    site.start_with(OTHER_SECRET).await;
    assert_eq!(site.enter(json!({})).await.1["code"], "OTP_DISCONNECTED");
}
