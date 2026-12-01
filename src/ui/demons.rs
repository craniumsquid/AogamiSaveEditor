//! The Demons tab: the demons in stock, and the chosen one's stats to change.

use super::overview::{labelled_row, read_only};
use super::{theme, widgets, Action};
use crate::game::Demon;
use crate::layout::demon;
use crate::session::{Field, Session};
use eframe::egui::{self, Align, Id, Layout, Rounding, Sense, Ui, Vec2};

/// Where the tab keeps which demon is chosen, by its slot in the demon table.
const CHOSEN: &str = "demon-chosen";
pub const LIST_WIDTH: f32 = 250.0;

pub fn show(ui: &mut Ui, session: &Session, actions: &mut Vec<Action>) {
    let demons = session.save().demons();
    ui.label(theme::heading("Demons", 34.0));
    ui.add(
        egui::Label::new(
            egui::RichText::new(format!(
                "{} in stock. Each stat is its natural value plus bonuses, as for \
                 the Nahobino: a change goes into the bonuses, so a stat can't go below its \
                 natural value; HP and MP keep what passive skills add on top.",
                demons.len()
            ))
            .color(theme::MUTED),
        )
        .wrap(),
    );
    ui.add_space(10.0);
    if demons.is_empty() {
        widgets::card(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(egui::RichText::new("No demons in stock.").color(theme::MUTED));
        });
        return;
    }
    let id = Id::new(CHOSEN);
    let chosen: usize = ui.data(|d| d.get_temp(id)).unwrap_or(demons[0].slot);
    let chosen = demons
        .iter()
        .find(|d| d.slot == chosen)
        .unwrap_or(&demons[0]);

    ui.horizontal_top(|ui| {
        ui.vertical(|ui| {
            ui.set_width(LIST_WIDTH);
            ui.spacing_mut().item_spacing.y = 4.0;
            for d in &demons {
                let title = session.demon_label(d.slot);
                let line = format!("Lv {} · HP {} · MP {}", d.level, d.stats[0], d.stats[1]);
                let changed = changed(session, d.slot);
                if list_row(ui, &title, &line, d.slot == chosen.slot, changed).clicked() {
                    ui.data_mut(|data| data.insert_temp(id, d.slot));
                }
            }
        });
        ui.add_space(8.0);
        ui.vertical(|ui| detail(ui, session, chosen, actions));
    });
}

/// Whether any of a demon's stats has been changed.
fn changed(session: &Session, slot: usize) -> bool {
    let stats = demon::EDITABLE_STATS
        .clone()
        .map(|stat| Field::DemonStat(slot, stat));
    let skills = (0..crate::layout::SKILL_SLOTS)
        .map(|i| Field::Skill(crate::game::SkillHolder::Demon(slot), i));
    stats.chain(skills).any(|field| {
        session
            .value(field)
            .is_some_and(|v| v != session.original(field))
    })
}

/// A demon in a list to choose from: its name, a line about it, and NEW once changed.
pub fn list_row(
    ui: &mut Ui,
    title: &str,
    line: &str,
    chosen: bool,
    changed: bool,
) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(Vec2::new(LIST_WIDTH, 52.0), Sense::click());
    if ui.is_rect_visible(rect) {
        let hot = response.hovered();
        let fill = if chosen {
            theme::BAND
        } else if hot {
            theme::WIDGET
        } else {
            theme::PANEL
        };
        let outline = if chosen {
            theme::ACCENT_LINE
        } else {
            theme::LINE
        };
        ui.painter()
            .rect(rect, Rounding::same(6.0), fill, theme::stroke(1.0, outline));
        let left = rect.left() + 14.0;
        ui.painter().text(
            egui::pos2(left, rect.top() + 17.0),
            egui::Align2::LEFT_CENTER,
            title,
            theme::semibold(16.0),
            theme::TEXT,
        );
        ui.painter().text(
            egui::pos2(left, rect.top() + 36.0),
            egui::Align2::LEFT_CENTER,
            line,
            theme::body(13.0),
            theme::MUTED,
        );
        if changed {
            ui.painter().text(
                egui::pos2(rect.right() - 12.0, rect.center().y),
                egui::Align2::RIGHT_CENTER,
                "NEW",
                theme::bold(13.0),
                theme::CHANGED,
            );
        }
    }
    response.on_hover_cursor(egui::CursorIcon::PointingHand)
}

fn detail(ui: &mut Ui, session: &Session, d: &Demon, actions: &mut Vec<Action>) {
    widgets::card(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.horizontal(|ui| {
            ui.label(theme::heading(&session.demon_label(d.slot), 26.0));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.label(
                    egui::RichText::new(format!("Lv {}", d.level))
                        .font(theme::bold(18.0))
                        .color(theme::FINE),
                );
            });
        });
        ui.add_space(4.0);
        widgets::section_title(ui, "Stats");
        for stat in demon::EDITABLE_STATS {
            let field = Field::DemonStat(d.slot, stat);
            if session.value(field).is_none() {
                continue;
            }
            // The cap is on the Max button; the panel is too narrow to repeat it.
            let hint = session.stat_hint(field);
            let name = demon::STAT_NAMES[stat];
            labelled_row(ui, session, field, name, &hint, 1, actions);
        }
        ui.add_space(8.0);
        super::skills::show(
            ui,
            session,
            crate::game::SkillHolder::Demon(d.slot),
            actions,
        );
        ui.add_space(8.0);
        compendium(ui, session, d, actions);
        ui.add_space(8.0);
        widgets::section_title(ui, "Read only");
        read_only(ui, "Experience", &widgets::grouped(d.exp));
        read_only(ui, "Number in the game's tables", &format!("#{}", d.id));
    });
}

/// Whether the demon is in the Compendium, and a way to register it if it isn't.
fn compendium(ui: &mut Ui, session: &Session, d: &Demon, actions: &mut Vec<Action>) {
    ui.horizontal(|ui| {
        widgets::section_title(ui, "Compendium");
        if !Field::Register(d.id).tried() && session.save().can_register(d.id) {
            widgets::untried(ui);
        }
    });
    if !session.save().can_register(d.id) {
        ui.label(egui::RichText::new("Registered.").color(theme::MUTED));
        return;
    }
    let registering = session.registering(d.id);
    ui.horizontal(|ui| {
        let (text, color) = match registering {
            true => (
                "Registered when you write to the slot, as it is now.",
                theme::CHANGED,
            ),
            false => ("Not registered.", theme::MUTED),
        };
        ui.label(egui::RichText::new(text).color(color));
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            let (label, kind) = match registering {
                true => ("Don't register", widgets::Kind::Quiet),
                false => ("Register in the Compendium", widgets::Kind::Secondary),
            };
            if widgets::small_button(ui, label, kind).clicked() {
                actions.push(Action::Register(d.slot, d.id, !registering));
            }
        });
    });
}
