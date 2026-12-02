//! A decrypted game save: reading and changing the values [`crate::layout`] knows.

use crate::container;
use crate::gamedata::DemonBase;
use crate::gvas::Header;
use crate::layout::{self, compendium, demon, items, FieldDef, Ty};
use anyhow::{bail, Context, Result};
use std::fmt;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Value {
    Int(u64),
    Text(String),
    Bytes(Vec<u8>),
}

impl fmt::Display for Value {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            Value::Int(n) => write!(f, "{n}"),
            Value::Text(t) => write!(f, "{t:?}"),
            Value::Bytes(b) => {
                for byte in b {
                    write!(f, "{byte:02x}")?;
                }
                Ok(())
            }
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Demon {
    /// The record's place in the demon table.
    pub slot: usize,
    pub id: u16,
    pub level: u16,
    pub exp: u64,
    /// HP, MP, Strength, Vitality, Magic, Agility, Luck.
    pub stats: [u16; 7],
    /// Skill IDs, without the empty ones.
    pub skills: Vec<u32>,
}

/// Whose skills: the Nahobino's, or the demon's in a slot of the demon table.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SkillHolder {
    Nahobino,
    Demon(usize),
    /// A demon's entry in the Compendium, by the demon's ID.
    Compendium(u16),
}

/// Whether a demon in stock is in the Compendium.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Registration {
    /// Not registered.
    Missing,
    /// Registered, but as it was before: it has levelled up or changed since.
    Stale,
    /// Registered as it is now.
    Current,
}

/// A registered demon, as its Compendium entry has it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Registered {
    pub id: u16,
    pub level: u16,
    pub exp: u64,
}

/// How a skill was learned, as the save records it: 0 the holder's own, 1 learned later.
/// Skills the editor gives are marked learned, as the Nahobino's all are in real saves.
pub const LEARNED: u32 = 1;

#[derive(Clone, Debug)]
pub struct GameSave {
    /// The whole decrypted file, hash included.
    pub plain: Vec<u8>,
    pub header: Header,
    /// Where the game's own data starts.
    pub payload_at: usize,
}

pub fn canon_name(value: u64) -> &'static str {
    match value {
        1 => "Canon of Creation",
        2 => "Canon of Vengeance",
        _ => "unknown",
    }
}

pub fn difficulty_name(value: u64) -> &'static str {
    match value {
        0 => "Safety",
        1 => "Casual",
        2 => "Normal",
        3 => "Hard",
        _ => "unknown",
    }
}

impl GameSave {
    /// A game save from its decrypted contents.
    pub fn from_plain(plain: Vec<u8>) -> Result<GameSave> {
        let (header, len) = Header::read(&plain[container::HASHED_FROM..])
            .context("reading the Unreal save header")?;
        if header.class.text != layout::GAME_CLASS {
            bail!(
                "this is a {:?}, not a game save ({:?})",
                header.class.text,
                layout::GAME_CLASS
            );
        }
        Ok(GameSave {
            plain,
            header,
            payload_at: container::HASHED_FROM + len,
        })
    }

    /// A game save from a file's bytes, encrypted or not.
    pub fn from_file_bytes(bytes: &[u8]) -> Result<GameSave> {
        let (plain, _) = container::open(bytes)?;
        GameSave::from_plain(plain)
    }

    /// Whether the offsets in [`layout`] hold for this save. Nothing should be read by offset,
    /// and above all nothing written, unless this passes.
    pub fn check_layout(&self) -> Result<()> {
        if self.plain.len() != layout::GAME_SAVE_SIZE {
            bail!(
                "this save is {} bytes; the known layout is for saves of {} bytes. A game \
                 update may have changed the format",
                self.plain.len(),
                layout::GAME_SAVE_SIZE
            );
        }
        if self.payload_at != layout::PAYLOAD_AT {
            bail!(
                "the game's data starts at {:#x}, not {:#x} as in the known layout",
                self.payload_at,
                layout::PAYLOAD_AT
            );
        }
        Ok(())
    }

    pub fn hash_ok(&self) -> bool {
        container::hash_ok(&self.plain)
    }

    fn uint(&self, at: usize, size: usize) -> u64 {
        let mut buf = [0u8; 8];
        buf[..size].copy_from_slice(&self.plain[at..at + size]);
        u64::from_le_bytes(buf)
    }

    fn put_uint(&mut self, at: usize, size: usize, value: u64) {
        self.plain[at..at + size].copy_from_slice(&value.to_le_bytes()[..size]);
    }

    pub fn get(&self, f: &FieldDef) -> Value {
        let bytes = &self.plain[f.offset..f.end()];
        match f.ty {
            Ty::U8 | Ty::U16 | Ty::U32 | Ty::U64 => Value::Int(self.uint(f.offset, f.ty.size())),
            Ty::Utf16(_) => {
                let units: Vec<u16> = bytes
                    .chunks_exact(2)
                    .map(|p| u16::from_le_bytes([p[0], p[1]]))
                    .take_while(|&u| u != 0)
                    .collect();
                Value::Text(String::from_utf16_lossy(&units))
            }
            Ty::Bytes(_) => Value::Bytes(bytes.to_vec()),
        }
    }

    /// A number field's value. Panics on a text field: for the fields the code names itself.
    pub fn int(&self, key: &str) -> u64 {
        match self.get(layout::field_named(key).expect("a known field")) {
            Value::Int(n) => n,
            other => panic!("{key} is not a number: {other}"),
        }
    }

    pub fn text(&self, key: &str) -> String {
        match self.get(layout::field_named(key).expect("a known field")) {
            Value::Text(t) => t,
            other => other.to_string(),
        }
    }

    /// Changes a number field. Fields that aren't marked editable are refused.
    pub fn set(&mut self, f: &FieldDef, value: u64) -> Result<()> {
        if !f.editable {
            bail!("{} is read only: {}", f.key, f.note);
        }
        let Some(max) = f.ty.max() else {
            bail!("{} is not a number", f.key);
        };
        if value > max {
            bail!("{} holds at most {max}", f.key);
        }
        if layout::stats::TOTALS.contains(&f.key) {
            // The bonuses take the change, as a Balm's do; what skills add stays as it is.
            let bonus_at = f.offset - layout::stats::BONUS_BACK;
            let bonus =
                self.uint(bonus_at, 2) as i64 + value as i64 - self.uint(f.offset, 2) as i64;
            if bonus < 0 {
                bail!(
                    "{} can't be less than its natural {} and what skills add",
                    f.key,
                    value as i64 - bonus
                );
            }
            self.put_uint(bonus_at, 2, bonus as u64);
        }
        self.put_uint(f.offset, f.ty.size(), value);
        Ok(())
    }

    pub fn demons(&self) -> Vec<Demon> {
        (0..demon::COUNT)
            .filter_map(|slot| {
                let at = demon::TABLE + slot * demon::SIZE;
                let id = self.uint(at + demon::ID, 2) as u16;
                if id == demon::EMPTY_ID {
                    return None;
                }
                let mut stats = [0; 7];
                for (i, s) in stats.iter_mut().enumerate() {
                    *s = self.uint(at + demon::CURRENT_STATS + i * 2, 2) as u16;
                }
                let skills = (0..demon::SKILL_COUNT)
                    .map(|i| self.uint(at + demon::SKILLS + i * 8 + 4, 4) as u32)
                    .filter(|&id| id != 0)
                    .collect();
                Some(Demon {
                    slot,
                    id,
                    level: self.uint(at + demon::LEVEL, 2) as u16,
                    exp: self.uint(at + demon::EXP, 8),
                    stats,
                    skills,
                })
            })
            .collect()
    }

    fn skills_at(&self, holder: SkillHolder) -> Result<usize> {
        Ok(match holder {
            SkillHolder::Nahobino => layout::NAHOBINO_SKILLS,
            SkillHolder::Demon(slot) => self.demon_at(slot)? + demon::SKILLS,
            SkillHolder::Compendium(id) => self.entry_at(id)? + compendium::SKILLS,
        })
    }

    /// A skill slot as (how learned, skill ID); ID 0 is an empty slot. A Compendium entry
    /// keeps only IDs, so its slots read as learned 0.
    pub fn skill_slot(&self, holder: SkillHolder, i: usize) -> Option<(u32, u32)> {
        if i >= layout::SKILL_SLOTS {
            return None;
        }
        let at = self.skills_at(holder).ok()?;
        Some(match holder {
            SkillHolder::Compendium(_) => (0, self.uint(at + i * 2, 2) as u32),
            _ => (
                self.uint(at + i * 8, 4) as u32,
                self.uint(at + i * 8 + 4, 4) as u32,
            ),
        })
    }

    pub fn set_skill_slot(
        &mut self,
        holder: SkillHolder,
        i: usize,
        learn: u32,
        id: u32,
    ) -> Result<()> {
        if i >= layout::SKILL_SLOTS {
            bail!("there are {} skill slots", layout::SKILL_SLOTS);
        }
        let at = self.skills_at(holder)?;
        match holder {
            SkillHolder::Compendium(_) => {
                if id > u16::MAX as u32 {
                    bail!("a Compendium entry holds skill IDs up to {}", u16::MAX);
                }
                self.put_uint(at + i * 2, 2, id as u64);
            }
            _ => {
                self.put_uint(at + i * 8, 4, learn as u64);
                self.put_uint(at + i * 8 + 4, 4, id as u64);
            }
        }
        Ok(())
    }

    fn entry_at(&self, id: u16) -> Result<usize> {
        let id = id as usize;
        if id >= compendium::COUNT {
            bail!(
                "the Compendium has entries for demon IDs below {}",
                compendium::COUNT
            );
        }
        let at = compendium::TABLE + id * compendium::SIZE;
        if self.plain[at..at + compendium::SIZE]
            .iter()
            .all(|&b| b == 0)
        {
            bail!("demon #{id} isn't registered in the Compendium");
        }
        Ok(at)
    }

    /// The demons registered in the Compendium, by ID.
    pub fn compendium(&self) -> Vec<Registered> {
        (0..compendium::COUNT as u16)
            .filter_map(|id| {
                let at = self.entry_at(id).ok()?;
                Some(Registered {
                    id,
                    level: self.uint(at + compendium::LEVEL, 2) as u16,
                    exp: self.uint(at + compendium::EXP, 4),
                })
            })
            .collect()
    }

    /// A registered demon's stat (0 HP to 6 Luck) as (natural, bonuses).
    pub fn compendium_stat(&self, id: u16, stat: usize) -> Option<(u64, u64)> {
        let at = self.entry_at(id).ok()? + stat * 2;
        (stat < 7).then(|| {
            (
                self.uint(at + compendium::NATURAL_STATS, 2),
                self.uint(at + compendium::BONUS_STATS, 2),
            )
        })
    }

    /// Sets the stat a demon summoned from the Compendium will have, through its bonuses.
    pub fn set_compendium_stat(&mut self, id: u16, stat: usize, total: u64) -> Result<()> {
        if !demon::EDITABLE_STATS.contains(&stat) {
            bail!("a demon has stats 0 to 6");
        }
        let at = self.entry_at(id)? + stat * 2;
        let natural = self.uint(at + compendium::NATURAL_STATS, 2);
        if total < natural || total - natural > u16::MAX as u64 {
            bail!("a stat can't be less than its natural {natural}");
        }
        self.put_uint(at + compendium::BONUS_STATS, 2, total - natural);
        Ok(())
    }

    /// Whether a demon ID's Compendium entry is empty, and could be registered.
    pub fn can_register(&self, id: u16) -> bool {
        (id as usize) < compendium::COUNT && self.entry_at(id).is_err()
    }

    /// The Compendium entry the game would write for the demon in a stock slot, registering
    /// it or updating its registration, with its ID.
    fn entry_for(&self, slot: usize) -> Result<(u16, Vec<u8>)> {
        let from = self.demon_at(slot)?;
        let id = self.uint(from + demon::ID, 2) as u16;
        if id as usize >= compendium::COUNT {
            bail!("demon #{id} can't be registered in the Compendium");
        }
        let to = compendium::TABLE + id as usize * compendium::SIZE;
        // Updating keeps the stamp; registering takes the newest the save has.
        let stamp = match self.can_register(id) {
            false => self.plain[to + compendium::STAMP],
            true => self.newest_stamp(),
        };
        let record = &self.plain[from..from + demon::SIZE];
        let mut entry = vec![0u8; compendium::SIZE];
        for (to, from, len) in compendium::FROM_RECORD
            .into_iter()
            .chain(compendium::COUNTERS)
        {
            entry[to..to + len].copy_from_slice(&record[from..from + len]);
        }
        for i in 0..demon::SKILL_COUNT {
            let skill = &record[demon::SKILLS + i * 8 + 4..demon::SKILLS + i * 8 + 6];
            entry[compendium::SKILLS + i * 2..compendium::SKILLS + i * 2 + 2]
                .copy_from_slice(skill);
        }
        entry[compendium::ONE] = 1;
        entry[compendium::STAMP] = stamp;
        entry[compendium::ID..compendium::ID + 2].copy_from_slice(&id.to_le_bytes());
        Ok((id, entry))
    }

    /// The newest stamp a Compendium entry has in the save, or 8, as the game wrote in a real
    /// save, if none has one.
    fn newest_stamp(&self) -> u8 {
        (0..compendium::COUNT)
            .filter_map(|d| {
                let at = compendium::TABLE + d * compendium::SIZE;
                let entry = &self.plain[at..at + compendium::SIZE];
                entry
                    .iter()
                    .any(|&b| b != 0)
                    .then(|| entry[compendium::STAMP])
            })
            .max()
            .unwrap_or(8)
    }

    // An entry has room for the affinities and potentials the game's table gives, as u16.
    const _ENTRY_FITS: () = assert!(
        crate::gamedata::demons::AFFINITY_COUNT * 2 == compendium::AFFINITIES_LEN
            && compendium::POTENTIALS + crate::gamedata::demons::POTENTIAL_COUNT * 2
                <= compendium::INNATE
    );

    /// Registers a demon the player hasn't had in the Compendium, as the game registers one
    /// just recruited: at its base level, with its base stats and skills, no experience and
    /// nothing counted yet. Only an empty entry is written.
    pub fn register_new(&mut self, base: &DemonBase) -> Result<()> {
        let id = base.id;
        if !self.can_register(id) {
            bail!("demon #{id} is registered in the Compendium already");
        }
        if base.skills.len() > demon::SKILL_COUNT {
            bail!("demon #{id} has {} skills", base.skills.len());
        }
        let mut entry = vec![0u8; compendium::SIZE];
        let mut put = |at: usize, bytes: &[u8]| entry[at..at + bytes.len()].copy_from_slice(bytes);
        for (i, stat) in base.stats.iter().enumerate() {
            put(compendium::NATURAL_STATS + i * 2, &stat.to_le_bytes());
        }
        for (i, skill) in base.skills.iter().enumerate() {
            put(compendium::SKILLS + i * 2, &skill.to_le_bytes());
        }
        put(compendium::LEVEL, &base.level.to_le_bytes());
        put(compendium::ONE, &[1]);
        put(compendium::STAMP, &[self.newest_stamp()]);
        for (i, a) in base.affinities.iter().enumerate() {
            put(compendium::AFFINITIES + i * 2, &a.to_le_bytes());
        }
        for (i, p) in base.potentials.iter().enumerate() {
            put(compendium::POTENTIALS + i * 2, &p.to_le_bytes());
        }
        put(compendium::INNATE, &base.innate.to_le_bytes());
        put(compendium::ID, &id.to_le_bytes());
        let to = compendium::TABLE + id as usize * compendium::SIZE;
        self.plain[to..to + compendium::SIZE].copy_from_slice(&entry);
        Ok(())
    }

    /// Whether the demon in a stock slot is in the Compendium, and as it is now: its stats,
    /// skills, level, experience, affinities, potentials and innate skill. The counters
    /// aren't counted, since they rise without anything to see changing.
    pub fn registration(&self, slot: usize) -> Option<Registration> {
        let (id, mut wanted) = self.entry_for(slot).ok()?;
        if self.can_register(id) {
            return Some(Registration::Missing);
        }
        let at = compendium::TABLE + id as usize * compendium::SIZE;
        let mut entry = self.plain[at..at + compendium::SIZE].to_vec();
        for (to, _, len) in compendium::COUNTERS {
            entry[to..to + len].fill(0);
            wanted[to..to + len].fill(0);
        }
        Some(match entry == wanted {
            true => Registration::Current,
            false => Registration::Stale,
        })
    }

    /// Registers the demon in a stock slot in the Compendium, or updates its registration, as
    /// the game does: the entry gets what the demon has now, counters included.
    pub fn register(&mut self, slot: usize) -> Result<u16> {
        let (id, entry) = self.entry_for(slot)?;
        let to = compendium::TABLE + id as usize * compendium::SIZE;
        self.plain[to..to + compendium::SIZE].copy_from_slice(&entry);
        Ok(id)
    }

    /// A registered demon's innate skill.
    pub fn compendium_innate(&self, id: u16) -> Option<u32> {
        Some(self.uint(self.entry_at(id).ok()? + compendium::INNATE, 2) as u32)
    }

    /// The Nahobino's skill IDs, by slot, 0 for an empty slot.
    pub fn nahobino_skills(&self) -> [u32; layout::SKILL_SLOTS] {
        std::array::from_fn(|i| self.uint(layout::NAHOBINO_SKILLS + i * 8 + 4, 4) as u32)
    }

    /// A demon's skill IDs, by slot, 0 for an empty slot.
    pub fn demon_skills(&self, slot: usize) -> Option<[u32; layout::SKILL_SLOTS]> {
        let at = self.demon_at(slot).ok()? + demon::SKILLS;
        Some(std::array::from_fn(|i| self.uint(at + i * 8 + 4, 4) as u32))
    }

    /// A stat's natural part: its level's value plus the points assigned.
    pub fn natural(&self, key: &str) -> u64 {
        let f = layout::field_named(key).expect("a known stat");
        self.uint(f.offset - layout::stats::NATURAL_BACK, 2)
    }

    /// A stat's bonuses, from Balms.
    pub fn bonus(&self, key: &str) -> u64 {
        let f = layout::field_named(key).expect("a known stat");
        self.uint(f.offset - layout::stats::BONUS_BACK, 2)
    }

    fn demon_at(&self, slot: usize) -> Result<usize> {
        if slot >= demon::COUNT {
            bail!("there are {} demon slots; {slot} isn't one", demon::COUNT);
        }
        let at = demon::TABLE + slot * demon::SIZE;
        if self.uint(at + demon::ID, 2) as u16 == demon::EMPTY_ID {
            bail!("demon slot {slot} is empty");
        }
        Ok(at)
    }

    /// A demon's stat (0 HP to 6 Luck) as (natural, bonuses, total).
    pub fn demon_stat(&self, slot: usize, stat: usize) -> Option<(u64, u64, u64)> {
        let at = self.demon_at(slot).ok()? + stat * 2;
        (stat < 7).then(|| {
            (
                self.uint(at + demon::NATURAL_STATS, 2),
                self.uint(at + demon::BONUS_STATS, 2),
                self.uint(at + demon::CURRENT_STATS, 2),
            )
        })
    }

    /// Sets a demon's stat total, the bonuses taking the difference from its natural value,
    /// so the total stays natural plus bonuses as the game expects.
    pub fn set_demon_stat(&mut self, slot: usize, stat: usize, total: u64) -> Result<()> {
        if !demon::EDITABLE_STATS.contains(&stat) {
            bail!("a demon has stats 0 to 6");
        }
        let at = self.demon_at(slot)? + stat * 2;
        // The bonuses take the change; what passive skills add to HP and MP stays as it is.
        let bonus = self.uint(at + demon::BONUS_STATS, 2) as i64 + total as i64
            - self.uint(at + demon::CURRENT_STATS, 2) as i64;
        if bonus < 0 || total > u16::MAX as u64 {
            bail!("a stat can't be less than its natural value and what skills add");
        }
        self.put_uint(at + demon::BONUS_STATS, 2, bonus as u64);
        self.put_uint(at + demon::CURRENT_STATS, 2, total);
        Ok(())
    }

    /// An essence as (amount, status): see [`layout::items::essence`].
    pub fn essence(&self, id: usize) -> Option<(u8, u8)> {
        (items::kind(id) == items::Kind::Essence).then(|| {
            (
                self.plain[items::TABLE + id],
                self.plain[items::METADATA + id],
            )
        })
    }

    pub fn set_essence(&mut self, id: usize, amount: u8, status: u8) -> Result<()> {
        if items::kind(id) != items::Kind::Essence {
            bail!("item #{id} isn't an essence");
        }
        if amount > 1 {
            bail!("an essence is held at most once");
        }
        self.plain[items::TABLE + id] = amount;
        self.plain[items::METADATA + id] = status;
        Ok(())
    }

    /// How many Miman have been found: see [`layout::miman`].
    pub fn miman_found(&self) -> u64 {
        (0..layout::miman::BITS)
            .filter(|&i| self.miman_bit(i))
            .count() as u64
    }

    fn miman_bit(&self, i: usize) -> bool {
        self.plain[layout::miman::TABLE + i / 8] >> (i % 8) & 1 != 0
    }

    fn set_miman_bit(&mut self, i: usize, found: bool) {
        let at = layout::miman::TABLE + i / 8;
        match found {
            true => self.plain[at] |= 1 << (i % 8),
            false => self.plain[at] &= !(1 << (i % 8)),
        }
    }

    /// Marks Miman found, or not, until `count` are: raising it marks the first not found,
    /// area by area; lowering it unmarks the last found. Which bits are real Miman isn't
    /// known, so the game may count fewer than are marked.
    pub fn set_miman_found(&mut self, count: u64) -> Result<()> {
        if count > layout::miman::TOTAL {
            bail!("the game has {} Miman", layout::miman::TOTAL);
        }
        let mut now = self.miman_found();
        for i in 0..layout::miman::BITS {
            if now >= count {
                break;
            }
            if !self.miman_bit(i) {
                self.set_miman_bit(i, true);
                now += 1;
            }
        }
        for i in (0..layout::miman::BITS).rev() {
            if now <= count {
                break;
            }
            if self.miman_bit(i) {
                self.set_miman_bit(i, false);
                now -= 1;
            }
        }
        Ok(())
    }

    /// A miracle's state byte: see [`layout::miracles`].
    pub fn miracle(&self, id: u16) -> Option<u8> {
        let id = id as usize;
        (id < layout::miracles::COUNT).then(|| self.plain[layout::miracles::TABLE + id])
    }

    pub fn set_miracle(&mut self, id: u16, state: u8) -> Result<()> {
        let id = id as usize;
        if id >= layout::miracles::COUNT {
            bail!("there are {} miracle IDs", layout::miracles::COUNT);
        }
        self.plain[layout::miracles::TABLE + id] = state;
        Ok(())
    }

    /// How many of an item the save holds.
    pub fn item(&self, id: usize) -> Option<u8> {
        (id < items::COUNT).then(|| self.plain[items::TABLE + id])
    }

    pub fn set_item(&mut self, id: usize, amount: u8) -> Result<()> {
        if id >= items::COUNT {
            bail!("there are {} item IDs; {id} isn't one", items::COUNT);
        }
        self.plain[items::TABLE + id] = amount;
        Ok(())
    }

    /// Every item held, as (ID, amount).
    pub fn held_items(&self) -> Vec<(usize, u8)> {
        (0..items::COUNT)
            .filter_map(|id| Some((id, self.item(id)?)).filter(|(_, n)| *n > 0))
            .collect()
    }

    /// The file the game reads: hash brought up to date, encrypted.
    pub fn seal(&self) -> Result<Vec<u8>> {
        container::seal(&self.plain)
    }
}
