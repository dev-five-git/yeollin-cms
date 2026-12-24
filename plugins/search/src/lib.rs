//! Finds content by what is written in it, in every language of the site.

mod excerpt;
mod routes;

yeollin_plugin::yeollin_plugin! {
    name: "search",
    author: "DevFive",
    title: "Content search",
    title_ko: "콘텐츠 검색",
    description: "Finds the titles and text of all content.",
    description_ko: "모든 콘텐츠의 제목과 내용을 찾습니다.",
    needs_content: true,
    on_init: yeollin_plugin::yeollin_core::content_index::create,
}
