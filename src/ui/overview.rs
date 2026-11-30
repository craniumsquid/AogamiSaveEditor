//! The Overview tab: Macca and Glory to change, and the Nahobino and the game's progress to
//! look at.

use super::widgets::{self, Kind};
use super::{theme, Action};
use crate::session::{self, Field, Session};
use eframe::egui::{self, Ui};

/// How far one click of a stepper's buttons moves each value.
fn step(field: Field) -> u64 {
    match field.0 {
        "macca" => 1000,
        _ => 100,
    }
}

pub fn show(ui: &mut Ui, session: &Session, actions: &mut Vec<Action>) {
    ui.label(theme::heading("Overview", 34.0));
    ui.label(
        egui::RichText::new(
            "Only values that have loaded in the game after being changed can be changed here.",
        )
        .color(theme::MUTED),
    );
    ui.add_space(10.0);

    widgets::card(ui, |ui| {
        ui.set_width(ui.available_width());
        widgets::section_title(ui, "Money");
        for field in session::fields() {
            let Some(value) = session.value(field) else {
                continue;
            };
            let original = session.original(field);
            let changed = value != original;
            let hint = format!("Up to {}", widgets::grouped(field.max()));
            widgets::row(ui, field.label(), Some(&hint), |ui| {
                if changed {
                    let tip = format!("Put back {}", widgets::grouped(original));
                    if widgets::icon_button(ui, "⟲", &tip).clicked() {
                        actions.push(Action::Revert(field));
                    }
                }
                if let Some(new) =
                    widgets::stepper(ui, value, 0..=field.max(), step(field), 110.0, changed)
                {
                    actions.push(Action::Set(field, new));
                }
                if value < field.max()
                    && widgets::small_button(ui, "Max", Kind::Quiet)
                        .on_hover_text(format!("Set to {}", widgets::grouped(field.max())))
                        .clicked()
                {
                    actions.push(Action::Set(field, field.max()));
                }
            });
        }
    });
    ui.add_space(12.0);

    let save = session.save();
    let s = session.summary();
    ui.columns(2, |cols| {
        widgets::card(&mut cols[0], |ui| {
            ui.set_width(ui.available_width());
            widgets::section_title(ui, "Nahobino");
            read_only(ui, "Name", &save.text("full_name"));
            read_only(ui, "Level", &s.level.to_string());
            read_only(
                ui,
                "HP / MP",
                &format!("{} / {}", save.int("hp_max"), save.int("mp_max")),
            );
            for (key, label) in [
                ("st", "Strength"),
                ("vi", "Vitality"),
                ("ma", "Magic"),
                ("ag", "Agility"),
                ("lu", "Luck"),
            ] {
                read_only(ui, label, &save.int(key).to_string());
            }
        });
        widgets::card(&mut cols[1], |ui| {
            ui.set_width(ui.available_width());
            widgets::section_title(ui, "Progress");
            read_only(ui, "Canon", s.canon);
            read_only(ui, "Difficulty", s.difficulty);
            read_only(ui, "Play time", &crate::time::play_time(s.play_time));
            read_only(ui, "Cycles", &save.int("cycles").to_string());
            read_only(
                ui,
                "Demon stock",
                &format!("{} / {}", s.demons, save.int("max_stock")),
            );
            read_only(ui, "Saved", &crate::time::format(s.saved)[..16]);
        });
    });
}

fn read_only(ui: &mut Ui, label: &str, value: &str) {
    ui.horizontal(|ui| {
        ui.spacing_mut().interact_size.y = 24.0;
        ui.label(egui::RichText::new(label).color(theme::MUTED));
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.label(egui::RichText::new(value).font(theme::semibold(15.0)));
        });
    });
}
