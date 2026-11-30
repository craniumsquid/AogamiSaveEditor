//! The Demons tab: the demon table, to look at.

use super::{theme, widgets};
use crate::session::Session;
use eframe::egui::{self, Ui};

pub fn show(ui: &mut Ui, session: &Session) {
    let demons = session.save().demons();
    let stock = session.save().int("max_stock");
    ui.label(theme::heading("Demons", 34.0));
    ui.label(
        egui::RichText::new(format!(
            "{} of {stock} in stock. Read only for now.",
            demons.len()
        ))
        .color(theme::MUTED),
    );
    ui.add_space(10.0);
    widgets::card(ui, |ui| {
        ui.set_width(ui.available_width());
        egui::Grid::new("demons")
            .num_columns(10)
            .spacing([22.0, 10.0])
            .striped(true)
            .show(ui, |ui| {
                for head in [
                    "Demon", "Lv", "HP", "MP", "St", "Vi", "Ma", "Ag", "Lu", "Skills",
                ] {
                    ui.label(
                        egui::RichText::new(head.to_uppercase())
                            .font(theme::bold(12.5))
                            .color(theme::ACCENT),
                    );
                }
                ui.end_row();
                for d in &demons {
                    let name = session
                        .demon_name(d.id)
                        .map_or_else(|| format!("#{}", d.id), str::to_owned);
                    ui.label(egui::RichText::new(name).font(theme::semibold(15.0)))
                        .on_hover_text(format!("Demon #{}", d.id));
                    ui.label(egui::RichText::new(d.level.to_string()).color(theme::FINE));
                    for stat in d.stats {
                        ui.label(stat.to_string());
                    }
                    ui.label(egui::RichText::new(d.skills.len().to_string()).color(theme::MUTED));
                    ui.end_row();
                }
            });
    });
}
