//! Writing a save back over its slot, safely.
//!
//! The game has a fixed set of slots, so an edited save can't be written beside the original
//! as a new save: it has to replace the slot it came from. Every write does this:
//!
//! 1. Checks the slot still holds exactly what was opened. If the game saved to it since, the
//!    write is refused rather than lose that save.
//! 2. Copies the slot's file to the backups folder and reads the copy back to check it. The
//!    backups folder is outside the game's save folder, so neither the game nor Steam Cloud
//!    sees the copies.
//! 3. Writes the new file beside the slot under a temporary name, flushes it to disk, and
//!    renames it over the slot, so the slot is never left half written.
//! 4. Reads the slot back, decrypts it, and checks it holds exactly the new contents with a
//!    matching hash. If not, the backup is put back and the write reports why.

use crate::container;
use crate::gvas::Header;
use crate::time;
use anyhow::{bail, Context, Result};
use std::io::Write as _;
use std::path::{Path, PathBuf};

/// Where backups go when no other folder is given.
pub fn default_backups_dir() -> PathBuf {
    if let Some(appdata) = std::env::var_os("APPDATA") {
        return PathBuf::from(appdata)
            .join("Aogami Save Editor")
            .join("Backups");
    }
    let data = std::env::var_os("XDG_DATA_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".local/share")))
        .unwrap_or_else(|| PathBuf::from("."));
    data.join("aogami-save-editor").join("backups")
}

/// Writes `bytes` to `path` by way of a temporary file beside it.
fn replace(path: &Path, bytes: &[u8]) -> Result<()> {
    let mut tmp = path.as_os_str().to_owned();
    tmp.push(".aogami-tmp");
    let tmp = PathBuf::from(tmp);
    let result = (|| -> Result<()> {
        let mut file = std::fs::File::create(&tmp)?;
        file.write_all(bytes)?;
        file.sync_all()?;
        drop(file);
        std::fs::rename(&tmp, path)?;
        Ok(())
    })();
    if result.is_err() {
        let _ = std::fs::remove_file(&tmp);
    }
    result.with_context(|| format!("writing {}", path.display()))
}

/// The folder a slot's backups go in: one per Steam user, named after the slot's folder.
pub fn backup_folder(slot: &Path, backups: &Path) -> PathBuf {
    let user = slot
        .parent()
        .and_then(|p| p.file_name())
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| "saves".into());
    backups.join(user)
}

fn stem_of(slot: &Path) -> String {
    slot.file_stem()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| "save".into())
}

/// The backups of a slot, newest first.
pub fn backups_of(slot: &Path, backups: &Path) -> Vec<PathBuf> {
    let prefix = format!("{}-", stem_of(slot));
    let Ok(entries) = std::fs::read_dir(backup_folder(slot, backups)) else {
        return Vec::new();
    };
    let mut found: Vec<(std::time::SystemTime, PathBuf)> = entries
        .flatten()
        .map(|e| e.path())
        .filter(|p| {
            let name = p.file_name().map(|n| n.to_string_lossy().into_owned());
            name.is_some_and(|n| n.starts_with(&prefix) && n.ends_with(".sav"))
        })
        .map(|p| {
            let modified = std::fs::metadata(&p)
                .and_then(|m| m.modified())
                .unwrap_or(std::time::UNIX_EPOCH);
            (modified, p)
        })
        .collect();
    // Newest first; the names carry the time to the second, and break ties.
    found.sort_by(|a, b| b.cmp(a));
    found.into_iter().map(|(_, p)| p).collect()
}

/// Copies a slot's bytes into the backups folder, in a folder named after the slot's folder
/// (the Steam user's ID), and checks the copy. Returns where it went.
pub fn backup(slot: &Path, bytes: &[u8], backups: &Path) -> Result<PathBuf> {
    let folder = backup_folder(slot, backups);
    let stem = stem_of(slot);
    std::fs::create_dir_all(&folder)
        .with_context(|| format!("making the backups folder {}", folder.display()))?;
    let stamp = time::stamp(time::now());
    let mut path = folder.join(format!("{stem}-{stamp}.sav"));
    let mut n = 2;
    while path.exists() {
        path = folder.join(format!("{stem}-{stamp}-{n}.sav"));
        n += 1;
    }
    replace(&path, bytes)?;
    if std::fs::read(&path)? != bytes {
        bail!("the backup at {} didn't read back the same", path.display());
    }
    Ok(path)
}

/// Checks that the file at `path` is `sealed`, and that it decrypts to a well-formed save.
fn verify(path: &Path, sealed: &[u8]) -> Result<()> {
    let back = std::fs::read(path).with_context(|| format!("reading back {}", path.display()))?;
    if back != sealed {
        bail!("the slot didn't read back as it was written");
    }
    let (plain, _) = container::open(&back)?;
    if !container::hash_ok(&plain) {
        bail!("the slot's hash doesn't match after writing");
    }
    Header::read(&plain[container::HASHED_FROM..]).context("the slot's header after writing")?;
    Ok(())
}

/// Replaces the save at `slot` with `new_plain` (decrypted contents; the hash is brought up
/// to date here). `opened` is the slot's file as it was when it was opened. Returns the
/// backup of what the slot held.
pub fn overwrite_slot(
    slot: &Path,
    opened: &[u8],
    new_plain: &[u8],
    backups: &Path,
) -> Result<PathBuf> {
    let now = std::fs::read(slot).with_context(|| format!("reading {}", slot.display()))?;
    if now != opened {
        bail!(
            "{} has changed since it was opened; the game may have saved to it. Nothing was \
             written: open it again",
            slot.display()
        );
    }
    let sealed = container::seal(new_plain)?;
    let backup = backup(slot, &now, backups)?;
    if let Err(write) = replace(slot, &sealed).and_then(|()| verify(slot, &sealed)) {
        return match replace(slot, &now).and_then(|()| verify_same(slot, &now)) {
            Ok(()) => Err(write.context("the slot was put back as it was")),
            Err(restore) => Err(write.context(format!(
                "and putting the slot back failed too ({restore:#}). Its backup is {}",
                backup.display()
            ))),
        };
    }
    Ok(backup)
}

fn verify_same(path: &Path, bytes: &[u8]) -> Result<()> {
    if std::fs::read(path)? != bytes {
        bail!("{} didn't read back as written", path.display());
    }
    Ok(())
}
