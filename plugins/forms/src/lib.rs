//! Public forms with a privacy-conscious administrator submission inbox.

mod fields;
pub mod models;
pub mod routes;
mod submit;
mod uploads;
mod widgets;

pub(crate) const PLUGIN_NAME: &str = "forms";

yeollin_plugin::yeollin_plugin! {
    name: "forms",
    author: "DevFive",
    description: "Public forms and administrator submission inbox",
    public_api_routes: ["/public", "/submit", "/submit-files"],
    runtime_storage: true,
    request_body_limit: uploads::REQUEST_BODY_BYTES,
    widgets: [widgets::new_responses(), widgets::response_trend()],
}

pub use models::{definition, submission};
