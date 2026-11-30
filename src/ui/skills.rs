//! A holder's skill slots, by name, with a way to change, take away or add each: for the
//! Nahobino and for each demon.

use super::widgets::{self, Kind};
use super::{theme, Action};
use crate::game::SkillHolder;
use crate::session::{skill_parts, Field, Session};
use eframe::egui::{self, Align, Layout, Ui};

pub fn show(ui: &mut Ui, session: &Session, holder: SkillHolder, actions: &mut Vec<Action>) {
    let slots = session.skills(holder);
    let was: Vec<u32> = (0..slots.len())
        .map(|i| skill_parts(session.original(Field::Skill(holder, i))).1)
        .collect();
    let can_choose = session.game().is_some();
    ui.horizontal(|ui| {
        widgets::section_title(ui, "Skills");
        if !Field::Skill(holder, 0).tried() {
            widgets::untried(ui);
        }
    });
    ui.spacing_mut().interact_size.y = 26.0;
    for (i, &(_, id)) in slots.iter().enumerate().filter(|(_, s)| s.1 != 0) {
        ui.horizontal(|ui| {
            ui.label(
                egui::RichText::new((i + 1).to_string())
                    .font(theme::bold(13.0))
                    .color(theme::MUTED),
            );
            // A skill the slot didn't have is new: marked as changed.
            let color = if was.contains(&id) {
                theme::TEXT
            } else {
                theme::CHANGED
            };
            ui.label(
                egui::RichText::new(session.skill_label(id))
                    .font(theme::medium(15.0))
                    .color(color),
            )
            .on_hover_text(format!("Skill #{id}"));
            if can_choose {
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if widgets::icon_button(ui, "✖", "Take this skill away").clicked() {
                        actions.push(Action::RemoveSkill(holder, i));
                    }
                    if widgets::small_button(ui, "Change…", Kind::Quiet).clicked() {
                        actions.push(Action::AskSkill(holder, Some(i)));
                    }
                });
            }
        });
    }
    let empty = slots.iter().filter(|s| s.1 == 0).count();
    ui.horizontal(|ui| {
        ui.label(
            egui::RichText::new(match empty {
                0 => "All 8 slots are full.".to_owned(),
                1 => "1 empty slot.".to_owned(),
                n => format!("{n} empty slots."),
            })
            .color(theme::MUTED),
        );
        if can_choose
            && empty > 0
            && widgets::small_button(ui, "Add a skill…", Kind::Secondary).clicked()
        {
            actions.push(Action::AskSkill(holder, None));
        }
    });
    if !can_choose {
        ui.label(
            egui::RichText::new("Changing skills needs the game's files, for their names.")
                .font(theme::body(13.0))
                .color(theme::MUTED),
        );
    }
}
