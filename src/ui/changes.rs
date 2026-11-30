//! The Changes panel: every difference from the slot as opened, each with its own way back,
//! and the way out.

use super::widgets::{self, Kind};
use super::{browser, theme, Action};
use crate::session::Session;
use eframe::egui::{self, Align, Frame, Layout, Margin, Rounding, Ui};

pub fn show(ui: &mut Ui, session: &Session, actions: &mut Vec<Action>) {
    let changes = session.changes();
    ui.horizontal(|ui| {
        ui.label(theme::heading("Changes", 24.0));
        if !changes.is_empty() {
            widgets::badge(
                ui,
                &changes.len().to_string(),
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
            egui::RichText::new(if changes.is_empty() {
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
        ui.add_enabled_ui(!changes.is_empty(), |ui| {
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
                    for change in &changes {
                        Frame::none()
                            .fill(theme::PANEL)
                            .stroke(theme::stroke(1.0, theme::LINE))
                            .rounding(Rounding::same(6.0))
                            .inner_margin(Margin::symmetric(12.0, 9.0))
                            .show(ui, |ui| {
                                ui.set_width(ui.available_width());
                                ui.horizontal(|ui| {
                                    ui.vertical(|ui| {
                                        ui.spacing_mut().item_spacing.y = 2.0;
                                        ui.horizontal(|ui| {
                                            ui.label(
                                                egui::RichText::new(session.label(change.field))
                                                    .font(theme::semibold(14.5)),
                                            );
                                            if !change.field.tried() {
                                                widgets::untried(ui);
                                            }
                                        });
                                        ui.horizontal(|ui| {
                                            ui.spacing_mut().item_spacing.x = 6.0;
                                            ui.label(
                                                egui::RichText::new(widgets::grouped(
                                                    change.before,
                                                ))
                                                .color(theme::MUTED),
                                            );
                                            ui.label(egui::RichText::new("➡").color(theme::MUTED));
                                            ui.label(
                                                egui::RichText::new(widgets::grouped(change.after))
                                                    .font(theme::semibold(15.0))
                                                    .color(theme::CHANGED),
                                            );
                                        });
                                    });
                                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                        let tip =
                                            format!("Put back {}", widgets::grouped(change.before));
                                        if widgets::icon_button(ui, "⟲", &tip).clicked() {
                                            actions.push(Action::Revert(change.field));
                                        }
                                    });
                                });
                            });
                    }
                });
        });
    });
}
