//! Public forms with a privacy-conscious administrator submission inbox.

mod fields;
mod mails;
pub mod models;
pub mod routes;
mod submit;
mod uploads;
mod widgets;

pub(crate) const PLUGIN_NAME: &str = "forms";

yeollin_plugin::yeollin_plugin! {
    name: "forms",
    author: "DevFive",
    title: "Forms",
    title_ko: "폼",
    description: "Takes inquiries and applications from visitors and manages the responses.",
    description_ko: "방문자에게 문의나 신청을 받고 응답을 관리합니다.",
    public_api_routes: ["/public", "/submit", "/submit-files"],
    runtime_storage: true,
    personal_data: true,
    request_body_limit: uploads::REQUEST_BODY_BYTES,
    widgets: [widgets::new_responses(), widgets::response_trend()],
    mails: [mails::received()],
}

pub use models::{definition, submission};
