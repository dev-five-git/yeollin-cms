//! Banners. Administrators name the places of the site that show them, and say from
//! which day to which day each one is there.

mod audit;
mod banner;
pub mod models;
mod position;
mod response;
pub mod routes;
mod trash;
mod visibility;

use sea_orm::DatabaseConnection;
use yeollin_plugin::{AccountPlace, PluginJob};

pub(crate) const PLUGIN_NAME: &str = "banners";

yeollin_plugin::yeollin_plugin! {
    name: "banners",
    author: "DevFive",
    title: "Banners",
    title_ko: "배너",
    description: "Sets which images and links your site shows, by position and period.",
    description_ko: "사이트에 띄울 이미지와 링크를 위치와 기간별로 정합니다.",
    public_api_routes: ["/public"],
    needs_images: true,
    own_content: [banner::content()],
    on_init: initialize,
    trash: [trash::banners()],
    jobs: [PluginJob::new("visibility", visibility::PAUSE, visibility::watch)],
    accounts: [
        AccountPlace::column(banners::Column::StoppedBy),
        AccountPlace::column(banners::Column::OptionsEditedBy),
    ],
}

/// Nobody could make a banner without a position to put it in.
async fn initialize(db: DatabaseConnection) -> anyhow::Result<()> {
    vespertide::vespertide_migration!(&db).await?;
    Ok(position::make_first(&db).await?)
}

pub use banner::BannerFields;
pub use models::{banners, positions};
