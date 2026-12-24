//! Boards that administrators make while the site runs, such as notices or press
//! releases.

mod audit;
mod board;
pub mod models;
mod names;
pub mod routes;
mod trash;

yeollin_plugin::yeollin_plugin! {
    name: "boards",
    author: "DevFive",
    title: "Boards",
    title_ko: "게시판",
    description: "Makes boards such as notices, and sets what their posts can have.",
    description_ko: "공지사항 같은 게시판을 만들고, 글에 쓸 기능을 정합니다.",
    trash: [trash::kind()],
    frontend: false,
}

pub use models::{boards, categories, old_slugs};
