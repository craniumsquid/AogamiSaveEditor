//! A slot open for editing: the values that can be changed, what has been changed, undo and
//! redo, and writing the result back over the slot.
//!
//! A value is offered when it is marked editable. Those tried in the game ([`layout::TRIED`])
//! are plain; the others are offered marked as untried, so they can be tried from the app.
//! Nothing is written until [`Session::write`], which goes through
//! [`crate::write::overwrite_slot`]: a backup first, then the slot, then a check.

use crate::container;
use crate::game::GameSave;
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
}

impl Field {
    pub fn def(self) -> Option<&'static FieldDef> {
        match self {
            Field::Value(key) => layout::field_named(key),
            Field::Item(_) | Field::DemonStat(..) => None,
        }
    }

    pub fn label(self) -> String {
        match self {
            Field::Value(key) => layout::field_named(key).map_or(key, |f| f.label).to_owned(),
            Field::Item(id) => format!("Item #{id}"),
            Field::DemonStat(slot, stat) => {
                format!("Demon slot {slot}: {}", demon::STAT_NAMES[stat])
            }
        }
    }

    /// Whether a change to it has loaded in the game with the new value.
    pub fn tried(self) -> bool {
        match self {
            Field::Value(key) => layout::tried(key),
            // Amounts changed, and items added from none, both loaded in the game.
            Field::Item(_) => true,
            // Pixie's Magic and Slime's Vitality, raised to 20, loaded in the game.
            Field::DemonStat(..) => true,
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
                Field::Item(_) | Field::DemonStat(..) => unreachable!(),
            })
            .collect();
        for id in (0..items::COUNT).filter(|&id| items::kind(id).editable()) {
            values.insert(Field::Item(id), save.item(id).unwrap_or(0) as u64);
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
            (Field::Item(id), Some(game)) => game
                .item_name(id)
                .map_or_else(|| field.label(), str::to_owned),
            (Field::DemonStat(slot, stat), _) => {
                format!("{}: {}", self.demon_label(slot), demon::STAT_NAMES[stat])
            }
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
        }
    }

    /// What a field may be set to.
    pub fn range(&self, field: Field) -> RangeInclusive<u64> {
        match field {
            Field::Value(key) if field.is_stat() => self.save.natural(key)..=stats::MAX,
            Field::Value(key) => {
                let max = layout::field_named(key)
                    .and_then(|f| f.ty.max())
                    .unwrap_or(0);
                0..=MAX_AMOUNT.min(max)
            }
            Field::Item(id) => 0..=self.item_limit(id),
            Field::DemonStat(slot, stat) => {
                let natural = self.save.demon_stat(slot, stat).map_or(0, |(n, _, _)| n);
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
            if reopened.original(change.field) != change.after {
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
