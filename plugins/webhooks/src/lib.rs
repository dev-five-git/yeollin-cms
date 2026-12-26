//! Signed event webhooks with SSRF-safe delivery.

mod audit;
mod delivery;
pub mod models;
mod outgoing;
mod routes;

use std::time::Duration;

use yeollin_plugin::{PluginJob, RestoreNote, SubscriberRegistration};

const A_DAY: Duration = Duration::from_secs(24 * 60 * 60);

yeollin_plugin::yeollin_plugin! {
    name: "webhooks",
    author: "DevFive",
    title: "Webhooks",
    title_ko: "웹훅",
    description: "Tells other services when something is saved or published.",
    description_ko: "저장이나 게시 같은 일이 생기면 다른 서비스에 알립니다.",
    on_init: delivery::initialize,
    subscribers: [
        SubscriberRegistration::inline(
            "note-receivers",
            outgoing::SOURCES,
            delivery::note_receivers,
        ),
        SubscriberRegistration::deferred_with_seal(
            "deliver",
            outgoing::SOURCES,
            delivery::deliver_event,
        ),
    ],
    jobs: [PluginJob::new("seal secrets", A_DAY, delivery::seal_secrets)],
    after_restore: delivery::after_restore,
    needs_key: RestoreNote::new(
        30,
        "Webhooks stop. Enter their signing secrets again.",
        "웹훅이 멈춥니다. 웹훅 서명 비밀값을 다시 넣으면 됩니다.",
    ),
}
