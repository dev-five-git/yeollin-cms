//! Questions of visitors, which administrators answer by mail.

mod audit;
mod mails;
pub mod models;
pub mod routes;
mod state;

use yeollin_plugin::SubscriberRegistration;

pub(crate) const PLUGIN_NAME: &str = "inquiries";

yeollin_plugin::yeollin_plugin! {
    name: "inquiries",
    author: "DevFive",
    title: "Inquiries",
    title_ko: "1:1 문의",
    description: "Takes questions of visitors, and answers them by mail.",
    description_ko: "방문자의 문의를 받고 메일로 답변합니다.",
    runtime_storage: true,
    personal_data: true,
    needs: ["mail"],
    mails: [mails::received(), mails::reply()],
    subscribers: [SubscriberRegistration::inline(
        "forget members",
        ["members.erased"],
        |event, db| Box::pin(state::forget_member(event, db)),
    )],
}
