//! A slot open for editing: the values that can be changed, what has been changed, undo and
//! redo, and writing the result back over the slot.
//!
//! A value is offered when it is marked editable. Those tried in the game ([`layout::TRIED`])
//! are plain; the others are offered marked as untried, so they can be tried from the app.
//! Nothing is written until [`Session::write`], which goes through
//! [`crate::write::overwrite_slot`]: a backup first, then the slot, then a check.

use crate::container;
use crate::game::{GameSave, Registration, SkillHolder, LEARNED};
use crate::gamedata::GameData;
use crate::layout::{self, demon, items, stats, FieldDef};
use crate::slots::Summary;
use crate::write;
use anyhow::{bail, Context, Result};
use std::collections::BTreeMap;
use std::ops::RangeInclusive;
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// Edits to one field closer together than this, in seconds, are one step for undo.
const MERGE: f64 = 1.0;

/// The most the editor lets Macca or Glory be. Larger amounts haven't been tried in the game,
/// and seven digits is what its menus have room for.
pub const MAX_AMOUNT: u64 = 9_999_999;

/// Something the editor can change.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Field {
    /// A single value, by its key in [`layout::FIELDS`].
    Value(&'static str),
    /// How many of an item, by its ID.
    Item(usize),
    /// A demon's stat total: its slot in the demon table, and the stat (2 Strength to 6 Luck).
    DemonStat(usize, usize),
    /// A skill slot, held as how it was learned (high 32 bits) and the skill's ID (low).
    Skill(SkillHolder, usize),
    /// The stat total a demon summoned from the Compendium will have: its ID, and the stat.
    CompendiumStat(u16, usize),
    /// An essence, by its item ID: its status (high byte) and amount (low byte).
    Essence(usize),
    /// A miracle's state byte, by its ID.
    Miracle(u16),
    /// Registering a demon in stock in the Compendium, or updating its registration, by its
    /// ID: 0 left as it is, else its stock slot plus 1. Only for demons not registered as they
    /// are now.
    Register(u16),
    /// Registering a demon the player hasn't had, as the game's tables have it at its base
    /// level, by its ID: 0 not, 1 registered.
    NewEntry(u16),
    /// How many Miman have been found.
    MimanFound,
}

/// What a miracle's state means, in words.
pub fn miracle_state(state: u8) -> &'static str {
    use crate::layout::miracles::{BOUGHT, ENABLED, SEEN};
    match state {
        0 => "Not available",
        s if s & BOUGHT != 0 && s & ENABLED != 0 => "Learned",
        s if s & BOUGHT != 0 => "Learned, switched off",
        s if s & SEEN != 0 => "Available",
        _ => "Unknown",
    }
}

/// An essence's (amount, status) as a field's value.
pub fn essence_value(amount: u8, status: u8) -> u64 {
    ((status as u64) << 8) | amount as u64
}

/// An essence field's value as (amount, status).
pub fn essence_parts(value: u64) -> (u8, u8) {
    (value as u8, (value >> 8) as u8)
}

/// What an essence's (amount, status) means, in words.
pub fn essence_state(amount: u8, status: u8) -> &'static str {
    use crate::layout::items::essence::{NEW, SEEN, USED};
    match (amount, status) {
        (0, 0) => "Not found",
        (0, _) => "Used",
        (_, s) if s & USED != 0 => "Held, used before",
        (_, s) if s & SEEN == 0 && s & NEW != 0 => "Held, new",
        _ => "Held",
    }
}

/// A skill slot as a field's value.
pub fn skill_value(learn: u32, id: u32) -> u64 {
    ((learn as u64) << 32) | id as u64
}

/// A skill slot's value as (how learned, skill ID).
pub fn skill_parts(value: u64) -> (u32, u32) {
    ((value >> 32) as u32, value as u32)
}

impl Field {
    pub fn def(self) -> Option<&'static FieldDef> {
        match self {
            Field::Value(key) => layout::field_named(key),
            _ => None,
        }
    }

    pub fn label(self) -> String {
        match self {
            Field::Value(key) => layout::field_named(key).map_or(key, |f| f.label).to_owned(),
            Field::Item(id) => format!("Item #{id}"),
            Field::DemonStat(slot, stat) => {
                format!("Demon slot {slot}: {}", demon::STAT_NAMES[stat])
            }
            Field::Skill(_, i) => format!("Skill {}", i + 1),
            Field::CompendiumStat(id, stat) => {
                format!("Compendium #{id}: {}", demon::STAT_NAMES[stat])
            }
            Field::Essence(id) => format!("Essence #{id}"),
            Field::Miracle(id) => format!("Miracle #{id}"),
            Field::Register(id) | Field::NewEntry(id) => format!("Demon #{id}: Compendium"),
            Field::MimanFound => "Miman found".to_owned(),
        }
    }

    /// Whether a change to it has loaded in the game with the new value.
    pub fn tried(self) -> bool {
        match self {
            Field::Value(key) => layout::tried(key),
            // Amounts changed, and items added from none, both loaded in the game.
            Field::Item(_) => true,
            // Pixie's Magic and Slime's Vitality raised to 20, and Loki's HP and MP: loaded in
            // the game.
            // Strength to Luck, then HP and MP, for demons summoned from the Compendium too.
            Field::DemonStat(..) | Field::CompendiumStat(..) => true,
            // Changed, taken away and added, for the Nahobino, demons and Compendium entries:
            // all loaded in the game.
            Field::Skill(..) => true,
            // Added, taken out and put back: all loaded in the game.
            Field::Essence(_) => true,
            // Made available, learned with prerequisites, and Divine Garrison VII's stock:
            // all as expected in the game.
            Field::Miracle(_) => true,
            // Updated from slot 1, one demon with a skill added first: as it was in the game.
            Field::Register(_) => true,
            // Kelpie, never had, registered at its base level: in the Compendium in the game.
            Field::NewEntry(_) => true,
            // Raised from 28 to 40 in slot 4: Gustave gave the rewards for 30, 35 and 40.
            Field::MimanFound => true,
        }
    }

    pub fn is_stat(self) -> bool {
        matches!(self, Field::Value(key) if stats::TOTALS.contains(&key))
    }
}

/// The single values the editor offers, in the layout's order.
pub fn value_fields() -> Vec<Field> {
    layout::FIELDS
        .iter()
        .filter(|f| f.editable)
        .map(|f| Field::Value(f.key))
        .collect()
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Change {
    pub field: Field,
    pub before: u64,
    pub after: u64,
}

/// One step of undo: each field it changed, from what to what.
#[derive(Clone, Debug)]
struct Step {
    edits: Vec<(Field, u64, u64)>,
    /// When it was made, for merging quick repeated edits.
    at: f64,
}

pub struct Session {
    slot: PathBuf,
    /// The slot's file as it was opened. A write is refused if the slot no longer holds it.
    opened: Vec<u8>,
    /// The save as opened.
    save: GameSave,
    summary: Summary,
    /// The value of every field the editor offers, as it is now.
    values: BTreeMap<Field, u64>,
    undo: Vec<Step>,
    redo: Vec<Step>,
    /// Names and limits from the game's own files, once they have been read.
    game: Option<Arc<GameData>>,
}

impl Session {
    pub fn open(slot: &Path) -> Result<Session> {
        let opened = std::fs::read(slot).with_context(|| format!("reading {}", slot.display()))?;
        if container::is_decrypted(&opened) {
            bail!("this is a decrypted copy of a save, not a slot the game reads");
        }
        let save = GameSave::from_file_bytes(&opened)?;
        save.check_layout()?;
        if !save.hash_ok() {
            bail!(
                "the slot's hash doesn't match its contents, so the game may refuse it. It \
                 was left alone"
            );
        }
        let summary = Summary::of(&save)?;
        let mut values: BTreeMap<Field, u64> = value_fields()
            .into_iter()
            .map(|f| match f {
                Field::Value(key) => (f, save.int(key)),
                // `value_fields` only gives single values.
                _ => unreachable!(),
            })
            .collect();
        for id in (0..items::COUNT).filter(|&id| items::kind(id).editable()) {
            values.insert(Field::Item(id), save.item(id).unwrap_or(0) as u64);
        }
        for d in save.demons() {
            if save
                .registration(d.slot)
                .is_some_and(|r| r != Registration::Current)
            {
                values.insert(Field::Register(d.id), 0);
            }
        }
        values.insert(Field::MimanFound, save.miman_found());
        for id in 0..layout::miracles::COUNT as u16 {
            if let Some(state) = save.miracle(id) {
                values.insert(Field::Miracle(id), state as u64);
            }
        }
        for id in (0..items::COUNT).filter(|&id| items::kind(id) == items::Kind::Essence) {
            if let Some((amount, status)) = save.essence(id) {
                values.insert(Field::Essence(id), essence_value(amount, status));
            }
        }
        let holders: Vec<SkillHolder> = std::iter::once(SkillHolder::Nahobino)
            .chain(
                save.demons()
                    .into_iter()
                    .map(|d| SkillHolder::Demon(d.slot)),
            )
            .chain(
                save.compendium()
                    .into_iter()
                    .map(|r| SkillHolder::Compendium(r.id)),
            )
            .collect();
        for r in save.compendium() {
            for stat in demon::EDITABLE_STATS {
                if let Some((natural, bonus)) = save.compendium_stat(r.id, stat) {
                    values.insert(Field::CompendiumStat(r.id, stat), natural + bonus);
                }
            }
        }
        for holder in holders {
            for i in 0..layout::SKILL_SLOTS {
                if let Some((learn, id)) = save.skill_slot(holder, i) {
                    values.insert(Field::Skill(holder, i), skill_value(learn, id));
                }
            }
        }
        for d in save.demons() {
            for stat in demon::EDITABLE_STATS {
                if let Some((_, _, total)) = save.demon_stat(d.slot, stat) {
                    values.insert(Field::DemonStat(d.slot, stat), total);
                }
            }
        }
        Ok(Session {
            slot: slot.to_owned(),
            opened,
            save,
            summary,
            values,
            undo: Vec::new(),
            redo: Vec::new(),
            game: None,
        })
    }

    /// Gives the session the game's names and limits.
    pub fn set_game(&mut self, game: Arc<GameData>) {
        self.game = Some(game);
    }

    pub fn game(&self) -> Option<&GameData> {
        self.game.as_deref()
    }

    /// What to call a field: an item by its name, where the game's files have been read.
    pub fn label(&self, field: Field) -> String {
        match (field, self.game()) {
            (Field::Item(id) | Field::Essence(id), Some(game)) => game
                .item_name(id)
                .map_or_else(|| field.label(), str::to_owned),
            (Field::Miracle(id), Some(game)) => game
                .miracle(id)
                .map_or_else(|| field.label(), |m| m.name.clone()),
            (Field::Register(id) | Field::NewEntry(id), _) => format!(
                "{}: Compendium",
                self.demon_name(id)
                    .map_or_else(|| format!("Demon #{id}"), str::to_owned)
            ),
            (Field::DemonStat(slot, stat), _) => {
                format!("{}: {}", self.demon_label(slot), demon::STAT_NAMES[stat])
            }
            (Field::Skill(holder, i), _) => {
                format!("{}: skill {}", self.holder_label(holder), i + 1)
            }
            (Field::CompendiumStat(id, stat), _) => format!(
                "{}: {}",
                self.holder_label(SkillHolder::Compendium(id)),
                demon::STAT_NAMES[stat]
            ),
            _ => field.label(),
        }
    }

    /// What to call the demon in a slot: its name, or its number in the game's tables.
    pub fn demon_label(&self, slot: usize) -> String {
        let id = self
            .save
            .demons()
            .into_iter()
            .find(|d| d.slot == slot)
            .map_or(0, |d| d.id);
        self.demon_name(id)
            .map_or_else(|| format!("Demon #{id}"), str::to_owned)
    }

    /// The most of an item the game lets the player hold: from its own table where known,
    /// else 99. Never less than the slot holds.
    pub fn item_limit(&self, id: usize) -> u64 {
        let game = self.game().and_then(|g| g.item_limit(id)).map(u64::from);
        game.unwrap_or(items::MAX)
            .max(self.original(Field::Item(id)))
    }

    /// A value as the panels show it: a skill by name, a number grouped by thousands.
    pub fn value_text(&self, field: Field, value: u64) -> String {
        match field {
            Field::Essence(_) => {
                let (amount, status) = essence_parts(value);
                essence_state(amount, status).to_owned()
            }
            Field::Miracle(_) => miracle_state(value as u8).to_owned(),
            Field::NewEntry(id) => match (value, self.game().and_then(|g| g.demon_base(id))) {
                (0, _) => "Not registered".to_owned(),
                (_, Some(base)) => format!("Registered at level {}", base.level),
                (_, None) => "Registered".to_owned(),
            },
            Field::Register(id) => match (value, self.save.can_register(id)) {
                (0, true) => "Not registered".to_owned(),
                (0, false) => "Out of date".to_owned(),
                (_, true) => "Registered".to_owned(),
                (_, false) => "Updated".to_owned(),
            },
            Field::Skill(..) => match skill_parts(value).1 {
                0 => "none".to_owned(),
                id => self.skill_label(id),
            },
            _ => crate::ui::widgets::grouped(value),
        }
    }

    pub fn holder_label(&self, holder: SkillHolder) -> String {
        match holder {
            SkillHolder::Nahobino => "Nahobino".to_owned(),
            SkillHolder::Demon(slot) => self.demon_label(slot),
            SkillHolder::Compendium(id) => format!(
                "{} in the Compendium",
                self.demon_name(id)
                    .map_or_else(|| format!("Demon #{id}"), str::to_owned)
            ),
        }
    }

    /// A holder's skill slots as they are now, as (how learned, skill ID).
    pub fn skills(&self, holder: SkillHolder) -> [(u32, u32); layout::SKILL_SLOTS] {
        std::array::from_fn(|i| skill_parts(self.value(Field::Skill(holder, i)).unwrap_or(0)))
    }

    /// The skills a holder may be given that it doesn't have, by name. Empty until the game's
    /// files are read.
    pub fn offerable_skills(&self, holder: SkillHolder) -> Vec<(u32, String)> {
        let Some(game) = self.game() else {
            return Vec::new();
        };
        let demon = match holder {
            SkillHolder::Nahobino => None,
            SkillHolder::Demon(slot) => Some(
                self.save
                    .demons()
                    .into_iter()
                    .find(|d| d.slot == slot)
                    .map_or(0, |d| d.id),
            ),
            SkillHolder::Compendium(id) => Some(id),
        };
        let held = self.skills(holder);
        game.skills_for(demon)
            .into_iter()
            .filter(|(id, _)| !held.iter().any(|&(_, h)| h == *id))
            .map(|(id, name)| (id, name.to_owned()))
            .collect()
    }

    /// Sets all of a holder's skill slots as one step of undo. Skills stay packed from the
    /// first slot, with no skill twice, as the game keeps them.
    fn set_skills(&mut self, holder: SkillHolder, slots: Vec<(u32, u32)>, time: f64) {
        let mut packed: Vec<(u32, u32)> = Vec::new();
        for (learn, id) in slots {
            if id != 0 && !packed.iter().any(|&(_, h)| h == id) {
                packed.push((learn, id));
            }
        }
        packed.truncate(layout::SKILL_SLOTS);
        let before = self.skills(holder);
        let edits = (0..layout::SKILL_SLOTS)
            .map(|i| {
                let (learn, id) = packed.get(i).copied().unwrap_or((before[i].0, 0));
                let field = Field::Skill(holder, i);
                let now = skill_value(before[i].0, before[i].1);
                (field, now, skill_value(learn, id))
            })
            .collect();
        self.record(edits, time);
        if let Some(step) = self.undo.last_mut() {
            step.at = f64::NEG_INFINITY;
        }
    }

    /// Gives a holder a skill in its first empty slot.
    pub fn add_skill(&mut self, holder: SkillHolder, id: u32, time: f64) {
        let mut slots = self.skills(holder).to_vec();
        if let Some(empty) = slots.iter_mut().find(|s| s.1 == 0) {
            *empty = (LEARNED, id);
        }
        self.set_skills(holder, slots, time);
    }

    /// Puts a skill in place of the one in slot `i`.
    pub fn replace_skill(&mut self, holder: SkillHolder, i: usize, id: u32, time: f64) {
        let mut slots = self.skills(holder).to_vec();
        if let Some(slot) = slots.get_mut(i) {
            *slot = (LEARNED, id);
        }
        self.set_skills(holder, slots, time);
    }

    /// Takes away the skill in slot `i`; the ones after it move up.
    pub fn remove_skill(&mut self, holder: SkillHolder, i: usize, time: f64) {
        let mut slots = self.skills(holder).to_vec();
        if i < slots.len() {
            slots.remove(i);
        }
        self.set_skills(holder, slots, time);
    }

    /// Puts all of a holder's skills back as the slot has them.
    pub fn revert_skills(&mut self, holder: SkillHolder, time: f64) {
        let slots = (0..layout::SKILL_SLOTS)
            .map(|i| skill_parts(self.original(Field::Skill(holder, i))))
            .collect::<Vec<_>>();
        let before = self.skills(holder);
        let edits = slots
            .iter()
            .enumerate()
            .map(|(i, &(learn, id))| {
                (
                    Field::Skill(holder, i),
                    skill_value(before[i].0, before[i].1),
                    skill_value(learn, id),
                )
            })
            .collect();
        self.record(edits, time);
        if let Some(step) = self.undo.last_mut() {
            step.at = f64::NEG_INFINITY;
        }
    }

    /// An essence as it is now, as (amount, status).
    pub fn essence(&self, id: usize) -> (u8, u8) {
        essence_parts(self.value(Field::Essence(id)).unwrap_or(0))
    }

    /// Puts an essence in the inventory or takes it out, as the game would: one never found
    /// arrives new, as from a box; one taken out is marked used, the game's only way to lose
    /// one, unless it was never found before this session, when it goes back to that.
    pub fn set_essence_held(&mut self, id: usize, held: bool, time: f64) {
        use crate::layout::items::essence::{NEW, SEEN, USED};
        let field = Field::Essence(id);
        let Some(now) = self.value(field) else {
            return;
        };
        let (_, status) = essence_parts(now);
        let (_, was_status) = essence_parts(self.original(field));
        let after = match (held, was_status) {
            (true, _) if status == 0 => essence_value(1, NEW),
            (true, _) => essence_value(1, status),
            (false, 0) => essence_value(0, 0),
            (false, _) => essence_value(0, status | NEW | SEEN | USED),
        };
        self.record(vec![(field, now, after)], time);
        if let Some(step) = self.undo.last_mut() {
            step.at = f64::NEG_INFINITY;
        }
    }

    /// A stat as it is now: (natural, bonuses, what skills add). Skills' share is as the slot
    /// has it; a change moves only the bonuses.
    pub fn stat_parts(&self, field: Field) -> Option<(u64, u64, u64)> {
        let now = self.value(field)?;
        let (natural, bonus, total) = match field {
            Field::Value(key) if field.is_stat() => (
                self.save.natural(key),
                self.save.bonus(key),
                self.save.int(key),
            ),
            Field::DemonStat(slot, stat) => self.save.demon_stat(slot, stat)?,
            Field::CompendiumStat(id, stat) => {
                let (natural, bonus) = self.save.compendium_stat(id, stat)?;
                (natural, bonus, natural + bonus)
            }
            _ => return None,
        };
        let extra = total.saturating_sub(natural + bonus);
        Some((natural, now.saturating_sub(natural + extra), extra))
    }

    /// A stat's hint: its natural value, its bonuses, and what skills add, if anything.
    pub fn stat_hint(&self, field: Field) -> String {
        match self.stat_parts(field) {
            Some((natural, bonus, 0)) => format!("Natural {natural} · bonuses {bonus}"),
            Some((natural, bonus, extra)) => {
                format!("Natural {natural} · bonuses {bonus} · skills add {extra}")
            }
            None => String::new(),
        }
    }

    /// Whether the demon will be registered in the Compendium, or its registration updated,
    /// on writing.
    pub fn registering(&self, id: u16) -> bool {
        self.value(Field::Register(id)).is_some_and(|v| v != 0)
    }

    /// Registers the demon in a stock slot in the Compendium, or updates its registration, on
    /// writing; or (`false`) doesn't.
    pub fn set_registering(&mut self, slot: usize, id: u16, register: bool, time: f64) {
        let field = Field::Register(id);
        let Some(now) = self.value(field) else {
            return;
        };
        let after = if register { slot as u64 + 1 } else { 0 };
        self.record(vec![(field, now, after)], time);
        if let Some(step) = self.undo.last_mut() {
            step.at = f64::NEG_INFINITY;
        }
    }

    /// Whether a demon never had will be registered in the Compendium on writing.
    pub fn adding(&self, id: u16) -> bool {
        self.value(Field::NewEntry(id)).is_some_and(|v| v != 0)
    }

    /// Registers a demon never had in the Compendium on writing, at its base level, or
    /// (`false`) doesn't. Only a demon the Compendium can hold, not registered, and not in
    /// stock (which registers from the Demons tab, as it is), can be.
    pub fn set_adding(&mut self, id: u16, add: bool, time: f64) {
        let offered = self.game().and_then(|g| g.demon_base(id)).is_some()
            && self.save.can_register(id)
            && !self.save.demons().iter().any(|d| d.id == id);
        if !offered {
            return;
        }
        let field = Field::NewEntry(id);
        let now = *self.values.entry(field).or_insert(0);
        self.record(vec![(field, now, add as u64)], time);
        if let Some(step) = self.undo.last_mut() {
            step.at = f64::NEG_INFINITY;
        }
    }

    /// The demons the Compendium can hold that could be registered here: not registered, not
    /// in stock, and not already being registered.
    pub fn addable(&self) -> Vec<&crate::gamedata::DemonBase> {
        let Some(game) = self.game() else {
            return Vec::new();
        };
        let stock: Vec<u16> = self.save.demons().iter().map(|d| d.id).collect();
        game.compendium_demons()
            .into_iter()
            .filter(|d| {
                self.save.can_register(d.id) && !stock.contains(&d.id) && !self.adding(d.id)
            })
            .collect()
    }

    /// The demons being registered new, by ID.
    pub fn being_added(&self) -> Vec<u16> {
        self.values
            .iter()
            .filter_map(|(f, &v)| match f {
                Field::NewEntry(id) if v != 0 => Some(*id),
                _ => None,
            })
            .collect()
    }

    /// A miracle's state as it is now.
    pub fn miracle(&self, id: u16) -> u8 {
        self.value(Field::Miracle(id)).unwrap_or(0) as u8
    }

    /// Sets a miracle to not available (0), available (`SEEN`) or learned (`LEARNED`),
    /// keeping prerequisites whole as the game does: learning one learns what it needs first,
    /// and unlearning one makes what needs it available instead of learned. One step of undo.
    pub fn set_miracle(&mut self, id: u16, state: u8, time: f64) {
        use crate::layout::miracles::{BOUGHT, LEARNED, SEEN};
        let Some(game) = self.game.clone() else {
            return;
        };
        let mut targets: Vec<(u16, u8)> = vec![(id, state)];
        if state & BOUGHT != 0 {
            // Each prerequisite, back to the first.
            let mut at = game.miracle(id).and_then(|m| m.prerequisite);
            while let Some(pre) = at {
                if self.miracle(pre) & BOUGHT == 0 {
                    targets.push((pre, LEARNED));
                }
                at = game.miracle(pre).and_then(|m| m.prerequisite);
            }
        } else {
            // Everything learned that needs this, directly or not.
            let mut dropped = vec![id];
            while let Some(gone) = dropped.pop() {
                for m in game.miracles() {
                    if m.prerequisite == Some(gone) && self.miracle(m.id) & BOUGHT != 0 {
                        targets.push((m.id, SEEN));
                        dropped.push(m.id);
                    }
                }
            }
        }
        let edits = targets
            .into_iter()
            .map(|(m, after)| {
                let field = Field::Miracle(m);
                (field, self.value(field).unwrap_or(0), after as u64)
            })
            .collect();
        self.record(edits, time);
        if let Some(step) = self.undo.last_mut() {
            step.at = f64::NEG_INFINITY;
        }
    }

    /// What to call a skill: its name, or its number in the game's tables.
    pub fn skill_label(&self, id: u32) -> String {
        self.game()
            .and_then(|g| g.skill_name(id))
            .map_or_else(|| format!("Skill #{id}"), str::to_owned)
    }

    /// A demon's name, where the game's files have been read.
    pub fn demon_name(&self, id: u16) -> Option<&str> {
        self.game()?.demon_name(id as usize)
    }

    pub fn slot(&self) -> &Path {
        &self.slot
    }

    /// The slot's number: 7 for `GameSave07.sav`.
    pub fn slot_number(&self) -> Option<u32> {
        crate::slots::number_of(&self.slot)
    }

    /// The save as opened, for showing what can't be edited.
    pub fn save(&self) -> &GameSave {
        &self.save
    }

    pub fn summary(&self) -> &Summary {
        &self.summary
    }

    pub fn value(&self, field: Field) -> Option<u64> {
        self.values.get(&field).copied()
    }

    /// The value as the slot holds it.
    pub fn original(&self, field: Field) -> u64 {
        match field {
            Field::Value(key) => self.save.int(key),
            Field::Item(id) => self.save.item(id).unwrap_or(0) as u64,
            Field::DemonStat(slot, stat) => self
                .save
                .demon_stat(slot, stat)
                .map_or(0, |(_, _, total)| total),
            Field::Skill(holder, i) => self
                .save
                .skill_slot(holder, i)
                .map_or(0, |(learn, id)| skill_value(learn, id)),
            Field::CompendiumStat(id, stat) => self
                .save
                .compendium_stat(id, stat)
                .map_or(0, |(natural, bonus)| natural + bonus),
            Field::Essence(id) => self
                .save
                .essence(id)
                .map_or(0, |(amount, status)| essence_value(amount, status)),
            Field::Miracle(id) => self.save.miracle(id).unwrap_or(0) as u64,
            Field::Register(_) | Field::NewEntry(_) => 0,
            Field::MimanFound => self.save.miman_found(),
        }
    }

    /// What a field may be set to.
    pub fn range(&self, field: Field) -> RangeInclusive<u64> {
        match field {
            Field::Value(key) if field.is_stat() => {
                // From natural plus what skills add, to 999 before skills.
                let extra = self.save.int(key) - self.save.natural(key) - self.save.bonus(key);
                self.save.natural(key) + extra..=stats::MAX + extra
            }
            Field::Value(key) => {
                let max = layout::field_named(key)
                    .and_then(|f| f.ty.max())
                    .unwrap_or(0);
                0..=MAX_AMOUNT.min(max)
            }
            Field::Item(id) => 0..=self.item_limit(id),
            Field::DemonStat(slot, stat) => {
                let (natural, bonus, total) = self.save.demon_stat(slot, stat).unwrap_or_default();
                let extra = total.saturating_sub(natural + bonus);
                natural + extra..=stats::MAX + extra
            }
            Field::Skill(..) | Field::Essence(_) | Field::Miracle(_) | Field::Register(_) => {
                0..=u64::MAX
            }
            Field::NewEntry(_) => 0..=1,
            Field::MimanFound => 0..=layout::miman::TOTAL,
            Field::CompendiumStat(id, stat) => {
                let natural = self.save.compendium_stat(id, stat).map_or(0, |(n, _)| n);
                natural..=stats::MAX
            }
        }
    }

    pub fn changes(&self) -> Vec<Change> {
        self.values
            .iter()
            .filter_map(|(&field, &after)| {
                let before = self.original(field);
                (before != after).then_some(Change {
                    field,
                    before,
                    after,
                })
            })
            .collect()
    }

    pub fn is_dirty(&self) -> bool {
        !self.changes().is_empty()
    }

    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }

    fn record(&mut self, edits: Vec<(Field, u64, u64)>, time: f64) {
        let edits: Vec<_> = edits.into_iter().filter(|(_, a, b)| a != b).collect();
        if edits.is_empty() {
            return;
        }
        for &(field, _, after) in &edits {
            self.values.insert(field, after);
        }
        self.redo.clear();
        // A quick run of edits to one field, as from holding a button, is one step.
        if let (Some(last), [(field, _, after)]) = (self.undo.last_mut(), edits.as_slice()) {
            if let [(last_field, _, last_after)] = last.edits.as_mut_slice() {
                if last_field == field && time - last.at < MERGE {
                    *last_after = *after;
                    last.at = time;
                    return;
                }
            }
        }
        self.undo.push(Step { edits, at: time });
    }

    /// Sets a field, within its range. `time` is the interface's clock, in seconds.
    pub fn set(&mut self, field: Field, value: u64, time: f64) {
        let Some(&now) = self.values.get(&field) else {
            return;
        };
        let range = self.range(field);
        let value = value.clamp(*range.start(), *range.end());
        self.record(vec![(field, now, value)], time);
    }

    pub fn revert(&mut self, field: Field, time: f64) {
        let Some(&now) = self.values.get(&field) else {
            return;
        };
        let original = self.original(field);
        self.record(vec![(field, now, original)], time);
        // A revert is a step of its own, never merged into the edit before it.
        if let Some(step) = self.undo.last_mut() {
            step.at = f64::NEG_INFINITY;
        }
    }

    pub fn revert_all(&mut self, time: f64) {
        let edits = self
            .changes()
            .into_iter()
            .map(|c| (c.field, c.after, c.before))
            .collect();
        self.record(edits, time);
        if let Some(step) = self.undo.last_mut() {
            step.at = f64::NEG_INFINITY;
        }
    }

    pub fn undo(&mut self) {
        if let Some(step) = self.undo.pop() {
            for &(field, before, _) in &step.edits {
                self.values.insert(field, before);
            }
            self.redo.push(step);
        }
    }

    pub fn redo(&mut self) {
        if let Some(mut step) = self.redo.pop() {
            for &(field, _, after) in &step.edits {
                self.values.insert(field, after);
            }
            step.at = f64::NEG_INFINITY;
            self.undo.push(step);
        }
    }

    /// The save with the changes made, decrypted.
    fn edited(&self) -> Result<GameSave> {
        let mut save = self.save.clone();
        for change in self.changes() {
            match change.field {
                Field::Value(key) => {
                    let def = layout::field_named(key).context("an unknown field")?;
                    save.set(def, change.after)?;
                }
                Field::Item(id) => save.set_item(id, change.after.min(255) as u8)?,
                Field::DemonStat(slot, stat) => save.set_demon_stat(slot, stat, change.after)?,
                Field::Skill(holder, i) => {
                    let (learn, id) = skill_parts(change.after);
                    save.set_skill_slot(holder, i, learn, id)?
                }
                Field::CompendiumStat(id, stat) => {
                    save.set_compendium_stat(id, stat, change.after)?
                }
                Field::Essence(id) => {
                    let (amount, status) = essence_parts(change.after);
                    save.set_essence(id, amount, status)?
                }
                Field::Miracle(id) => save.set_miracle(id, change.after as u8)?,
                Field::Register(id) => {
                    let registered = save.register(change.after as usize - 1)?;
                    if registered != id {
                        bail!("the demon to register moved in the stock");
                    }
                }
                Field::MimanFound => save.set_miman_found(change.after)?,
                Field::NewEntry(id) => {
                    let base = self
                        .game()
                        .and_then(|g| g.demon_base(id))
                        .context("the game's demon tables aren't loaded")?;
                    save.register_new(base)?
                }
            }
        }
        Ok(save)
    }

    /// Writes the changes over the slot, after backing it up, and carries on from what was
    /// written. Returns the backup.
    pub fn write(&mut self, backups: &Path) -> Result<PathBuf> {
        let edited = self.edited()?;
        let backup = write::overwrite_slot(&self.slot, &self.opened, &edited.plain, backups)?;
        let mut reopened = Session::open(&self.slot)
            .context("the slot was written and checked, but opening it again failed")?;
        reopened.game = self.game.clone();
        for change in self.changes() {
            let held = match change.field {
                // Registered as it is now.
                Field::NewEntry(id) => !reopened.save.can_register(id),
                Field::Register(id) => reopened.save.demons().iter().any(|d| {
                    d.id == id && reopened.save.registration(d.slot) == Some(Registration::Current)
                }),
                field => reopened.original(field) == change.after,
            };
            if !held {
                bail!("the slot doesn't hold the new {}", change.field.label());
            }
        }
        *self = reopened;
        Ok(backup)
    }

    /// Puts a backup back over the slot, after backing up what the slot holds, and carries
    /// on from it. Any changes not yet written are dropped. Returns the new backup.
    pub fn restore(&mut self, backup: &Path, backups: &Path) -> Result<PathBuf> {
        let bytes =
            std::fs::read(backup).with_context(|| format!("reading {}", backup.display()))?;
        let (plain, encrypted) = container::open(&bytes)?;
        if !encrypted || !container::hash_ok(&plain) {
            bail!("{} isn't a save the game wrote", backup.display());
        }
        GameSave::from_plain(plain.clone())?.check_layout()?;
        let kept = write::overwrite_slot(&self.slot, &self.opened, &plain, backups)?;
        let game = self.game.clone();
        *self = Session::open(&self.slot)
            .context("the backup was put back, but opening the slot again failed")?;
        self.game = game;
        Ok(kept)
    }

    /// This slot's backups, newest first.
    pub fn backups(&self, backups: &Path) -> Vec<PathBuf> {
        write::backups_of(&self.slot, backups)
    }
}
