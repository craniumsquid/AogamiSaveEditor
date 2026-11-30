//! A slot open for editing: the values that can be changed, what has been changed, undo and
//! redo, and writing the result back over the slot.
//!
//! Only fields that have been tried in the game ([`layout::TRIED`]) are offered. Nothing is
//! written until [`Session::write`], which goes through [`crate::write::overwrite_slot`]:
//! a backup first, then the slot, then a check.

use crate::container;
use crate::game::GameSave;
use crate::layout::{self, FieldDef};
use crate::slots::Summary;
use crate::write;
use anyhow::{bail, Context, Result};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// Edits to one field closer together than this, in seconds, are one step for undo.
const MERGE: f64 = 1.0;

/// The most the editor lets Macca or Glory be. Larger amounts haven't been tried in the game,
/// and seven digits is what its menus have room for.
pub const MAX_AMOUNT: u64 = 9_999_999;

/// A value the editor offers, named by its key in [`layout::FIELDS`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Field(pub &'static str);

impl Field {
    pub fn def(self) -> &'static FieldDef {
        layout::field_named(self.0).expect("a field the editor offers is in the layout")
    }

    pub fn label(self) -> &'static str {
        self.def().label
    }

    pub fn max(self) -> u64 {
        MAX_AMOUNT.min(self.def().ty.max().unwrap_or(0))
    }
}

/// The fields the editor offers: editable, and tried in the game.
pub fn fields() -> Vec<Field> {
    layout::FIELDS
        .iter()
        .filter(|f| f.editable && layout::tried(f.key))
        .map(|f| Field(f.key))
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
        let values = fields().into_iter().map(|f| (f, save.int(f.0))).collect();
        Ok(Session {
            slot: slot.to_owned(),
            opened,
            save,
            summary,
            values,
            undo: Vec::new(),
            redo: Vec::new(),
        })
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
        self.save.int(field.0)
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
        let value = value.min(field.max());
        self.record(vec![(field, now, value)], time);
    }

    pub fn revert(&mut self, field: Field, time: f64) {
        let original = self.original(field);
        self.set(field, original, time);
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
            save.set(change.field.def(), change.after)?;
        }
        Ok(save)
    }

    /// Writes the changes over the slot, after backing it up, and carries on from what was
    /// written. Returns the backup.
    pub fn write(&mut self, backups: &Path) -> Result<PathBuf> {
        let edited = self.edited()?;
        let backup = write::overwrite_slot(&self.slot, &self.opened, &edited.plain, backups)?;
        let reopened = Session::open(&self.slot)
            .context("the slot was written and checked, but opening it again failed")?;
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
        *self = Session::open(&self.slot)
            .context("the backup was put back, but opening the slot again failed")?;
        Ok(kept)
    }

    /// This slot's backups, newest first.
    pub fn backups(&self, backups: &Path) -> Vec<PathBuf> {
        write::backups_of(&self.slot, backups)
    }
}
