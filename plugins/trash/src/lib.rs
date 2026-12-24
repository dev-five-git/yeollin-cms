//! Screen and API for what people deleted. The framework keeps the items themselves
//! and deletes them for good when their time is over.

pub mod routes;

yeollin_plugin::yeollin_plugin! {
    name: "trash",
    author: "DevFive",
    title: "Trash",
    title_ko: "휴지통",
    description: "Keeps what people delete for 30 days and restores it.",
    description_ko: "지운 항목을 30일 동안 보관하고 복원합니다.",
    runtime_storage: true,
    restores_trash: true,
}
