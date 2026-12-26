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

/// Whether the folder has the backups of another server, which this one must leave alone.
async fn is_of_another(backups: &Backups) -> bool {
    matches!(backups.claim().await, Err(BackupError::FolderOfAnother))
}

pub(crate) async fn list(context: BackupsContext) -> anyhow::Result<()> {
    let backups = context.site.backups;
    let damaged = backups.record().await?.damaged;
    let whose = if is_of_another(&backups).await { " of another server" } else { "" };
    let all = backups.clone().of_any_server().list().await;
    let all = all.map_err(|error| explain(error, &backups))?;
    println!("Backups{whose} in {}:", backups.folder().display());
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
    let (backups, args) = (context.site.backups, context.args);
    let folder = backups.folder().display();
    if backups.claim().await.is_ok() {
        println!("{folder} belongs to this server.");
        return Ok(());
    }
    // It may also be empty, if its disk is a new one.
    let all = backups.clone().of_any_server().list().await.unwrap_or_default();
    if let Some(latest) = all.first() {
        let count = all.len();
        println!("{folder} has the backups of another server: {count}, and this is the latest.");
        println!("{}", describe(latest));
        println!("- Go back to one of them first, with `backup restore <ID> --yes`. That works without taking over the folder. Otherwise the next automatic backup has what this server has now, and backups that are older than 30 days are deleted after it.");
    } else {
        println!("{folder} has no backups.");
    }
    println!("- Make sure that no other server uses the folder, as each one deletes old backups.");
    if !args.iter().any(|arg| arg == "--yes") {
        println!("Nothing has changed yet. Add --yes to take over the folder.");
        return Ok(());
    }
    backups.take_over().await?;
    println!("The folder belongs to this server now.");
    Ok(())
}

pub(crate) async fn restore(context: BackupsContext) -> anyhow::Result<()> {
    let BackupsContext { mut site, seal, args } = context;
    let is_sure = args.iter().any(|arg| arg == "--yes");
    let Some(what) = args.iter().find(|arg| !arg.starts_with("--")) else {
        anyhow::bail!("name a file, or the ID of a backup that `backup list` shows");
    };
    let is_file = Path::new(what).is_file();
    let is_of_another = !is_file && is_of_another(&site.backups).await;
    if is_of_another {
        // The folder stays as it is until someone takes it over.
        site.backups = site.backups.of_any_server();
    }
    let backups = &site.backups;
    let found = if is_file { backups.unpack(Path::new(what)).await } else { backups.find(what).await };
    let backup = found.map_err(|error| explain(error, backups))?;
    println!("{}", describe(&backup));
    let is_from_here = backups.is_from_here(&backup).await?;
    for warning in warnings(&backup, backups, seal.as_ref(), is_from_here) {
        println!("- {warning}");
    }
    if !is_sure {
        println!("Nothing has changed yet. Add --yes to go back to this backup.");
        return Ok(());
    }
    site.plan(&backup.id, None, seal.as_ref()).await.map_err(|error| explain(error, backups))?;
    println!("Everything is ready. Start the server again within a day, and it goes back to this backup. After that the site stays as it is.");
    if is_of_another {
        println!("Look whether everything is there, and run `backup use-folder` after that. Until then this server makes no backups.");
    } else {
        println!("What the site has until then stays as a backup of its own.");
    }
    Ok(())
}

/// What someone should know before it is too late.
fn warnings(
    backup: &Backup,
    backups: &Backups,
    seal: Option<&Seal>,
    is_from_here: bool,
) -> Vec<String> {
    let mut warnings = vec!["Everything that the site has now is replaced, and everyone has to sign in again. Administrators, their passwords, and their roles are those of the backup.".to_string()];
    if !is_from_here {
        warnings.push("Another server has made this backup. Nobody knows here what was erased there after it, and that comes back, as does consent that members have withdrawn. If that server still works, make a new backup there right before you move, and bring that one.".to_string());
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
        BackupError::FolderRefused => format!("the account that runs this may not read or write {folder}"),
        BackupError::Newer => "a newer version of the application has made it. Upgrade this server, and try again".to_string(),
        BackupError::NoRoom(room) => format!("there is not enough room: {} MB are free, and {} MB are needed", room.free / MB, room.needed.div_ceil(MB)),
        BackupError::PreviousWaits(room) => {
            let why = match room {
                Some(room) => format!("There is not enough room: {} MB are free, and {} MB are needed.", room.free / MB, room.needed.div_ceil(MB)),
                None => format!("Make sure that {folder} is there and has room, and that JWT_SECRET is set."),
            };
            format!("what the site had before the last restore has no backup yet, and this would delete it. {why}")
        }
        BackupError::Unknown => "there is no such file, and no backup with this ID".to_string(),
        _ => return error.into(),
    };
    anyhow::anyhow!(help)
}
