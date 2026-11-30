//! Names and limits from the player's own install of the game: item names, demon names and
//! each item's limit. Nothing from the game is shipped with the editor; these are read from
//! the game's packages each time the app starts.
//!
//! The game keeps them in `Project/Content/Paks/pakchunk0-WindowsNoEditor.pak`:
//!
//! | File | What it holds |
//! | --- | --- |
//! | `L10N/en/Blueprints/Gamedata/BinTable/Item/ItemName` | A name per item ID, in ID order |
//! | `L10N/en/Blueprints/Gamedata/BinTable/Common/CharacterName` | A name per demon ID |
//! | `L10N/en/Blueprints/Gamedata/BinTable/Battle/Skill/SkillName` | A name per skill: row `n` is skill ID `n + 1` |
//! | `Blueprints/Gamedata/BinTable/Battle/Skill/SkillData` | Each skill's details. Action skills in tables 0 (IDs 1–400) and 6 (801–950), 196-byte rows; passive skills in table 1 (401–800), 108-byte rows. ID at `+0x20`; who may have it, an i32, at `+0x38` (action) or `+0x2c` (passive): see [`SkillOwner`] |
//! | `Blueprints/Gamedata/BinTable/GodParameter/Table/GodParameterDataTable` | A 20-byte row per miracle: ID (u16) at `+0`, order (u16) `+2`, prerequisite miracle (u16) `+4`, category `+6`, Nahobino level needed `+7`, Glory cost (u16) `+12`, whether it can be switched off `+14` |
//! | `L10N/en/.../GodParameter/Message/GodParameterName`, `GodParameterHelpMessage` | A name and a description per miracle ID |
//! | `Blueprints/Gamedata/BinTable/Item/ItemTable` | Item limits: consumables in table 0 (ID at `+0x10`, limit at `+0x3a`), key items in table 3 (ID at `+0`, limit at `+5`) |

pub mod pak;
pub mod tables;

use anyhow::{bail, Context, Result};
use pak::Pak;
use std::collections::HashMap;
use std::path::{Path, PathBuf};

const CONTENT: &str = "Project/Content/";
const ITEM_NAMES: &str = "L10N/en/Blueprints/Gamedata/BinTable/Item/ItemName.uexp";
const DEMON_NAMES: &str = "L10N/en/Blueprints/Gamedata/BinTable/Common/CharacterName.uexp";
const ITEM_TABLE: &str = "Blueprints/Gamedata/BinTable/Item/ItemTable.uexp";
const SKILL_NAMES: &str = "L10N/en/Blueprints/Gamedata/BinTable/Battle/Skill/SkillName.uexp";
const SKILL_DATA: &str = "Blueprints/Gamedata/BinTable/Battle/Skill/SkillData.uexp";
const MIRACLE_DATA: &str =
    "Blueprints/Gamedata/BinTable/GodParameter/Table/GodParameterDataTable.uexp";
const MIRACLE_NAMES: &str =
    "L10N/en/Blueprints/Gamedata/BinTable/GodParameter/Message/GodParameterName.uexp";
const MIRACLE_HELP: &str =
    "L10N/en/Blueprints/Gamedata/BinTable/GodParameter/Message/GodParameterHelpMessage.uexp";

/// A miracle, as the game's tables have it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Miracle {
    pub id: u16,
    pub name: String,
    pub description: String,
    /// Where the game lists it.
    pub order: u16,
    /// The miracle that has to be learned first, if any.
    pub prerequisite: Option<u16>,
    pub category: u8,
    /// The Nahobino's level needed.
    pub level: u8,
    pub cost: u16,
    /// Whether the game lets it be switched off once learned.
    pub toggleable: bool,
}

/// Who may have a skill, as the game's skill table says.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SkillOwner {
    /// Anyone: the table's 0.
    Anyone,
    /// The Nahobino only (-1), such as Sakanagi and Rooted Soul.
    Nahobino,
    /// Demons only, by special means (-2): Inspiring Leader, which a Hell Biker in a real save
    /// has.
    Demons,
    /// Enemies' actions (-3), such as Escape, and enemies' versions of skills.
    Enemies,
    /// One demon, by its ID, such as Amanozako's Heavenly Counter.
    Demon(u16),
}

impl SkillOwner {
    fn from_table(value: i32) -> SkillOwner {
        match value {
            0 => SkillOwner::Anyone,
            -1 => SkillOwner::Nahobino,
            -2 => SkillOwner::Demons,
            n if n > 0 && n <= u16::MAX as i32 => SkillOwner::Demon(n as u16),
            _ => SkillOwner::Enemies,
        }
    }

    /// Whether the Nahobino (`None`) or the demon with this ID may have the skill.
    pub fn allows(self, demon: Option<u16>) -> bool {
        match (self, demon) {
            (SkillOwner::Anyone, _) => true,
            (SkillOwner::Nahobino, None) => true,
            (SkillOwner::Demons, Some(_)) => true,
            (SkillOwner::Demon(owner), Some(id)) => owner == id,
            _ => false,
        }
    }
}

/// The game's folder name in a Steam library.
pub const FOLDER: &str = "SMT5V";

#[derive(Clone, Debug, Default)]
pub struct GameData {
    /// Where it was read from: the game's `Paks` folder.
    pub source: PathBuf,
    /// The name of each item ID, as the game's table has it (unused ones say so).
    item_names: Vec<String>,
    demon_names: Vec<String>,
    /// Row `n` is skill ID `n + 1`.
    skill_names: Vec<String>,
    skill_owners: HashMap<u32, SkillOwner>,
    /// The miracles the game uses, in the game's order.
    miracles: Vec<Miracle>,
    item_limits: HashMap<usize, u8>,
}

/// The game's `Paks` folder, given the game's folder or any folder on the way to it.
pub fn paks_dir(dir: &Path) -> Option<PathBuf> {
    let candidates = [
        dir.to_path_buf(),
        dir.join("Paks"),
        dir.join("Content/Paks"),
        dir.join("Project/Content/Paks"),
        dir.join(FOLDER).join("Project/Content/Paks"),
    ];
    candidates.into_iter().find(|d| {
        std::fs::read_dir(d).is_ok_and(|mut entries| {
            entries.any(|e| {
                e.is_ok_and(|e| {
                    e.path()
                        .extension()
                        .is_some_and(|x| x.eq_ignore_ascii_case("pak"))
                })
            })
        })
    })
}

/// The Steam libraries on this computer: the folders that hold `steamapps`.
fn steam_libraries() -> Vec<PathBuf> {
    let mut roots = Vec::new();
    for var in ["ProgramFiles(x86)", "ProgramFiles"] {
        if let Some(dir) = std::env::var_os(var) {
            roots.push(PathBuf::from(dir).join("Steam"));
        }
    }
    if let Some(home) = std::env::var_os("HOME").map(PathBuf::from) {
        roots.push(home.join(".local/share/Steam"));
        roots.push(home.join(".steam/steam"));
        roots.push(home.join(".var/app/com.valvesoftware.Steam/.local/share/Steam"));
    }
    let mut libraries = Vec::new();
    for root in roots {
        let vdf = root.join("steamapps/libraryfolders.vdf");
        libraries.push(root);
        // Every other library, as `"path"		"E:\\SteamLibrary"`.
        if let Ok(text) = std::fs::read_to_string(vdf) {
            for line in text.lines() {
                let parts: Vec<&str> = line.split('"').collect();
                if parts.len() >= 4 && parts[1] == "path" {
                    libraries.push(PathBuf::from(parts[3].replace("\\\\", "\\")));
                }
            }
        }
    }
    libraries.dedup();
    libraries
}

/// The game's `Paks` folder, if the game is installed in a Steam library this can find.
pub fn detect() -> Option<PathBuf> {
    steam_libraries()
        .into_iter()
        .find_map(|lib| paks_dir(&lib.join("steamapps/common").join(FOLDER)))
}

impl GameData {
    /// Reads the names and limits from the game's packages in `dir` (the game's folder, or
    /// its `Paks` folder).
    pub fn load(dir: &Path) -> Result<GameData> {
        let paks = paks_dir(dir).with_context(|| {
            format!(
                "{} doesn't hold the game's packages; choose the game's folder, {FOLDER}",
                dir.display()
            )
        })?;
        let mut files: Vec<PathBuf> = std::fs::read_dir(&paks)?
            .flatten()
            .map(|e| e.path())
            .filter(|p| p.extension().is_some_and(|x| x.eq_ignore_ascii_case("pak")))
            .collect();
        // Later packages replace files in earlier ones, as patches do.
        files.sort();
        let packages = files
            .iter()
            .map(|p| Pak::open(p))
            .collect::<Result<Vec<_>>>()?;
        let read = |name: &str| -> Result<Vec<u8>> {
            let full = format!("{CONTENT}{name}");
            match packages.iter().rev().find(|p| p.entry(&full).is_some()) {
                Some(pak) => pak.read(&full),
                None => bail!("the game's files don't include {name}"),
            }
        };

        let item_names = tables::texts(&read(ITEM_NAMES)?);
        if item_names.len() != crate::layout::items::COUNT {
            bail!(
                "the game names {} items; the save has room for {}",
                item_names.len(),
                crate::layout::items::COUNT
            );
        }
        let demon_names = tables::texts(&read(DEMON_NAMES)?);
        if demon_names.len() < 400 {
            bail!("the game names only {} characters", demon_names.len());
        }
        let skill_names = tables::texts(&read(SKILL_NAMES)?);
        if skill_names.len() < 400 {
            bail!("the game names only {} skills", skill_names.len());
        }
        let skill_data = read(SKILL_DATA)?;
        let skill_tables = tables::tbcr(&skill_data)?;
        let mut skill_owners = HashMap::new();
        for (table, owner_at) in [(0, 0x38), (6, 0x38), (1, 0x2c)] {
            let Some(t) = skill_tables.get(table) else {
                bail!("the skill table has no table {table}");
            };
            for row in &t.rows {
                let (Some(id), Some(owner)) =
                    (row.get(0x20..0x24), row.get(owner_at..owner_at + 4))
                else {
                    bail!("the skill table's rows are too short");
                };
                let id = u32::from_le_bytes(id.try_into().expect("four bytes"));
                let owner = i32::from_le_bytes(owner.try_into().expect("four bytes"));
                skill_owners.insert(id, SkillOwner::from_table(owner));
            }
        }
        let miracle_names = tables::texts(&read(MIRACLE_NAMES)?);
        let miracle_help = tables::texts(&read(MIRACLE_HELP)?);
        let miracle_data = read(MIRACLE_DATA)?;
        let miracle_tables = tables::tbcr(&miracle_data)?;
        let Some(rows) = miracle_tables.first() else {
            bail!("the miracle table has no tables");
        };
        let mut miracles = Vec::new();
        for row in &rows.rows {
            if row.len() < 15 {
                bail!("the miracle table's rows are too short");
            }
            let u16_at = |at: usize| u16::from_le_bytes([row[at], row[at + 1]]);
            let id = u16_at(0);
            let Some(name) = miracle_names.get(id as usize).and_then(|s| tables::used(s)) else {
                continue;
            };
            miracles.push(Miracle {
                id,
                name: name.to_owned(),
                description: miracle_help.get(id as usize).cloned().unwrap_or_default(),
                order: u16_at(2),
                prerequisite: Some(u16_at(4)).filter(|&p| p != 0),
                category: row[6],
                level: row[7],
                cost: u16_at(12),
                toggleable: row[14] != 0,
            });
        }
        miracles.sort_by_key(|m| (m.order, m.id));
        let item_table = read(ITEM_TABLE)?;
        let tables = tables::tbcr(&item_table)?;
        let mut item_limits = HashMap::new();
        let field = |row: &[u8], at: usize, len: usize| -> Option<usize> {
            let b = row.get(at..at + len)?;
            let mut buf = [0u8; 4];
            buf[..len].copy_from_slice(b);
            Some(u32::from_le_bytes(buf) as usize)
        };
        for (table, id_at, limit_at) in [(0, 0x10, 0x3a), (3, 0x00, 0x05)] {
            let Some(t) = tables.get(table) else {
                bail!("the item table has no table {table}");
            };
            for row in &t.rows {
                if let (Some(id), Some(limit)) = (field(row, id_at, 4), field(row, limit_at, 1)) {
                    item_limits.insert(id, limit as u8);
                }
            }
        }
        Ok(GameData {
            source: paks,
            item_names,
            demon_names,
            skill_names,
            skill_owners,
            miracles,
            item_limits,
        })
    }

    /// An item's name, or `None` for an ID the game doesn't use.
    pub fn item_name(&self, id: usize) -> Option<&str> {
        self.item_names.get(id).and_then(|s| tables::used(s))
    }

    pub fn demon_name(&self, id: usize) -> Option<&str> {
        self.demon_names.get(id).and_then(|s| tables::used(s))
    }

    /// A skill's name, or `None` for an ID the game doesn't use. Skill IDs start at 1.
    pub fn skill_name(&self, id: u32) -> Option<&str> {
        let row = (id as usize).checked_sub(1)?;
        self.skill_names.get(row).and_then(|s| tables::used(s))
    }

    /// The miracles the game uses, in its order.
    pub fn miracles(&self) -> &[Miracle] {
        &self.miracles
    }

    pub fn miracle(&self, id: u16) -> Option<&Miracle> {
        self.miracles.iter().find(|m| m.id == id)
    }

    /// Who may have a skill, where the game's table says.
    pub fn skill_owner(&self, id: u32) -> Option<SkillOwner> {
        self.skill_owners.get(&id).copied()
    }

    /// The skills the Nahobino (`None`) or the demon with this ID may be given, by name.
    pub fn skills_for(&self, demon: Option<u16>) -> Vec<(u32, &str)> {
        let mut out: Vec<(u32, &str)> = self
            .skill_owners
            .iter()
            .filter(|(_, owner)| owner.allows(demon))
            .filter_map(|(&id, _)| Some((id, self.skill_name(id)?)))
            .collect();
        out.sort_by(|a, b| a.1.cmp(b.1).then(a.0.cmp(&b.0)));
        out
    }

    /// How many of an item the game lets the player hold, where its table says.
    pub fn item_limit(&self, id: usize) -> Option<u8> {
        self.item_limits.get(&id).copied()
    }

    pub fn item_count(&self) -> usize {
        self.item_names.len()
    }
}

fn refs(v: &[String]) -> Vec<&str> {
    v.iter().map(String::as_str).collect()
}

/// A folder laid out like the game's, with one package holding made-up names and limits:
/// for tests and for trying the app without the game. Item `n` is called `Item n`, except
/// those in `unused`; demon `n` is `Demon n`. Consumables' limits are `10 + n % 90`.
pub fn build_sample(dir: &Path, unused: &[usize]) -> Result<PathBuf> {
    let items: Vec<String> = (0..crate::layout::items::COUNT)
        .map(|i| match unused.contains(&i) || i == 0 {
            true => format!("NOT USED:ITEM_{i}"),
            false => format!("Item {i}"),
        })
        .collect();
    let demons: Vec<String> = (0..500)
        .map(|i| match i {
            0 => "NOT USED:CHR_NAME_000".to_owned(),
            _ => format!("Demon {i}"),
        })
        .collect();
    let consumables: Vec<Vec<u8>> = (1..=220u32)
        .map(|id| {
            let mut row = vec![0u8; 100];
            row[0x10..0x14].copy_from_slice(&id.to_le_bytes());
            row[0x3a] = (10 + id % 90) as u8;
            row
        })
        .collect();
    let keys: Vec<Vec<u8>> = (656..=855u32)
        .map(|id| {
            let mut row = vec![0u8; 16];
            row[..4].copy_from_slice(&id.to_le_bytes());
            row[5] = 1;
            row
        })
        .collect();
    // Skill IDs start at 1, so row 0 is skill 1.
    let skills: Vec<String> = (1..=950).map(|i| format!("Skill {i}")).collect();
    // Who may have each skill: skill 3 is the Nahobino's, 4 is Demon 115's, 5 is an enemy's,
    // and the rest anyone's.
    let owner = |id: u32| -> i32 {
        match id {
            3 => -1,
            4 => 115,
            5 => -3,
            _ => 0,
        }
    };
    let skill_rows = |ids: std::ops::RangeInclusive<u32>, size: usize, owner_at: usize| {
        ids.map(|id| {
            let mut row = vec![0u8; size];
            row[0x20..0x24].copy_from_slice(&id.to_le_bytes());
            row[owner_at..owner_at + 4].copy_from_slice(&owner(id).to_le_bytes());
            row
        })
        .collect::<Vec<_>>()
    };
    let mut skill_tables: Vec<(usize, Vec<Vec<u8>>)> = vec![(4, vec![]); 8];
    skill_tables[0] = (196, skill_rows(1..=400, 196, 0x38));
    skill_tables[1] = (108, skill_rows(401..=800, 108, 0x2c));
    skill_tables[6] = (196, skill_rows(801..=950, 196, 0x38));
    let skill_data = tables::build_tbcr(0x25, &skill_tables);
    // Miracles 1 to 20, each needing the one before it except 1 and 11; 0 is unused.
    let miracle_rows: Vec<Vec<u8>> = (0..=20u16)
        .map(|id| {
            let mut row = vec![0u8; 20];
            row[..2].copy_from_slice(&id.to_le_bytes());
            row[2..4].copy_from_slice(&id.to_le_bytes());
            let pre = if id == 1 || id == 11 {
                0
            } else {
                id.saturating_sub(1)
            };
            row[4..6].copy_from_slice(&pre.to_le_bytes());
            row[6] = 1 + (id % 4) as u8;
            row[7] = id as u8;
            row[12..14].copy_from_slice(&(id * 10).to_le_bytes());
            row
        })
        .collect();
    let miracle_data = tables::build_tbcr(0x25, &[(20, miracle_rows)]);
    let miracle_names: Vec<String> = (0..=20)
        .map(|i| match i {
            0 => "NOT USED:GP_NAME_000".to_owned(),
            _ => format!("Miracle {i}"),
        })
        .collect();
    let miracle_help: Vec<String> = (0..=20).map(|i| format!("Does thing {i}.")).collect();
    let item_table = tables::build_tbcr(
        0x25,
        &[
            (100, consumables),
            (4, vec![]),
            (4, vec![]),
            (16, keys),
            (4, vec![]),
        ],
    );
    let files = [
        (ITEM_NAMES, tables::build_texts(&refs(&items))),
        (DEMON_NAMES, tables::build_texts(&refs(&demons))),
        (SKILL_NAMES, tables::build_texts(&refs(&skills))),
        (SKILL_DATA, skill_data),
        (MIRACLE_DATA, miracle_data),
        (MIRACLE_NAMES, tables::build_texts(&refs(&miracle_names))),
        (MIRACLE_HELP, tables::build_texts(&refs(&miracle_help))),
        (ITEM_TABLE, item_table),
    ];
    let paks = dir.join(FOLDER).join("Project/Content/Paks");
    std::fs::create_dir_all(&paks)?;
    let files: Vec<(&str, Vec<u8>)> = files.into_iter().collect();
    std::fs::write(
        paks.join("pakchunk0-WindowsNoEditor.pak"),
        pak::build("../../../Project/Content/", &files),
    )?;
    Ok(dir.join(FOLDER))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_a_sample_install() {
        let dir = std::env::temp_dir().join(format!("aogami-game-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let game = build_sample(&dir, &[3]).unwrap();
        for given in [game.clone(), game.join("Project/Content/Paks"), dir.clone()] {
            let data = GameData::load(&given).unwrap();
            assert_eq!(data.item_name(1), Some("Item 1"));
            assert_eq!(data.item_name(3), None);
            assert_eq!(data.item_name(0), None);
            assert_eq!(data.demon_name(144), Some("Demon 144"));
            assert_eq!(data.item_limit(1), Some(11));
            assert_eq!(data.item_limit(700), Some(1));
            assert_eq!(data.item_limit(300), None);
            assert_eq!(data.skill_name(1), Some("Skill 1"));
            assert_eq!(data.skill_name(0), None);
            assert_eq!(data.skill_owner(4), Some(SkillOwner::Demon(115)));
            let nahobino: Vec<u32> = data.skills_for(None).iter().map(|s| s.0).collect();
            assert!(nahobino.contains(&3) && !nahobino.contains(&4) && !nahobino.contains(&5));
            let demon: Vec<u32> = data.skills_for(Some(115)).iter().map(|s| s.0).collect();
            assert!(!demon.contains(&3) && demon.contains(&4) && !demon.contains(&5));
            assert!(!data.skills_for(Some(7)).iter().any(|s| s.0 == 4));
            assert_eq!(data.miracles().len(), 20);
            let m = data.miracle(3).unwrap();
            assert_eq!(
                (m.prerequisite, m.cost, m.name.as_str()),
                (Some(2), 30, "Miracle 3")
            );
            assert_eq!(data.miracle(11).unwrap().prerequisite, None);
        }
        assert!(GameData::load(&dir.join("nowhere")).is_err());
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
