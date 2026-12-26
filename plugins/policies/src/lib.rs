//! Terms of service, privacy policies, and the like.
//!
//! Each kind has versions that take effect on a day. Nobody can change a version from
//! then on, and the one before it stays for the record.

mod audit;
mod kind;
pub mod models;
mod outline;
mod policy;
mod response;
pub mod routes;
mod start;
mod trash;

use sea_orm::{ConnectionTrait, DatabaseConnection, DbBackend, Statement};
use yeollin_plugin::{AccountPlace, NameTable, PluginJob};

pub(crate) const PLUGIN_NAME: &str = "policies";

yeollin_plugin::yeollin_plugin! {
    name: "policies",
    author: "DevFive",
    title: "Policies",
    title_ko: "약관·방침",
    description: "Manages policies by version, and sets when each takes effect.",
    description_ko: "약관과 방침을 버전별로 쓰고 시행일을 정합니다.",
    set_up: [
        yeollin_plugin::SetUpStep::required(
            "Write the terms and the privacy policy, and choose the day when they take effect. The public API does not have them before that.",
            "이용약관과 개인정보처리방침을 쓰고 시행일을 정합니다. 그 전에는 공개 API로 나가지 않습니다.",
        )
        .at("/policies"),
    ],
    public_api_routes: ["/public", "/public/policy"],
    own_content: [policy::content()],
    on_init: initialize,
    trash: [trash::kinds(), trash::versions()],
    names: [NameTable::of::<kinds::Entity>()],
    jobs: [PluginJob::new("effective versions", start::PAUSE, start::watch)],
    accounts: [AccountPlace::column(versions::Column::OptionsEditedBy)],
}

/// The kinds that most sites need are only there at the very beginning, so that they do
/// not come back once someone has deleted them.
async fn initialize(db: DatabaseConnection) -> anyhow::Result<()> {
    let known = "SELECT 1 FROM sqlite_master WHERE type = 'table' AND name = 'policies_kinds'";
    let known = db.query_one_raw(Statement::from_string(DbBackend::Sqlite, known)).await?;
    vespertide::vespertide_migration!(&db).await?;
    if known.is_none() {
        kind::make_first(&db).await?;
    }
    Ok(())
}

pub use models::{kinds, versions};
pub use outline::{policy_outlines, PolicyOutline, VersionOutline};
pub use policy::PolicyFields;
