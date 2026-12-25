//! Registering many members at once. Whoever sends a file asks how far the check is, looks at
//! what it has found, and has everyone registered whose row is right.

use axum::{extract::Path, Extension, Json};
use sea_orm::DatabaseConnection;
use serde::{Deserialize, Serialize};
use vespera::Schema;
use yeollin_plugin::{Authorize, CurrentUser, EventBus, PluginError, PluginResult};

use crate::{
    importing::{self, Findings, ImportRow, State, MOST_ROWS},
    rules::Problem,
    settings::{MemberSettings, Usernames},
};

/// What a file needs.
#[derive(Debug, Serialize, Schema)]
#[serde(rename_all = "camelCase")]
pub struct ImportRulesResponse {
    /// Rows without `username` if people sign in with their email.
    pub usernames: Usernames,
    pub most_rows: usize,
    /// Whether the settings have the page where members choose a password. Nobody can be
    /// registered without it.
    pub has_reset_url: bool,
}

#[derive(Debug, Deserialize, Schema)]
#[serde(rename_all = "camelCase")]
pub struct StartImportRequest {
    pub rows: Vec<ImportRow>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Schema)]
#[serde(rename_all = "camelCase")]
pub enum ImportStatus {
    Checking,
    Checked,
    Registering,
    Registered,
    /// Someone has joined since the check who is in the file. Check it again.
    Outdated,
    /// The server could not check it. Nobody is registered.
    Failed,
}

#[derive(Debug, Serialize, Schema)]
#[serde(rename_all = "camelCase")]
pub struct ImportProblem {
    pub line: u32,
    /// `username`, `name`, `email`, or `phone`.
    pub field: String,
    /// `missing`, `format`, `tooShort`, `tooLong`, `taken`, or `repeated` for the same in
    /// another row.
    pub problem: String,
    /// For `repeated`, the first other line that has the same.
    pub same_as: Option<u32>,
    /// For `repeated`, how many other lines have it.
    pub repeats: Option<usize>,
}

#[derive(Debug, Serialize, Schema)]
#[serde(rename_all = "camelCase")]
pub struct ImportResponse {
    pub id: String,
    pub status: ImportStatus,
    pub total: usize,
    /// Rows that are done.
    pub checked: usize,
    /// Rows whose people can be registered, or how many were.
    pub people: usize,
    /// By line.
    pub problems: Vec<ImportProblem>,
    /// Lines of people who left while they were restricted. Registering them lets them back.
    pub returning: Vec<u32>,
}

#[derive(Debug, Serialize, Schema)]
#[serde(rename_all = "camelCase")]
pub struct ForgetImportResponse {
    pub forgotten: bool,
}

fn shown(id: String, by: &str) -> PluginResult<Json<ImportResponse>> {
    let import = importing::find(&id, by)?;
    let nothing = Findings::default();
    let (status, findings) = match &import.state {
        State::Checking => (ImportStatus::Checking, &nothing),
        State::Checked(findings) => (ImportStatus::Checked, &**findings),
        State::Registering(findings) => (ImportStatus::Registering, &**findings),
        State::Registered(_) => (ImportStatus::Registered, &nothing),
        State::Outdated => (ImportStatus::Outdated, &nothing),
        State::Failed => (ImportStatus::Failed, &nothing),
    };
    let people = match import.state {
        State::Registered(count) => count,
        _ => findings.people(),
    };
    let problems = findings.problems.iter().map(|(line, field, problem)| {
        let repeat = findings.repeats.get(&(*line, *field)).filter(|_| *problem == Problem::Repeated);
        ImportProblem {
            line: *line,
            field: (*field).to_string(),
            problem: problem.name().to_string(),
            same_as: repeat.map(|own| own.line),
            repeats: repeat.map(|own| own.count),
        }
    });
    Ok(Json(ImportResponse {
        id,
        status,
        total: import.total,
        checked: import.checked,
        people,
        problems: problems.collect(),
        returning: findings.returning.clone(),
    }))
}

/// Tell what a file needs.
#[vespera::route(get, tags = ["members"])]
pub async fn member_import_rules(
    Extension(db): Extension<DatabaseConnection>,
    Extension(current): Extension<CurrentUser>,
) -> Result<Json<ImportRulesResponse>, PluginError> {
    current.require_staff()?;
    let settings = MemberSettings::read(&db).await?;
    Ok(Json(ImportRulesResponse {
        usernames: settings.usernames,
        most_rows: MOST_ROWS,
        has_reset_url: !settings.reset_url.is_empty(),
    }))
}

/// Begin to check the rows of a file. Nobody is registered yet.
#[vespera::route(post, tags = ["members"])]
pub async fn start_member_import(
    Extension(db): Extension<DatabaseConnection>,
    Extension(current): Extension<CurrentUser>,
    Json(request): Json<StartImportRequest>,
) -> Result<Json<ImportResponse>, PluginError> {
    current.require_staff()?;
    if request.rows.is_empty() {
        return Err(PluginError::bad_request("There is nobody in the file").with_code("NOBODY"));
    }
    if request.rows.len() > MOST_ROWS {
        return Err(PluginError::bad_request(format!("A file has at most {MOST_ROWS} rows"))
            .with_code("TOO_MANY_ROWS"));
    }
    importing::needs_page(&MemberSettings::read(&db).await?)?;
    let id = importing::start(db, current.sub.clone(), request.rows);
    shown(id, &current.sub)
}

/// Tell how far a file is.
#[vespera::route(get, path = "/{id}", tags = ["members"])]
pub async fn read_member_import(
    Extension(current): Extension<CurrentUser>,
    Path(id): Path<String>,
) -> Result<Json<ImportResponse>, PluginError> {
    current.require_staff()?;
    shown(id, &current.sub)
}

/// Check the same file again, after someone in it has joined.
#[vespera::route(post, path = "/{id}/check", tags = ["members"])]
pub async fn check_member_import(
    Extension(db): Extension<DatabaseConnection>,
    Extension(current): Extension<CurrentUser>,
    Path(id): Path<String>,
) -> Result<Json<ImportResponse>, PluginError> {
    current.require_staff()?;
    importing::start_again(db, &id, &current.sub)?;
    shown(id, &current.sub)
}

/// Register everyone whose row is right, or nobody if something goes wrong. Asking twice does
/// it once.
#[vespera::route(post, path = "/{id}/register", tags = ["members"])]
pub async fn register_member_import(
    Extension(events): Extension<EventBus>,
    Extension(current): Extension<CurrentUser>,
    Path(id): Path<String>,
) -> Result<Json<ImportResponse>, PluginError> {
    current.require_staff()?;
    importing::register(events, &id, &current.sub).await?;
    shown(id, &current.sub)
}

/// Stop the check, and forget the file. What is registered stays.
#[vespera::route(delete, path = "/{id}", tags = ["members"])]
pub async fn forget_member_import(
    Extension(current): Extension<CurrentUser>,
    Path(id): Path<String>,
) -> Result<Json<ForgetImportResponse>, PluginError> {
    current.require_staff()?;
    importing::forget(&id, &current.sub);
    Ok(Json(ForgetImportResponse { forgotten: true }))
}
