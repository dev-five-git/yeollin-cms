//! Boards that administrators make while the site runs, such as notices or press
//! releases.

mod attachments;
mod audit;
mod board;
mod edits;
pub mod models;
mod options;
mod post;
mod post_response;
mod review;
pub mod routes;
mod trash;
mod visibility;
mod widgets;

use sea_orm::DatabaseConnection;
use yeollin_plugin::{names, yeollin_core::content_index, AccountPlace, NameTable, PluginJob};

pub(crate) const PLUGIN_NAME: &str = "boards";
/// The largest file that a board can take, and what surrounds it.
const REQUEST_BODY_BYTES: usize = 50 * 1024 * 1024 + 64 * 1024;

yeollin_plugin::yeollin_plugin! {
    name: "boards",
    author: "DevFive",
    title: "Boards",
    title_ko: "게시판",
    description: "Makes boards such as notices, and sets what their posts can have.",
    description_ko: "공지사항 같은 게시판을 만들고, 글에 쓸 기능을 정합니다.",
    set_up: [
        yeollin_plugin::SetUpStep::required(
            "Make a board. Posts go into one.",
            "게시판을 만듭니다. 글은 게시판 안에 씁니다.",
        )
        .at("/boards/settings"),
    ],
    public_api_routes: ["/public", "/public/posts", "/public/post", "/public/file"],
    runtime_storage: true,
    request_body_limit: REQUEST_BODY_BYTES,
    own_content: [post::content()],
    on_init: initialize,
    widgets: [widgets::review_requests(), widgets::post_trend()],
    shortcuts: [widgets::new_post()],
    trash: [trash::boards(), trash::posts()],
    names: [NameTable::of::<boards::Entity>(), NameTable::of::<categories::Entity>()],
    jobs: [
        PluginJob::new("visibility", visibility::PAUSE, visibility::watch),
        PluginJob::new("unsaved attachments", attachments::PAUSE, attachments::forget_unsaved),
    ],
    accounts: [
        AccountPlace::column(boards::Column::CreatedBy),
        AccountPlace::column(posts::Column::OptionsEditedBy),
        AccountPlace::column(posts::Column::ReviewRequestedBy),
        AccountPlace::column(posts::Column::ReviewDecidedBy),
        AccountPlace::column(models::post_edits::Column::OptionsEditedBy),
        AccountPlace::column(models::attachments::Column::UploadedBy),
    ],
}

/// Sites search posts, also without the `search` plugin.
async fn initialize(db: DatabaseConnection) -> anyhow::Result<()> {
    vespertide::vespertide_migration!(&db).await?;
    content_index::create(db).await
}

pub use models::{boards, categories, old_slugs, posts};
pub use post::PostFields;
pub use visibility::PostStatus;
