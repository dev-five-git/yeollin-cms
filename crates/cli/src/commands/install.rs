//! Installs the packages of the assembled frontend.
//!
//! The template asks for ranges of versions, and its directory is made anew for every build.
//! Without a lockfile the same commit would get other packages a week later, so the one that
//! bun writes is kept next to the application.

use std::path::Path;
use std::process::Stdio;

use anyhow::{Context, Result};
use tokio::fs;
use tracing::info;

use super::bun_command;

/// Belongs in the repository of the application, like `Cargo.lock`.
const LOCKFILE: &str = "yeollin.lock";

/// Install what `app_dir/yeollin.lock` says, and write there what is new.
///
/// With `locked`, a lockfile that is missing or does not fit is an error instead.
pub async fn install_frontend(app_dir: &Path, output_dir: &Path, locked: bool) -> Result<()> {
    let kept = app_dir.join(LOCKFILE);
    let used = output_dir.join("bun.lock");
    let before = fs::read(&kept).await.ok();
    match &before {
        Some(lock) => fs::write(&used, lock).await?,
        None if locked => anyhow::bail!(
            "{} is missing. Build once without `--locked` and commit it.",
            kept.display()
        ),
        // Left by an earlier run, whose lockfile someone has deleted to get newer versions.
        None if used.is_file() => fs::remove_file(&used).await?,
        None => {}
    }

    info!("Installing frontend dependencies...");
    let mut command = bun_command();
    command.current_dir(output_dir).arg("install");
    if locked {
        command.arg("--frozen-lockfile");
    }
    let status = command
        .stdout(Stdio::inherit())
        .stderr(Stdio::inherit())
        .status()
        .await
        .context("Failed to run bun install")?;
    if !status.success() {
        if locked {
            anyhow::bail!(
                "bun install failed. If {LOCKFILE} is out of date, build once without `--locked` and commit it."
            );
        }
        anyhow::bail!("bun install failed");
    }

    let after = fs::read(&used).await.context("bun install wrote no bun.lock")?;
    if before.as_ref() != Some(&after) {
        fs::write(&kept, after).await?;
        info!("Wrote {}. Commit it to get the same versions again.", kept.display());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::{install_frontend, LOCKFILE};
    use std::fs;

    /// An assembled frontend that needs a package which is on this disk, so no network.
    fn assembled(version: &str) -> tempfile::TempDir {
        let root = tempfile::tempdir().unwrap();
        let write = |path: &str, content: &str| {
            let path = root.path().join(path);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, content).unwrap();
        };
        write("part/package.json", &format!(r#"{{"name":"part","version":"{version}"}}"#));
        write("out/package.json", r#"{"name":"out","dependencies":{"part":"file:../part"}}"#);
        root
    }

    #[tokio::test]
    async fn versions_are_kept_next_to_the_application() {
        let root = assembled("1.0.0");
        let (app, out) = (root.path(), root.path().join("out"));
        let kept = app.join(LOCKFILE);

        let refused = install_frontend(app, &out, true).await.unwrap_err().to_string();
        assert!(refused.contains("is missing"), "{refused}");
        assert!(!out.join("node_modules").exists());

        install_frontend(app, &out, false).await.unwrap();
        let first = fs::read_to_string(&kept).unwrap();
        assert!(first.contains("part"), "{first}");

        // The next build starts with an empty directory.
        fs::remove_file(out.join("bun.lock")).unwrap();
        fs::remove_dir_all(out.join("node_modules")).unwrap();
        install_frontend(app, &out, true).await.unwrap();
        assert_eq!(fs::read_to_string(&kept).unwrap(), first);
        assert_eq!(fs::read_to_string(out.join("bun.lock")).unwrap(), first);

        // Another plugin brings another package, which nobody has locked.
        fs::create_dir(app.join("more")).unwrap();
        fs::write(app.join("more/package.json"), r#"{"name":"more","version":"1.0.0"}"#).unwrap();
        let both = r#"{"name":"out","dependencies":{"part":"file:../part","more":"file:../more"}}"#;
        fs::write(out.join("package.json"), both).unwrap();
        let refused = install_frontend(app, &out, true).await.unwrap_err().to_string();
        assert!(refused.contains("out of date"), "{refused}");
        assert_eq!(fs::read_to_string(&kept).unwrap(), first);
        install_frontend(app, &out, false).await.unwrap();
        assert!(fs::read_to_string(&kept).unwrap().contains("more"));
    }
}
