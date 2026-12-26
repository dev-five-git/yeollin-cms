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
    site.restoring().plan(&backup.id, Some("admin".to_string())).await.unwrap();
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
        if kept.is_some() {
            break;
        }
        tokio::time::sleep(Duration::from_millis(125)).await;
    }
    let kept = kept.expect("a backup from right before the restore");
    site.stop().await;
    site.restoring().plan(&kept.id, None).await.unwrap();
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
    site.restoring().plan(&backup.id, None).await.unwrap();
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
    site.restoring().plan(&backup.id, None).await.unwrap();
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
    site.restoring().plan(&backup.id, None).await.unwrap();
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
    assert_eq!(erased, ["탈퇴하거나 파기한 회원", "지운 폼 응답", "지운 1:1 문의"]);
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
    let all = site.until(&token, |own| own["backups"].as_array().unwrap().len() == 2).await;
    assert_eq!(all["backups"][0]["kind"], "beforeRestore");
    assert_eq!(all["failedRestore"], Value::Null);
    let noted = "(SELECT json_group_array(json(payload)) FROM events WHERE name = 'backup.restored')";
    let noted = site.ask(noted).await;
    assert_eq!(noted[0]["actor"], "admin");
    assert_eq!(noted.as_array().unwrap().len(), 1);
    assert_eq!(noted[0]["madeAt"].as_str().unwrap()[..19], backup["madeAt"].as_str().unwrap()[..19]);

    let gone = site.send("DELETE", &format!("/api/backup/{id}"), &token, Value::Null).await;
    assert_eq!(gone.0, 200);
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
