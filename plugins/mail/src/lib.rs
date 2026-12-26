//! Mails of every plugin.
//!
//! Others declare their templates and hand in mails, as `yeollin_plugin::Mailer` says. This
//! one knows the server for them, lets administrators change the words, and keeps a history.

mod audit;
mod deliver;
mod message;
pub mod models;
pub mod routes;
mod server;
mod smtp;
mod template;
mod widgets;
mod words;

use sea_orm::DatabaseConnection;
use yeollin_plugin::{AccountPlace, MailCarrier, PluginJob, RestoreNote};

pub(crate) const PLUGIN_NAME: &str = "mail";

yeollin_plugin::yeollin_plugin! {
    name: "mail",
    author: "DevFive",
    title: "Mail",
    title_ko: "메일",
    description: "Connects a mail server, and manages what mails say and which were sent.",
    description_ko: "메일 서버를 연결하고, 메일 문구와 발송 이력을 관리합니다.",
    set_up: [
        yeollin_plugin::SetUpStep::required(
            "Connect a mail server. No mail goes out before that.",
            "메일 서버를 연결합니다. 그 전에는 메일이 나가지 않습니다.",
        )
        .at("/mail/settings"),
    ],
    own_content: [template::content()],
    on_init: initialize,
    personal_data: true,
    takes_mail: MailCarrier {
        take: message::take,
        forget: message::forget,
        state: server::state,
    },
    jobs: [PluginJob::new("waiting mails", deliver::PAUSE, deliver::run)],
    after_restore: message::after_restore,
    needs_key: RestoreNote::new(
        20,
        "Mails stop. Enter the password of the mail server again.",
        "메일이 멈춥니다. 메일 비밀번호를 다시 넣으면 됩니다.",
    ),
    widgets: [widgets::failed_mails()],
    accounts: [AccountPlace::column(models::servers::Column::UpdatedBy)],
}

async fn initialize(db: DatabaseConnection) -> anyhow::Result<()> {
    vespertide::vespertide_migration!(&db).await?;
    Ok(())
}

pub use message::stop_waiting;
pub use template::MailFields;
