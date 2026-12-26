//! What someone does on the server, where the screen cannot help: bringing a backup from
//! another server, and going back to one if the site does not start.

use std::path::Path;

use yeollin_plugin::{
    yeollin_core::{Backup, BackupError, BackupKind, Backups, Seal},
    BackupsContext,
};

const MB: u64 = 1024 * 1024;

fn describe(backup: &Backup) -> String {
    let kind = match backup.kind {
        BackupKind::Automatic => "automatic",
        BackupKind::Manual => "manual",
        BackupKind::BeforeRestore => "before a restore",
    };
    let made = backup.made_at.to_rfc3339_opts(chrono::SecondsFormat::Secs, true);
    format!("{}  {made}  {kind}, {} MB", backup.id, backup.size().div_ceil(MB))
}

pub(crate) async fn list(context: BackupsContext) -> anyhow::Result<()> {
    let backups = context.site.backups;
    let damaged = backups.record().await?.damaged;
    let all = backups.list().await.map_err(|error| explain(error, &backups))?;
    println!("Backups in {}:", backups.folder().display());
    for backup in &all {
        let mark = if damaged.contains(&backup.id) { ", damaged" } else { "" };
        println!("{}{mark}", describe(backup));
    }
    if all.is_empty() {
        println!("There are none.");
    }
    Ok(())
}

pub(crate) async fn use_folder(context: BackupsContext) -> anyhow::Result<()> {
    let backups = context.site.backups;
    backups.take_over().await?;
    println!("{} belongs to this server now. Make sure that no other server uses it, as each one deletes old backups.", backups.folder().display());
    Ok(())
}

pub(crate) async fn restore(context: BackupsContext) -> anyhow::Result<()> {
    let BackupsContext { site, seal, args } = context;
    let is_sure = args.iter().any(|arg| arg == "--yes");
    let Some(what) = args.iter().find(|arg| !arg.starts_with("--")) else {
        anyhow::bail!("name a file, or the ID of a backup that `backup list` shows");
    };
    let backups = &site.backups;
    let is_file = Path::new(what).is_file();
    let found = if is_file { backups.unpack(Path::new(what)).await } else { backups.find(what).await };
    let backup = found.map_err(|error| explain(error, backups))?;
    println!("{}", describe(&backup));
    for warning in warnings(&backup, backups, seal.as_ref(), is_file) {
        println!("- {warning}");
    }
    if !is_sure {
        println!("Nothing has changed yet. Add --yes to go back to this backup.");
        return Ok(());
    }
    site.plan(&backup.id, None).await.map_err(|error| explain(error, backups))?;
    println!("Everything is ready. Start the server again now, and it goes back to this backup.");
    println!("What the site has until then stays as a backup of its own.");
    Ok(())
}

/// What someone should know before it is too late.
fn warnings(
    backup: &Backup,
    backups: &Backups,
    seal: Option<&Seal>,
    is_file: bool,
) -> Vec<String> {
    let mut warnings = vec!["Everything that the site has now is replaced, and everyone has to sign in again. Administrators, their passwords, and their roles are those of the backup.".to_string()];
    if is_file {
        warnings.push("If the backup is from another server, nobody knows here what was erased after it was made. That comes back. Make a new backup there right before you move.".to_string());
    }
    match seal {
        Some(seal) if backup.has_key_of(seal) => {}
        Some(_) => warnings.push("JWT_SECRET is not the one of that time. If you know it, set it first. Otherwise nobody can use the stored secrets: mails, webhooks, and social sign-in stop until you enter theirs again, and administrators need a recovery code or `auth recover-admin` to sign in.".to_string()),
        None => warnings.push("JWT_SECRET is not set here, so this command cannot tell whether it is the one of that time. The stored secrets only work with the same one.".to_string()),
    }
    let missing: Vec<_> =
        backups.missing_plugins(backup).iter().map(|plugin| plugin.title.as_str()).collect();
    if !missing.is_empty() {
        warnings.push(format!("This application does not have: {}. Their data stays, but nobody sees it, and nothing in it is erased once its period is over.", missing.join(", ")));
    }
    warnings
}

fn explain(error: BackupError, backups: &Backups) -> anyhow::Error {
    let folder = backups.folder().display();
    let help = match &error {
        BackupError::FolderMissing => format!("{folder} is empty. Is its disk connected?"),
        BackupError::FolderOfAnother => format!("{folder} has the backups of another server. If that one is gone, run `backup use-folder`"),
        BackupError::Newer => "a newer version of the application has made it. Upgrade this server, start it once, and try again".to_string(),
        BackupError::NoRoom(room) => format!("there is not enough room: {} MB are free, and {} MB are needed", room.free / MB, room.needed.div_ceil(MB)),
        BackupError::Unknown => "there is no such file, and no backup with this ID".to_string(),
        _ => return error.into(),
    };
    anyhow::anyhow!(help)
}
