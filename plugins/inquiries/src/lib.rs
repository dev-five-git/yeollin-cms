//! Questions of visitors, which administrators answer by mail.

mod audit;
mod erasing;
mod finding;
mod keeping;
mod mails;
pub mod models;
pub mod routes;
mod settings;
mod state;
mod submit;
mod widgets;

use yeollin_plugin::{uploads, AccountPlace, PluginJob, RestoreNote, SubscriberRegistration};

use settings::InquirySettings;

pub(crate) const PLUGIN_NAME: &str = "inquiries";

yeollin_plugin::yeollin_plugin! {
    name: "inquiries",
    author: "DevFive",
    title: "Inquiries",
    title_ko: "1:1 문의",
    description: "Takes questions of visitors, and answers them by mail.",
    description_ko: "방문자의 문의를 받고 메일로 답변합니다.",
    set_up: [
        yeollin_plugin::SetUpStep::optional(
            "Enter who gets a mail about new inquiries.",
            "새 문의를 메일로 받을 사람을 넣습니다.",
        )
        .at("/inquiries/settings"),
        yeollin_plugin::SetUpStep::optional(
            "Read the text that people agree to. It is a standard one until you write your own.",
            "개인정보 동의 문구를 확인합니다. 직접 쓰기 전에는 기본 문구가 나갑니다.",
        )
        .at("/inquiries/settings"),
    ],
    settings: InquirySettings,
    settings_check: settings::check,
    public_api_routes: ["/public", "/public/submit", "/public/submit-files", "/public/mine"],
    request_body_limit: uploads::REQUEST_BODY_BYTES,
    runtime_storage: true,
    personal_data: true,
    needs: ["mail"],
    mails: [mails::received(), mails::reply()],
    widgets: [widgets::waiting(), widgets::inquiry_trend()],
    disposals: [keeping::kind()],
    jobs: [PluginJob::new("erase inquiries", keeping::PAUSE, keeping::run)],
    after_restore: erasing::erase_again,
    stays_erased: RestoreNote::new(30, "deleted inquiries", "지운 1:1 문의"),
    subscribers: [
        SubscriberRegistration::inline("forget members", ["members.erased"], |event, db| {
            Box::pin(state::forget_member(event, db))
        }),
        SubscriberRegistration::inline("leave open", ["auth.user.deleted"], |event, db| {
            Box::pin(state::leave_open(event, db))
        }),
    ],
    accounts: [
        AccountPlace::column(models::entries::Column::Assignee),
        AccountPlace::column(models::entries::Column::DraftBy),
        AccountPlace::column(models::replies::Column::Author),
        AccountPlace::column(models::notes::Column::Author),
        AccountPlace::event::<audit::AssigneeChanged>(&["from", "to"]),
    ],
}
