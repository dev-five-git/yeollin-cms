//! Popups. Administrators say from which day to which day each one is on the site, and
//! how the site shows several of them.

mod audit;
pub mod models;
mod popup;
mod response;
pub mod routes;
mod settings;
mod trash;
mod visibility;

use sea_orm::DatabaseConnection;
use yeollin_plugin::{AccountPlace, PluginJob};

pub(crate) const PLUGIN_NAME: &str = "popups";

yeollin_plugin::yeollin_plugin! {
    name: "popups",
    author: "DevFive",
    title: "Popups",
    title_ko: "팝업",
    description: "Sets which notices open for your visitors, by period.",
    description_ko: "방문자에게 띄울 안내 창을 기간별로 정합니다.",
    settings: PopupsSettings,
    public_api_routes: ["/public"],
    own_content: [popup::content()],
    on_init: initialize,
    trash: [trash::popups()],
    jobs: [PluginJob::new("visibility", visibility::PAUSE, visibility::watch)],
    accounts: [
        AccountPlace::column(popups::Column::StoppedBy),
        AccountPlace::column(popups::Column::OptionsEditedBy),
    ],
}

async fn initialize(db: DatabaseConnection) -> anyhow::Result<()> {
    vespertide::vespertide_migration!(&db).await?;
    Ok(())
}

pub use models::popups;
pub use popup::{PopupFields, PopupKind};
pub use settings::PopupsSettings;
