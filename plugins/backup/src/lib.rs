//! Backups of the whole site, and going back to one.
//!
//! The framework copies and replaces the database and the files. This plugin decides when, lets
//! administrators do it, and tells them what comes of it.

mod audit;
mod automatic;
mod commands;
pub mod routes;
mod schedule;
mod settings;
mod widgets;

use yeollin_plugin::{
    yeollin_core::{latest_restore, Erasure},
    JobContext, PluginCommand,
};

pub(crate) const PLUGIN_NAME: &str = "backup";

yeollin_plugin::yeollin_plugin! {
    name: "backup",
    author: "DevFive",
    title: "Backup & restore",
    title_ko: "백업·복원",
    description: "Makes backups of the database and the files, and goes back to one.",
    description_ko: "DB와 올린 파일을 함께 백업하고, 백업한 때로 되돌립니다.",
    set_up: [
        yeollin_plugin::SetUpStep::optional(
            "Set `YEOLLIN_BACKUP_DIR` on the server to a folder on another disk. Backups are on the disk of the site before that.",
            "서버의 `YEOLLIN_BACKUP_DIR`에 다른 디스크의 폴더를 적습니다. 그 전에는 백업이 사이트와 같은 디스크에 있습니다.",
        ),
    ],
    runtime_storage: true,
    personal_data: true,
    widgets: [widgets::failed_backups()],
    jobs: [automatic::job()],
    after_restore: note_restore,
    commands: [
        PluginCommand::on_backups(
            "list",
            "Show the backups of this server with their IDs",
            commands::list,
        ),
        PluginCommand::on_backups(
            "restore",
            "<file or ID> [--yes]  Go back to a backup, also to one of another server",
            commands::restore,
        ),
        PluginCommand::on_backups(
            "use-folder",
            "[--yes]  Take over the folder with the backups of a server that is gone",
            commands::use_folder,
        ),
    ],
}

/// The log is as old as the backup, so only this tells that someone went back to it.
async fn note_restore(context: JobContext, _: Vec<Erasure>) -> anyhow::Result<()> {
    if let Some((made_at, actor)) = latest_restore(&context.db).await? {
        let mut transaction = context.events.begin().await?;
        let made_at = made_at.to_rfc3339();
        transaction.emit(&audit::BackupRestored { actor, made_at }).await?;
        transaction.commit().await?;
    }
    Ok(())
}
