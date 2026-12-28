//! Public forms with a privacy-conscious administrator submission inbox.

mod fields;
mod keeping;
mod mails;
pub mod models;
pub mod routes;
mod submit;
mod widgets;

pub(crate) const PLUGIN_NAME: &str = "forms";

use yeollin_plugin::{uploads, AccountPlace, PluginJob, RestoreNote};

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
    disposals: [keeping::kind()],
    jobs: [PluginJob::new("erase-responses", keeping::PAUSE, keeping::run)],
    after_restore: keeping::erase_again,
    stays_erased: RestoreNote::new(20, "deleted forms and their responses", "지운 폼과 폼 응답"),
    accounts: [
        AccountPlace::column(definition::Column::CreatedBy),
        AccountPlace::json(definition::Column::Edits, &["editedBy"]),
        AccountPlace::column(models::deletion::Column::DeletedBy),
    ],
}

pub use models::{definition, submission};
