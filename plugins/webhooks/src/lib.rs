//! Signed event webhooks with SSRF-safe delivery.

mod audit;
mod delivery;
pub mod models;
mod outgoing;
mod routes;

use yeollin_plugin::SubscriberRegistration;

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
        SubscriberRegistration::deferred("deliver", outgoing::SOURCES, delivery::deliver_event),
    ],
}
