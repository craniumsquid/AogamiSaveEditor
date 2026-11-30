//! Finding the game's save slots.
//!
//! The Steam version keeps them in `%APPDATA%\SEGA\SMT5V\Steam\<Steam user ID>\`:
//! `GameSave01.sav` to `GameSave20.sav`, one per slot, and two settings files, `SysSave.sav`
//! and `SysSaveLocal.sav`. Steam Cloud keeps the folder (it holds `steam_autocloud.vdf`). The game has a fixed set of slots, so
//! an edit is written back over the slot it came from (see [`crate::write`]). Files are told
//! apart by their size and the save class inside them, not by their names.

use crate::container;
use crate::game::{canon_name, difficulty_name, GameSave};
use crate::gvas::Header;
use crate::layout;
use crate::time;
use anyhow::{Context, Result};
use std::path::{Path, PathBuf};

pub const STEAM_APP_ID: &str = "1875830";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Game,
    /// `SysSave.sav`: the settings shared by every slot.
    System,
    /// `SysSaveLocal.sav`: a smaller settings file, not understood.
    Local,
}

#[derive(Clone, Debug)]
pub struct Slot {
    pub path: PathBuf,
    pub kind: Kind,
    /// The number at the end of the file's name, if it has one.
    pub number: Option<u32>,
    pub modified: Option<std::time::SystemTime>,
}

/// What the load screen would show for a game save.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Summary {
    pub name: String,
    pub level: u64,
    pub play_time: u64,
    pub difficulty: &'static str,
    pub canon: &'static str,
    /// Seconds since 1970, as the game recorded it.
    pub saved: i64,
    pub macca: u64,
    pub demons: usize,
    pub hash_ok: bool,
}

impl Summary {
    pub fn of(save: &GameSave) -> Result<Summary> {
        save.check_layout()?;
        Ok(Summary {
            name: save.text("first_name"),
            level: save.int("level"),
            play_time: save.int("play_time"),
            difficulty: difficulty_name(save.int("difficulty")),
            canon: canon_name(save.int("canon")),
            saved: time::from_ticks(save.int("save_time")),
            macca: save.int("macca"),
            demons: save.demons().len(),
            hash_ok: save.hash_ok(),
        })
    }

    pub fn line(&self) -> String {
        format!(
            "{} · Lv {} · {} · {} · saved {}{}",
            self.name,
            self.level,
            self.difficulty,
            time::play_time(self.play_time),
            time::format(self.saved),
            if self.hash_ok {
                ""
            } else {
                " · HASH DOES NOT MATCH"
            }
        )
    }
}

impl Slot {
    pub fn summary(&self) -> Result<Summary> {
        let bytes = std::fs::read(&self.path)
            .with_context(|| format!("reading {}", self.path.display()))?;
        Summary::of(&GameSave::from_file_bytes(&bytes)?)
    }
}

/// The folders the game's saves may be in on this computer: the folder holding each Steam
/// user's folder.
pub fn default_roots() -> Vec<PathBuf> {
    let mut roots = Vec::new();
    if let Some(appdata) = std::env::var_os("APPDATA") {
        roots.push(
            PathBuf::from(appdata)
                .join("SEGA")
                .join("SMT5V")
                .join("Steam"),
        );
    }
    // Linux and Steam Deck, under Proton, in each place Steam may be installed.
    if let Some(home) = std::env::var_os("HOME").map(PathBuf::from) {
        let steams = [
            home.join(".local/share/Steam"),
            home.join(".steam/steam"),
            home.join(".var/app/com.valvesoftware.Steam/.local/share/Steam"),
        ];
        for steam in steams {
            let roaming = steam
                .join("steamapps/compatdata")
                .join(STEAM_APP_ID)
                .join("pfx/drive_c/users/steamuser/AppData/Roaming");
            // Windows doesn't mind the case; a Proton prefix on Linux does.
            for sega in ["SEGA", "Sega"] {
                roots.push(roaming.join(sega).join("SMT5V").join("Steam"));
            }
        }
    }
    roots.retain(|r| r.is_dir());
    roots.dedup();
    roots
}

/// The folders under `root`, and `root` itself, that hold saves.
pub fn save_folders(root: &Path) -> Vec<PathBuf> {
    let mut folders = vec![root.to_owned()];
    if let Ok(entries) = std::fs::read_dir(root) {
        let mut subs: Vec<PathBuf> = entries
            .flatten()
            .map(|e| e.path())
            .filter(|p| p.is_dir())
            .collect();
        subs.sort();
        folders.extend(subs);
    }
    folders.retain(|f| !list(f).is_empty());
    folders
}

/// What kind of save a file is, by its size and the class inside it. `None` for anything else.
pub fn kind_of(path: &Path) -> Option<Kind> {
    let size = std::fs::metadata(path).ok()?.len() as usize;
    let sizes = [
        layout::GAME_SAVE_SIZE,
        layout::SYS_SAVE_SIZE,
        layout::LOCAL_SAVE_SIZE,
    ];
    if !sizes.contains(&size) {
        return None;
    }
    let bytes = std::fs::read(path).ok()?;
    let (plain, _) = container::open(&bytes).ok()?;
    let (header, _) = Header::read(&plain[container::HASHED_FROM..]).ok()?;
    match header.class.text.as_str() {
        layout::GAME_CLASS => Some(Kind::Game),
        layout::SYS_CLASS => Some(Kind::System),
        layout::LOCAL_CLASS => Some(Kind::Local),
        _ => None,
    }
}

/// The number at the end of a file's name: the slot, 3 for `GameSave03.sav`.
pub fn number_of(path: &Path) -> Option<u32> {
    let stem = path.file_stem()?.to_str()?;
    let digits = stem.len() - stem.trim_end_matches(|c: char| c.is_ascii_digit()).len();
    stem[stem.len() - digits..].parse().ok()
}

/// The saves in one folder, game saves first, in the order of their names.
pub fn list(folder: &Path) -> Vec<Slot> {
    let Ok(entries) = std::fs::read_dir(folder) else {
        return Vec::new();
    };
    let mut slots: Vec<Slot> = entries
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|e| e.eq_ignore_ascii_case("sav")))
        .filter_map(|path| {
            let kind = kind_of(&path)?;
            Some(Slot {
                number: number_of(&path),
                modified: std::fs::metadata(&path).and_then(|m| m.modified()).ok(),
                kind,
                path,
            })
        })
        .collect();
    slots.sort_by(|a, b| (a.kind != Kind::Game, &a.path).cmp(&(b.kind != Kind::Game, &b.path)));
    slots
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_from_names() {
        assert_eq!(number_of(Path::new("GameSave03.sav")), Some(3));
        assert_eq!(number_of(Path::new("SysSave.sav")), None);
        assert_eq!(number_of(Path::new("12.sav")), Some(12));
    }
}
