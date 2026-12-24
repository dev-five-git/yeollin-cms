//! Public forms with a privacy-conscious administrator submission inbox.

mod fields;
pub mod models;
pub mod routes;
mod widgets;

yeollin_plugin::yeollin_plugin! {
    name: "forms",
    author: "DevFive",
    description: "Public forms and administrator submission inbox",
    public_api_routes: ["/public", "/submit"],
    widgets: [widgets::new_responses(), widgets::response_trend()],
}

pub use models::{definition, submission};
