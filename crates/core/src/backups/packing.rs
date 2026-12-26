//! A backup as one file, to keep somewhere else or to bring to another server.
//!
//! It is a plain tar, so that people can look into it without this application. Everything in
//! it is in one folder, and `backup.json` comes first.

use std::{
    collections::BTreeSet,
    fs,
    io::{self, Read},
    path::{Path, PathBuf},
};

use tokio::io::{AsyncReadExt, AsyncWrite, AsyncWriteExt};

use super::{
    check_now, folder, in_background, inside, is_id, remove_folder, Backup, BackupError, Backups,
    FORMAT, MANIFEST, UNFINISHED,
};

const FOLDER: &str = "yeollin-backup";
const BLOCK: usize = 512;
/// Two empty blocks are the end.
const END: usize = 2 * BLOCK;
/// Longer names are in a block of their own, before the file.
const MAX_NAME: usize = 100;
const LONG_NAME: &str = "././@LongLink";
/// The most that octal digits can say. Larger numbers are binary.
const MAX_OCTAL: u64 = 0o77_777_777_777;
/// Nobody has so many files that their list is longer.
const MAX_MANIFEST: u64 = 512 * 1024 * 1024;

/// A backup on its way out.
pub struct Packed {
    /// Of all that [`Self::write`] writes.
    pub size: u64,
    parts: Vec<Part>,
}

struct Part {
    header: Vec<u8>,
    source: PathBuf,
    size: u64,
}

impl Packed {
    /// Fails if a file is not there anymore, as half a backup must not look like a whole one.
    pub async fn write(self, to: &mut (impl AsyncWrite + Unpin)) -> io::Result<()> {
        for part in self.parts {
            to.write_all(&part.header).await?;
            let mut file = tokio::fs::File::open(&part.source).await?.take(part.size);
            if tokio::io::copy(&mut file, to).await? != part.size {
                return Err(io::ErrorKind::UnexpectedEof.into());
            }
            to.write_all(&vec![0; padding(part.size)]).await?;
        }
        to.write_all(&[0; END]).await?;
        to.shutdown().await
    }
}

impl Backups {
    /// Everything of a backup in one file. It does not say whether the backup is damaged.
    pub async fn pack(&self, id: &str) -> Result<(Backup, Packed), BackupError> {
        self.claim().await?;
        let folder = self.folder_of(id)?;
        in_background(move || {
            let backup = super::read(&folder)?;
            let mut parts = vec![];
            let files = std::iter::once(&backup.database).chain(&backup.files);
            let names = std::iter::once(MANIFEST).chain(files.map(|file| file.path.as_str()));
            for name in names {
                let source = folder.join(inside(name)?);
                let size = fs::metadata(&source)?.len();
                let made = backup.made_at.timestamp();
                parts.push(Part { header: headers(&format!("{FOLDER}/{name}"), size, made), source, size });
            }
            let sizes = parts.iter().map(|part| {
                part.header.len() as u64 + part.size + padding(part.size) as u64
            });
            Ok((backup, Packed { size: sizes.sum::<u64>() + END as u64, parts }))
        })
        .await
    }

    /// Bring a packed backup into the folder. Nothing is there if it is damaged or not whole.
    pub async fn unpack(&self, archive: &Path) -> Result<Backup, BackupError> {
        self.claim_to_write().await?;
        let (own, archive) = (self.clone(), archive.to_path_buf());
        let unpacked = in_background(move || {
            let room = own.room_for(fs::metadata(&archive)?.len())?;
            let mut source = io::BufReader::new(fs::File::open(archive)?);
            let backup = first(&mut source)?;
            let last = own.folder.join(&backup.id);
            if last.is_dir() && check_now(&last, &|_| {}).is_ok() {
                return Ok((backup, None));
            }
            if !room.is_enough() {
                return Err(BackupError::NoRoom(room));
            }
            let unfinished = own.folder.join(format!("{UNFINISHED}{}", backup.id));
            let brought = own.bring_in(&mut source, &backup, &unfinished, &last);
            Ok((backup, Some((unfinished, brought))))
        });
        let (backup, brought) = unpacked.await?;
        if let Some((unfinished, Err(error))) = brought {
            remove_folder(unfinished).await?;
            return Err(error);
        }
        Ok(backup)
    }

    fn bring_in(
        &self,
        source: &mut impl Read,
        backup: &Backup,
        unfinished: &Path,
        last: &Path,
    ) -> Result<(), BackupError> {
        match fs::remove_dir_all(unfinished) {
            Err(error) if error.kind() != io::ErrorKind::NotFound => return Err(error.into()),
            _ => folder::make_private(unfinished)?,
        }
        let files = std::iter::once(&backup.database).chain(&backup.files);
        let mut left: BTreeSet<_> = files.map(|file| file.path.as_str()).collect();
        while let Some(Entry { name, size }) = next(source)? {
            // Whatever else is in there does not belong to it.
            if !left.remove(name.as_str()) {
                return Err(BackupError::Damaged(format!("{name} is not in its list")));
            }
            let to = unfinished.join(inside(&name)?);
            fs::create_dir_all(to.parent().expect("it is in a folder"))?;
            let mut file = fs::File::create(to)?;
            if io::copy(&mut source.take(size), &mut file)? != size {
                return Err(too_short());
            }
            file.sync_all()?;
            skip_padding(source, size)?;
        }
        folder::write(&unfinished.join(MANIFEST), backup)?;
        check_now(unfinished, &|_| {})?;
        // A damaged one of the same name gives way.
        match fs::remove_dir_all(last) {
            Err(error) if error.kind() != io::ErrorKind::NotFound => Err(error.into()),
            _ => Ok(fs::rename(unfinished, last)?),
        }
    }
}

fn padding(size: u64) -> usize {
    let over = (size % BLOCK as u64) as usize;
    if over == 0 { 0 } else { BLOCK - over }
}

fn headers(name: &str, size: u64, made: i64) -> Vec<u8> {
    let mut blocks = vec![];
    let mut short = name.as_bytes();
    if short.len() > MAX_NAME {
        let long = [short, &[0]].concat();
        let length = long.len() as u64;
        blocks.extend(header(LONG_NAME.as_bytes(), length, 0, b'L'));
        blocks.extend(long);
        blocks.resize(blocks.len() + padding(length), 0);
        short = &short[..MAX_NAME];
    }
    blocks.extend(header(short, size, made, b'0'));
    blocks
}

fn header(name: &[u8], size: u64, made: i64, kind: u8) -> [u8; BLOCK] {
    let mut block = [0; BLOCK];
    let mut put = |at: usize, text: &[u8]| block[at..at + text.len()].copy_from_slice(text);
    put(0, name);
    // Only its owner may read what someone unpacks.
    put(100, b"0000600\0");
    put(108, b"0000000\0");
    put(116, b"0000000\0");
    if size > MAX_OCTAL {
        put(124, &[0x80, 0, 0, 0]);
        put(128, &size.to_be_bytes());
    } else {
        put(124, format!("{size:011o}\0").as_bytes());
    }
    put(136, format!("{:011o}\0", made.max(0)).as_bytes());
    put(148, b"        ");
    put(156, &[kind]);
    put(257, b"ustar  \0");
    let sum = checksum(&block);
    block[148..156].copy_from_slice(format!("{sum:06o}\0 ").as_bytes());
    block
}

/// As if there were spaces in its own place.
fn checksum(block: &[u8; BLOCK]) -> u64 {
    let own = 148..156;
    let bytes = block.iter().enumerate();
    bytes.map(|(at, byte)| u64::from(if own.contains(&at) { b' ' } else { *byte })).sum()
}

struct Entry {
    /// Without the folder that everything is in.
    name: String,
    size: u64,
}

fn too_short() -> BackupError {
    BackupError::Damaged("the file ends too early".to_string())
}

fn not_ours() -> BackupError {
    BackupError::Damaged("the file is not a backup of this CMS".to_string())
}

/// The description, which says what the rest has to be.
fn first(source: &mut impl Read) -> Result<Backup, BackupError> {
    let entry = next(source)?.ok_or_else(not_ours)?;
    if entry.name != MANIFEST || entry.size > MAX_MANIFEST {
        return Err(not_ours());
    }
    let mut text = vec![];
    source.take(entry.size).read_to_end(&mut text)?;
    if text.len() as u64 != entry.size {
        return Err(too_short());
    }
    skip_padding(source, entry.size)?;
    let backup: Backup = serde_json::from_slice(&text)?;
    if backup.format != FORMAT || !is_id(&backup.id) {
        return Err(not_ours());
    }
    Ok(backup)
}

/// Nothing at the end.
fn next(source: &mut impl Read) -> Result<Option<Entry>, BackupError> {
    let mut long = None;
    loop {
        let mut block = [0; BLOCK];
        source.read_exact(&mut block).map_err(ended)?;
        if block.iter().all(|byte| *byte == 0) {
            return Ok(None);
        }
        if octal(&block[148..156]) != Some(checksum(&block)) {
            return Err(not_ours());
        }
        let size = if block[124] == 0x80 {
            u64::from_be_bytes(block[128..136].try_into().expect("they are eight"))
        } else {
            octal(&block[124..136]).ok_or_else(not_ours)?
        };
        match block[156] {
            b'L' if size <= BLOCK as u64 * 8 => {
                let mut name = vec![0; size as usize];
                source.read_exact(&mut name).map_err(ended)?;
                skip_padding(source, size)?;
                long = Some(text(&name)?);
            }
            b'0' | 0 => {
                let name = match long {
                    Some(name) => name,
                    None => text(&block[..MAX_NAME])?,
                };
                let name = name.strip_prefix(FOLDER).and_then(|name| name.strip_prefix('/'));
                let name = name.ok_or_else(not_ours)?.to_string();
                return Ok(Some(Entry { name, size }));
            }
            _ => return Err(not_ours()),
        }
    }
}

fn ended(error: io::Error) -> BackupError {
    if error.kind() == io::ErrorKind::UnexpectedEof { too_short() } else { error.into() }
}

fn skip_padding(source: &mut impl Read, size: u64) -> Result<(), BackupError> {
    source.read_exact(&mut vec![0; padding(size)]).map_err(ended)
}

fn text(bytes: &[u8]) -> Result<String, BackupError> {
    let end = bytes.iter().position(|byte| *byte == 0).unwrap_or(bytes.len());
    String::from_utf8(bytes[..end].to_vec()).map_err(|_| not_ours())
}

fn octal(bytes: &[u8]) -> Option<u64> {
    let digits = text(bytes).ok()?;
    u64::from_str_radix(digits.trim(), 8).ok()
}

#[cfg(test)]
mod tests {
    use rstest::rstest;

    use super::*;

    #[rstest]
    #[case::short("yeollin-backup/db.sqlite", 0, BLOCK)]
    #[case::just_fits(&format!("yeollin-backup/{}", "k".repeat(85)), 10, BLOCK)]
    #[case::long(&format!("yeollin-backup/{}", "k".repeat(200)), 1_000, 3 * BLOCK)]
    #[case::large("yeollin-backup/db.sqlite", MAX_OCTAL + 1, BLOCK)]
    fn a_header_says_what_follows(#[case] name: &str, #[case] size: u64, #[case] length: usize) {
        let blocks = headers(name, size, 1_700_000_000);
        assert_eq!(blocks.len(), length);
        let entry = next(&mut blocks.as_slice()).unwrap().unwrap();
        assert_eq!((format!("{FOLDER}/{}", entry.name), entry.size), (name.to_string(), size));
        let cut = next(&mut &blocks[..length - 1]);
        assert!(matches!(cut, Err(BackupError::Damaged(_))));
    }
}
