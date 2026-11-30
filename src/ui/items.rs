//! The Items tab: what is held, to look at.

use super::{theme, widgets};
use crate::session::Session;
use eframe::egui::{self, Ui};

pub fn show(ui: &mut Ui, session: &Session) {
    let held = session.save().held_items();
    ui.label(theme::heading("Items", 34.0));
    ui.label(
        egui::RichText::new(format!(
            "{} kinds held. Read only for now. Items are shown by their number in the game's \
             tables until the app reads their names from the game.",
            held.len()
        ))
        .color(theme::MUTED),
    );
    ui.add_space(10.0);
    widgets::card(ui, |ui| {
        ui.set_width(ui.available_width());
        if held.is_empty() {
            ui.label(egui::RichText::new("Nothing held yet.").color(theme::MUTED));
            return;
        }
        let columns = ((ui.available_width() / 150.0) as usize).max(1);
        egui::Grid::new("items")
            .spacing([28.0, 8.0])
            .show(ui, |ui| {
                for (i, (id, amount)) in held.iter().enumerate() {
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
