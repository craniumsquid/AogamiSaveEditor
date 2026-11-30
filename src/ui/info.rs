//! The Save info tab: the file itself, for anyone curious or reporting a problem.

use super::{theme, widgets};
use crate::container;
use crate::layout;
use crate::session::Session;
use eframe::egui::{self, Ui};

pub fn show(ui: &mut Ui, session: &Session) {
    let save = session.save();
    let header = &save.header;
    ui.label(theme::heading("Save info", 34.0));
    ui.add_space(10.0);
    widgets::card(ui, |ui| {
        ui.set_width(ui.available_width());
        widgets::section_title(ui, "File");
        line(ui, "Path", &session.slot().display().to_string());
        line(
            ui,
            "Size",
            &format!("{} bytes", widgets::grouped(save.plain.len() as u64)),
        );
        line(
            ui,
            "Hash",
            if container::hash_ok(&save.plain) {
                "Matches its contents"
            } else {
                "Does not match"
            },
        );
        line(
            ui,
            "Layout",
            if save.check_layout().is_ok() {
                "The known one"
            } else {
                "Not the known one"
            },
        );
    });
    ui.add_space(12.0);
    widgets::card(ui, |ui| {
        ui.set_width(ui.available_width());
        widgets::section_title(ui, "Unreal Engine header");
        line(ui, "Save class", &header.class.text);
        line(ui, "Engine", &header.engine());
        line(
            ui,
            "Save game version",
            &header.save_game_version.to_string(),
        );
        line(ui, "Package version", &header.ue4_version.to_string());
        line(
            ui,
            "Custom versions",
            &header.custom_versions.len().to_string(),
        );
        line(
            ui,
            "Game data starts at",
            &format!("{:#x}", save.payload_at),
        );
        line(
            ui,
            "Known layout expects",
            &format!("{:#x}", layout::PAYLOAD_AT),
        );
    });
}

fn line(ui: &mut Ui, label: &str, value: &str) {
    ui.horizontal(|ui| {
        ui.add_sized(
            [180.0, 20.0],
            egui::Label::new(egui::RichText::new(label).color(theme::MUTED)),
        );
        ui.add(egui::Label::new(egui::RichText::new(value).font(theme::medium(15.0))).wrap());
    });
}
