//! The Nahobino tab: the stats to change, and the rest to look at.

use super::overview::{field_row, read_only};
use super::widgets;
use super::{theme, Action};
use crate::layout::stats;
use crate::session::{Field, Session};
use eframe::egui::{self, Ui};

pub fn show(ui: &mut Ui, session: &Session, actions: &mut Vec<Action>) {
    let save = session.save();
    ui.label(theme::heading("Nahobino", 34.0));
    ui.add(
        egui::Label::new(
            egui::RichText::new(
                "Each stat is its natural value, from the level and the points you assigned, \
                 plus bonuses from Balms; Max HP and MP also have what skills add, such as \
                 Rooted Soul's 30. A change here changes the bonuses, as a Balm does, so a stat \
                 can't go below its natural value and what skills add.",
            )
            .color(theme::MUTED),
        )
        .wrap(),
    );
    ui.add_space(10.0);
    widgets::card(ui, |ui| {
        ui.set_width(ui.available_width());
        widgets::section_title(ui, "Stats");
        for key in stats::TOTALS {
            let field = Field::Value(key);
            let hint = format!("{} · up to {}", session.stat_hint(field), stats::MAX);
            field_row(ui, session, field, &hint, 1, actions);
        }
    });
    ui.add_space(12.0);
    widgets::card(ui, |ui| {
        ui.set_width(ui.available_width());
        super::skills::show(ui, session, crate::game::SkillHolder::Nahobino, actions);
    });
    ui.add_space(12.0);
    widgets::card(ui, |ui| {
        ui.set_width(ui.available_width());
        widgets::section_title(ui, "Read only");
        read_only(ui, "Name", &save.text("full_name"));
        read_only(ui, "Level", &save.int("level").to_string());
        read_only(
            ui,
            "HP",
            &format!("{} / {}", save.int("hp"), save.int("hp_max")),
        );
        read_only(
            ui,
            "MP",
            &format!("{} / {}", save.int("mp"), save.int("mp_max")),
        );
        ui.add(
            egui::Label::new(
                egui::RichText::new(
                    "Level and experience are best raised with the game's own Gospels and \
                     Grimoires.",
                )
                .font(theme::body(13.0))
                .color(theme::MUTED),
            )
            .wrap(),
        );
    });
}
