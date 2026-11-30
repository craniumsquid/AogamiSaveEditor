//! The Backups tab: every copy of this slot the app has kept, newest first, each with a way
//! to put it back. A write replaces the slot, so this is its undo.

use super::widgets::{self, Kind};
use super::{browser, theme, Action};
use crate::game::GameSave;
use crate::session::Session;
use crate::slots::Summary;
use eframe::egui::{self, Align, Layout, Ui};
use std::path::Path;

pub fn show(
    ui: &mut Ui,
    session: &Session,
    backups_dir: &Path,
    now: i64,
    actions: &mut Vec<Action>,
) {
    let slot = browser::slot_name(session.slot(), session.slot_number());
    let folder = crate::write::backup_folder(session.slot(), backups_dir);
    ui.horizontal(|ui| {
        ui.label(theme::heading("Backups", 34.0));
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if folder.is_dir() && widgets::button(ui, "Show folder", Kind::Quiet).clicked() {
                actions.push(Action::Reveal(folder.clone()));
            }
        });
    });
    ui.add(
        egui::Label::new(
            egui::RichText::new(format!(
                "Each time {slot} is written or restored, what it held is kept here first. They \
                 are kept in {}, outside the game's folder, and never deleted by the app.",
                folder.display()
            ))
            .color(theme::MUTED),
        )
        .wrap(),
    );
    ui.add_space(10.0);
    let backups = session.backups(backups_dir);
    widgets::card(ui, |ui| {
        ui.set_width(ui.available_width());
        if backups.is_empty() {
            ui.label(egui::RichText::new(format!("No backups of {slot} yet.")).color(theme::MUTED));
            return;
        }
        for (i, backup) in backups.iter().enumerate() {
            if i > 0 {
                ui.separator();
            }
            let when = std::fs::metadata(backup)
                .and_then(|m| m.modified())
                .ok()
                .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                .map(|d| browser::ago(now, d.as_secs() as i64))
                .unwrap_or_default();
            let summary = std::fs::read(backup)
                .ok()
                .and_then(|b| GameSave::from_file_bytes(&b).ok())
                .and_then(|s| Summary::of(&s).ok());
            let hint = match &summary {
                Some(s) => format!(
                    "{} · Lv {} · {} · {} Macca",
                    s.name,
                    s.level,
                    crate::time::play_time(s.play_time),
                    widgets::grouped(s.macca)
                ),
                None => "Can't be read".to_owned(),
            };
            let label = format!("Backed up {when}");
            widgets::row(ui, &label, Some(&hint), |ui| {
                ui.add_enabled_ui(summary.is_some(), |ui| {
                    if widgets::button(ui, "Restore…", Kind::Secondary).clicked() {
                        actions.push(Action::AskRestore(backup.clone()));
                    }
                });
            });
        }
    });
}
