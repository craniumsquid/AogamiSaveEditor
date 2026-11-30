//! The Changes panel: every difference from the slot as opened, each with its own way back,
//! and the way out.

use super::widgets::{self, Kind};
use super::{browser, theme, Action};
use crate::game::SkillHolder;
use crate::session::{skill_parts, Field, Session};
use eframe::egui::{self, Align, Frame, Layout, Margin, Rounding, Ui};
use std::collections::BTreeMap;

/// One line of the list of changes. A holder's skills are one line however many slots
/// changed, since they are reverted together.
pub struct Entry {
    pub label: String,
    pub before: String,
    pub after: String,
    pub tried: bool,
    /// What its revert button does, and the button's tooltip.
    pub revert: Action,
    pub revert_tip: String,
}

/// The changes, as lines to show.
pub fn entries(session: &Session) -> Vec<Entry> {
    let mut out = Vec::new();
    let mut skills: BTreeMap<SkillHolder, ()> = BTreeMap::new();
    for change in session.changes() {
        match change.field {
            Field::Skill(holder, _) => {
                skills.insert(holder, ());
            }
            field => {
                let before = session.value_text(field, change.before);
                // A miracle goes back through its prerequisites, so none is left learned
                // without what it needs.
                let revert = match field {
                    Field::Miracle(id) => Action::SetMiracle(id, change.before as u8),
                    _ => Action::Revert(field),
                };
                out.push(Entry {
                    label: session.label(field),
                    after: session.value_text(field, change.after),
                    tried: field.tried(),
                    revert,
                    revert_tip: format!("Put back {before}"),
                    before,
                })
            }
        }
    }
    for holder in skills.into_keys() {
        let now: Vec<u32> = session.skills(holder).iter().map(|s| s.1).collect();
        let was: Vec<u32> = (0..crate::layout::SKILL_SLOTS)
            .map(|i| skill_parts(session.original(Field::Skill(holder, i))).1)
            .collect();
        let names = |ids: Vec<u32>| -> String {
            let names: Vec<String> = ids.into_iter().map(|id| session.skill_label(id)).collect();
            match names.is_empty() {
                true => "none".to_owned(),
                false => names.join(", "),
            }
        };
        let removed = was
            .iter()
            .copied()
            .filter(|id| *id != 0 && !now.contains(id))
            .collect();
        let added = now
            .iter()
            .copied()
            .filter(|id| *id != 0 && !was.contains(id))
            .collect();
        out.push(Entry {
            label: format!("{}: skills", session.holder_label(holder)),
            before: names(removed),
            after: names(added),
            tried: Field::Skill(holder, 0).tried(),
            revert: Action::RevertSkills(holder),
            revert_tip: "Put back its skills as they were".to_owned(),
        });
    }
    out
}

pub fn show(ui: &mut Ui, session: &Session, actions: &mut Vec<Action>) {
    let entries = entries(session);
    ui.horizontal(|ui| {
        ui.label(theme::heading("Changes", 24.0));
        if !entries.is_empty() {
            widgets::badge(
                ui,
                &entries.len().to_string(),
                theme::ON_ACCENT,
                theme::CHANGED,
            );
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if widgets::button(ui, "Revert all", Kind::Quiet).clicked() {
                    actions.push(Action::RevertAll);
                }
            });
        }
    });
    ui.add(
        egui::Label::new(
            egui::RichText::new(if entries.is_empty() {
                "Nothing changed yet. What you change is listed here, and nothing is written \
                 until you write it to the slot."
            } else {
                "Not written yet."
            })
            .font(theme::body(13.0))
            .color(theme::MUTED),
        )
        .wrap(),
    );
    ui.add_space(6.0);

    let slot = browser::slot_name(session.slot(), session.slot_number());
    // The write button stays at the bottom; the list scrolls in what is left.
    ui.with_layout(Layout::bottom_up(Align::Min), |ui| {
        ui.add(
            egui::Label::new(
                egui::RichText::new(
                    "Replaces the slot, after backing it up. Close the game first.",
                )
                .font(theme::body(12.5))
                .color(theme::MUTED),
            )
            .wrap(),
        );
        ui.add_enabled_ui(!entries.is_empty(), |ui| {
            if widgets::wide_button(ui, &format!("Write to {slot}…"), Kind::Primary).clicked() {
                actions.push(Action::AskWrite);
            }
        });
        ui.add_space(6.0);
        ui.with_layout(Layout::top_down(Align::Min), |ui| {
            egui::ScrollArea::vertical()
                .id_salt("changes")
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    for entry in &entries {
                        row(ui, entry, actions);
                    }
                });
        });
    });
}

fn row(ui: &mut Ui, entry: &Entry, actions: &mut Vec<Action>) {
    Frame::none()
        .fill(theme::PANEL)
        .stroke(theme::stroke(1.0, theme::LINE))
        .rounding(Rounding::same(6.0))
        .inner_margin(Margin::symmetric(12.0, 9.0))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                let room = ui.available_width() - 40.0;
                ui.vertical(|ui| {
                    ui.set_max_width(room);
                    ui.spacing_mut().item_spacing.y = 2.0;
                    ui.horizontal_wrapped(|ui| {
                        ui.label(egui::RichText::new(&entry.label).font(theme::semibold(14.5)));
                        if !entry.tried {
                            widgets::untried(ui);
                        }
                    });
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing.x = 6.0;
                        ui.label(egui::RichText::new(&entry.before).color(theme::MUTED));
                        ui.label(egui::RichText::new("➡").color(theme::MUTED));
                        ui.label(
                            egui::RichText::new(&entry.after)
                                .font(theme::semibold(15.0))
                                .color(theme::CHANGED),
                        );
                    });
                });
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if widgets::icon_button(ui, "⟲", &entry.revert_tip).clicked() {
                        actions.push(entry.revert.clone());
                    }
                });
            });
        });
}
