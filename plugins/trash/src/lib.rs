//! Screen and API for what people deleted. The framework keeps the items themselves
//! and deletes them for good when their time is over.

pub mod routes;

yeollin_plugin::yeollin_plugin! {
    name: "trash",
    author: "DevFive",
    title: "Trash",
    title_ko: "휴지통",
    description: "Keeps deleted pages and media for 30 days and restores them.",
    description_ko: "지운 페이지와 미디어를 30일 동안 보관하고 복원합니다.",
    runtime_storage: true,
    restores_trash: true,
}
