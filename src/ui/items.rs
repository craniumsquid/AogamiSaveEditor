//! The Items tab: how many of each item is held. Consumables and relics can be changed;
//! essences and key items are shown only.

use super::overview::field_row;
use super::{theme, widgets, Action};
use crate::layout::items::{self, Kind};
use crate::session::{Field, Session};
use eframe::egui::{self, Ui};

pub fn show(ui: &mut Ui, session: &Session, actions: &mut Vec<Action>) {
    let held = session.save().held_items();
    ui.label(theme::heading("Items", 34.0));
    ui.add(
        egui::Label::new(
            egui::RichText::new(format!(
                "{} kinds held. Items are shown by their number in the game's tables until the \
                 app reads their names from the game, so only what is held is listed. The game \
                 has its own limit for each item, which the app doesn't know yet.",
                held.len()
            ))
            .color(theme::MUTED),
        )
        .wrap(),
    );
    ui.add_space(10.0);
    for kind in [Kind::Consumable, Kind::Relic] {
        // What is held now, and what was held when the slot was opened, so that an item set
        // to none stays listed.
        let ids: Vec<usize> = (0..items::COUNT)
            .filter(|&id| items::kind(id) == kind)
            .filter(|&id| {
                let field = Field::Item(id);
                session.value(field).unwrap_or(0) > 0 || session.original(field) > 0
            })
            .collect();
        widgets::card(ui, |ui| {
            ui.set_width(ui.available_width());
            widgets::section_title(ui, &format!("{}s ({})", kind.label(), ids.len()));
            if ids.is_empty() {
                ui.label(egui::RichText::new("None held.").color(theme::MUTED));
            }
            for id in ids {
                let hint = format!("Up to {}", items::MAX);
                field_row(ui, session, Field::Item(id), &hint, 1, actions);
            }
        });
        ui.add_space(12.0);
    }
    widgets::card(ui, |ui| {
        ui.set_width(ui.available_width());
        widgets::section_title(ui, "Essences and key items (read only)");
        let shown: Vec<_> = held
            .iter()
            .filter(|(id, _)| !items::kind(*id).editable())
            .collect();
        if shown.is_empty() {
            ui.label(egui::RichText::new("None held.").color(theme::MUTED));
            return;
        }
        let columns = ((ui.available_width() / 150.0) as usize).max(1);
        egui::Grid::new("read-only-items")
            .spacing([28.0, 8.0])
            .show(ui, |ui| {
                for (i, (id, amount)) in shown.iter().enumerate() {
                    ui.horizontal(|ui| {
                        ui.set_min_width(110.0);
                        ui.label(egui::RichText::new(format!("#{id}")).color(theme::TEXT_SOFT));
                        ui.label(
                            egui::RichText::new(format!("× {amount}")).font(theme::semibold(15.0)),
                        );
                    });
                    if (i + 1) % columns == 0 {
                        ui.end_row();
                    }
                }
            });
    });
}
