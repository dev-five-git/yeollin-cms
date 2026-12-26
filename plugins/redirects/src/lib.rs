//! Permanent, administrator-managed redirects for retired page URLs.

mod address;
mod audit;
pub mod models;
pub mod routes;
mod upgrade;

yeollin_plugin::yeollin_plugin! {
    name: "redirects",
    author: "DevFive",
    title: "Redirects",
    title_ko: "리다이렉트",
    description: "Sends old addresses on the Yeollin CMS server to new ones.",
    description_ko: "열린 CMS 서버로 들어온 옛 주소를 새 주소로 보냅니다.",
    on_init: upgrade::initialize,
    redirect_resolver: routes::resolve_redirect,
    accounts: [yeollin_plugin::AccountPlace::column(models::rule::Column::CreatedBy)],
}

pub use models::rule;
