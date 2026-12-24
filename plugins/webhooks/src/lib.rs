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
    description: "Signed event webhooks with SSRF-safe delivery",
    subscribers: [SubscriberRegistration::deferred(
        "deliver",
        outgoing::SOURCES,
        delivery::deliver_event,
    )],
}
