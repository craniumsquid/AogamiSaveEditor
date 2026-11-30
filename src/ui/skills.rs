//! A list of the eight skill slots, by name: for the Nahobino and for each demon.

use super::{theme, widgets};
use crate::layout::SKILL_SLOTS;
use crate::session::Session;
use eframe::egui::{self, Ui};

pub fn show(ui: &mut Ui, session: &Session, skills: [u32; SKILL_SLOTS]) {
    widgets::section_title(ui, "Skills");
    ui.spacing_mut().interact_size.y = 22.0;
    let columns = if ui.available_width() > 400.0 { 2 } else { 1 };
    egui::Grid::new(ui.next_auto_id())
        .num_columns(columns * 2)
        .spacing([14.0, 6.0])
        .min_col_width(0.0)
        .show(ui, |ui| {
            for (i, &id) in skills.iter().enumerate() {
                ui.label(
                    egui::RichText::new((i + 1).to_string())
                        .font(theme::bold(13.0))
                        .color(theme::MUTED),
                );
                if id == 0 {
                    ui.label(egui::RichText::new("—").color(theme::MUTED));
                } else {
                    ui.label(
                        egui::RichText::new(session.skill_label(id)).font(theme::medium(15.0)),
                    )
                    .on_hover_text(format!("Skill #{id}"));
                }
                if (i + 1) % columns == 0 {
                    ui.end_row();
                }
            }
        });
}
