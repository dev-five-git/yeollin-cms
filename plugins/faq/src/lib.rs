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
use yeollin_plugin::{AccountPlace, NameTable};

pub(crate) const PLUGIN_NAME: &str = "faq";

yeollin_plugin::yeollin_plugin! {
    name: "faq",
    author: "DevFive",
    title: "FAQ",
    title_ko: "FAQ",
    description: "Manages frequent questions and answers by category, and sets their order.",
    description_ko: "자주 묻는 질문과 답변을 분류별로 쓰고 순서를 정합니다.",
    public_api_routes: ["/public"],
    own_content: [question::content()],
    on_init: initialize,
    trash: [trash::questions()],
    names: [NameTable::of::<question_categories::Entity>()],
    accounts: [AccountPlace::column(questions::Column::OptionsEditedBy)],
}

async fn initialize(db: DatabaseConnection) -> anyhow::Result<()> {
    vespertide::vespertide_migration!(&db).await?;
    Ok(())
}

pub use models::{question_categories, questions};
pub use question::QuestionFields;
