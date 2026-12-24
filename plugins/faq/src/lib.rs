//! Questions that visitors ask again and again, with their answers. Administrators put
//! them into categories and in order.

mod audit;
mod category;
pub mod models;
mod question;
mod response;
pub mod routes;
mod trash;

use sea_orm::DatabaseConnection;

pub(crate) const PLUGIN_NAME: &str = "faq";

yeollin_plugin::yeollin_plugin! {
    name: "faq",
    author: "DevFive",
    title: "FAQ",
    title_ko: "FAQ",
    description: "Shows frequent questions and their answers on your site, by category.",
    description_ko: "자주 묻는 질문과 답변을 분류해서 사이트에 보여 줍니다.",
    public_api_routes: ["/public"],
    own_content: [question::content()],
    on_init: initialize,
    trash: [trash::questions()],
}

async fn initialize(db: DatabaseConnection) -> anyhow::Result<()> {
    vespertide::vespertide_migration!(&db).await?;
    Ok(())
}

pub use models::{question_categories, questions};
pub use question::QuestionFields;
