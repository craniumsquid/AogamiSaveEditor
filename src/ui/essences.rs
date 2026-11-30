//! The Essences tab: every essence, whether it has been found, and whether it is held, with
//! a way to add one never found, take one out, or put a used one back.

use super::widgets::{self, Kind};
use super::{theme, Action};
use crate::layout::items::{self, Kind as ItemKind};
use crate::session::{essence_parts, essence_state, Field, Session};
use eframe::egui::{self, Id, Ui};

const SEARCH: &str = "essence-search";
const FILTER: &str = "essence-filter";

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Filter {
    #[default]
    All,
    Held,
    Used,
    NotFound,
}

impl Filter {
    const ALL: [Filter; 4] = [Filter::All, Filter::Held, Filter::Used, Filter::NotFound];

    fn label(self) -> &'static str {
        match self {
            Filter::All => "All",
            Filter::Held => "Held",
            Filter::Used => "Used",
            Filter::NotFound => "Not found",
        }
    }

    fn keeps(self, amount: u8, status: u8) -> bool {
        match self {
            Filter::All => true,
            Filter::Held => amount > 0,
            Filter::Used => amount == 0 && status != 0,
            Filter::NotFound => amount == 0 && status == 0,
        }
    }
}

pub fn show(ui: &mut Ui, session: &Session, actions: &mut Vec<Action>) {
    let game = session.game();
    // With the game's files, every essence it names; without, only those the save has met,
    // since an unused ID and one never found look the same.
    let ids: Vec<usize> = (0..items::COUNT)
        .filter(|&id| items::kind(id) == ItemKind::Essence)
        .filter(|&id| match game {
            Some(game) => game.item_name(id).is_some(),
            None => session.original(Field::Essence(id)) != 0,
        })
        .collect();
    let held = ids.iter().filter(|&&id| session.essence(id).0 > 0).count();
    let found = ids
        .iter()
        .filter(|&&id| session.essence(id) != (0, 0))
        .count();

    ui.horizontal(|ui| {
        ui.label(theme::heading("Essences", 34.0));
        if !Field::Essence(0).tried() {
            widgets::untried(ui);
        }
    });
    ui.add(
        egui::Label::new(
            egui::RichText::new(format!(
                "{held} held, {found} found of {}. An essence is held once at most. One never \
                 found arrives new, as from a box; one taken out is marked used, as fusing \
                 with it does; a used one can be put back.",
                ids.len()
            ))
            .color(theme::MUTED),
        )
        .wrap(),
    );
    ui.add_space(10.0);

    let filter_id = Id::new(FILTER);
    let filter: Filter = ui.data(|d| d.get_temp(filter_id)).unwrap_or_default();
    let search_id = Id::new(SEARCH);
    let mut query: String = ui.data(|d| d.get_temp(search_id).unwrap_or_default());
    ui.horizontal(|ui| {
        for f in Filter::ALL {
            let kind = if f == filter {
                Kind::Secondary
            } else {
                Kind::Quiet
            };
            if widgets::button(ui, f.label(), kind).clicked() {
                ui.data_mut(|d| d.insert_temp(filter_id, f));
            }
        }
        ui.add_space(12.0);
        if ui
            .add(
                egui::TextEdit::singleline(&mut query)
                    .desired_width(ui.available_width())
                    .hint_text("Find an essence"),
            )
            .changed()
        {
            ui.data_mut(|d| d.insert_temp(search_id, query.clone()));
        }
    });
    ui.add_space(8.0);
    let words: Vec<String> = query.split_whitespace().map(str::to_lowercase).collect();

    widgets::card(ui, |ui| {
        ui.set_width(ui.available_width());
        let mut shown = 0;
        for &id in &ids {
            let field = Field::Essence(id);
            let (amount, status) = session.essence(id);
            let name = session.label(field);
            let lower = name.to_lowercase();
            if !filter.keeps(amount, status) || !words.iter().all(|w| lower.contains(w.as_str())) {
                continue;
            }
            shown += 1;
            let original = session.original(field);
            let changed = session.value(field) != Some(original);
            let (was_amount, was_status) = essence_parts(original);
            let hint = match changed {
                true => format!(
                    "{} · was {}",
                    essence_state(amount, status),
                    essence_state(was_amount, was_status).to_lowercase()
                ),
                false => essence_state(amount, status).to_owned(),
            };
            widgets::row(ui, &name, Some(&hint), |ui| {
                if changed {
                    if widgets::icon_button(ui, "⟲", "Put back as it was").clicked() {
                        actions.push(Action::Revert(field));
                    }
                } else {
                    ui.add_space(30.0 + ui.spacing().item_spacing.x);
                }
                let (label, hold) = match (amount, status) {
                    (0, 0) => ("Add", true),
                    (0, _) => ("Put back", true),
                    _ => ("Take out", false),
                };
                // Without the game's names, essences never found can't be told from unused IDs.
                let allowed = game.is_some() || (amount, status) != (0, 0);
                ui.add_enabled_ui(allowed, |ui| {
                    let kind = if hold { Kind::Secondary } else { Kind::Quiet };
                    if widgets::small_button(ui, label, kind).clicked() {
                        actions.push(Action::HoldEssence(id, hold));
                    }
                });
                if changed {
                    ui.label(
                        egui::RichText::new("NEW")
                            .font(theme::bold(13.0))
                            .color(theme::CHANGED),
                    );
                }
            });
        }
        if shown == 0 {
            ui.label(egui::RichText::new("No essence matches that.").color(theme::MUTED));
        }
    });
}
