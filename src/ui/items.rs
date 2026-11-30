//! The Items tab: how many of each item is held, by name once the game's files are read,
//! and adding items not held. Consumables and relics can be changed; essences and key items
//! are shown only.

use super::overview::field_row;
use super::widgets::{self, Kind};
use super::{theme, Action};
use crate::layout::items::{self, Kind as ItemKind};
use crate::session::{Field, Session};
use eframe::egui::{self, Id, Ui};

/// Where the search box keeps what was typed.
const SEARCH: &str = "item-search";
/// How many matches are shown at once.
const SHOWN: usize = 12;

pub fn show(ui: &mut Ui, session: &Session, actions: &mut Vec<Action>) {
    // Essences have a tab of their own.
    let held: Vec<(usize, u8)> = session
        .save()
        .held_items()
        .into_iter()
        .filter(|(id, _)| items::kind(*id) != ItemKind::Essence)
        .collect();
    ui.label(theme::heading("Items", 34.0));
    ui.add(
        egui::Label::new(
            egui::RichText::new(format!(
                "{} kinds held. Consumables and relics can be changed, each up to the most the \
                 game lets you carry.",
                held.len()
            ))
            .color(theme::MUTED),
        )
        .wrap(),
    );
    ui.add_space(10.0);
    if session.game().is_some() {
        add_items(ui, session, actions);
        ui.add_space(12.0);
    }
    for kind in [ItemKind::Consumable, ItemKind::Relic] {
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
                let hint = format!("#{id} · up to {}", session.item_limit(id));
                field_row(ui, session, Field::Item(id), &hint, 1, actions);
            }
        });
        ui.add_space(12.0);
    }
    widgets::card(ui, |ui| {
        ui.set_width(ui.available_width());
        widgets::section_title(ui, "Key items (read only)");
        let shown: Vec<_> = held
            .iter()
            .filter(|(id, _)| items::kind(*id) == ItemKind::KeyItem)
            .collect();
        if shown.is_empty() {
            ui.label(egui::RichText::new("None held.").color(theme::MUTED));
            return;
        }
        let columns = ((ui.available_width() / 300.0) as usize).max(1);
        egui::Grid::new("read-only-items")
            .spacing([28.0, 8.0])
            .show(ui, |ui| {
                for (i, (id, amount)) in shown.iter().enumerate() {
                    ui.horizontal(|ui| {
                        ui.set_min_width(260.0);
                        ui.label(
                            egui::RichText::new(session.label(Field::Item(*id)))
                                .color(theme::TEXT_SOFT),
                        );
                        if *amount > 1 {
                            ui.label(
                                egui::RichText::new(format!("× {amount}"))
                                    .font(theme::semibold(15.0)),
                            );
                        }
                    });
                    if (i + 1) % columns == 0 {
                        ui.end_row();
                    }
                }
            });
    });
}

/// A search over the consumables and relics not held, each with a button to add one.
fn add_items(ui: &mut Ui, session: &Session, actions: &mut Vec<Action>) {
    let Some(game) = session.game() else {
        return;
    };
    widgets::card(ui, |ui| {
        ui.set_width(ui.available_width());
        widgets::section_title(ui, "Add items");
        let id = Id::new(SEARCH);
        let mut query: String = ui.data(|d| d.get_temp(id).unwrap_or_default());
        let response = ui.add(
            egui::TextEdit::singleline(&mut query)
                .desired_width(f32::INFINITY)
                .hint_text("Search for an item to add, such as Life Stone")
                .font(theme::body(15.0)),
        );
        if response.changed() {
            ui.data_mut(|d| d.insert_temp(id, query.clone()));
        }
        let words: Vec<String> = query.split_whitespace().map(str::to_lowercase).collect();
        if words.is_empty() {
            return;
        }
        let matches: Vec<(usize, &str)> = (0..items::COUNT)
            .filter(|&i| items::kind(i).editable())
            .filter(|&i| session.value(Field::Item(i)) == Some(0))
            .filter_map(|i| Some((i, game.item_name(i)?)))
            .filter(|(_, name)| {
                let name = name.to_lowercase();
                words.iter().all(|w| name.contains(w.as_str()))
            })
            .collect();
        if matches.is_empty() {
            ui.label(
                egui::RichText::new("No item you don't hold matches that.").color(theme::MUTED),
            );
        }
        for &(i, name) in matches.iter().take(SHOWN) {
            let hint = format!(
                "{} · up to {}",
                items::kind(i).label(),
                session.item_limit(i)
            );
            widgets::row(ui, name, Some(&hint), |ui| {
                if widgets::button(ui, "Add", Kind::Secondary).clicked() {
                    actions.push(Action::Set(Field::Item(i), 1));
                }
            });
        }
        if matches.len() > SHOWN {
            ui.label(
                egui::RichText::new(format!(
                    "{} more; type more of the name to narrow it down.",
                    matches.len() - SHOWN
                ))
                .color(theme::MUTED),
            );
        }
    });
}
