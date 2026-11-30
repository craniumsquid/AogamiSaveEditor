//! The Miracles tab: each miracle, in the game's order, and whether it is not available,
//! available to buy, or learned.

use super::widgets::{self, Kind};
use super::{theme, Action};
use crate::layout::miracles::{BOUGHT, LEARNED, SEEN};
use crate::session::{miracle_state, Field, Session};
use eframe::egui::{self, Id, Ui};

const SEARCH: &str = "miracle-search";
const FILTER: &str = "miracle-filter";

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Filter {
    #[default]
    All,
    Learned,
    Available,
    NotAvailable,
}

impl Filter {
    const ALL: [Filter; 4] = [
        Filter::All,
        Filter::Learned,
        Filter::Available,
        Filter::NotAvailable,
    ];

    fn label(self) -> &'static str {
        match self {
            Filter::All => "All",
            Filter::Learned => "Learned",
            Filter::Available => "Available",
            Filter::NotAvailable => "Not available",
        }
    }

    fn keeps(self, state: u8) -> bool {
        match self {
            Filter::All => true,
            Filter::Learned => state & BOUGHT != 0,
            Filter::Available => state & BOUGHT == 0 && state & SEEN != 0,
            Filter::NotAvailable => state == 0,
        }
    }
}

pub fn show(ui: &mut Ui, session: &Session, actions: &mut Vec<Action>) {
    ui.horizontal(|ui| {
        ui.label(theme::heading("Miracles", 34.0));
        if !Field::Miracle(0).tried() {
            widgets::untried(ui);
        }
    });
    let Some(game) = session.game() else {
        ui.label(
            egui::RichText::new("Miracles are named from the game's own files.")
                .color(theme::MUTED),
        );
        return;
    };
    let miracles = game.miracles();
    let learned = miracles
        .iter()
        .filter(|m| session.miracle(m.id) & BOUGHT != 0)
        .count();
    ui.add(
        egui::Label::new(
            egui::RichText::new(format!(
                "{learned} of {} learned. Learning a miracle learns the ones it needs first, and \
                 unlearning one makes the ones that need it available again. Glory isn't spent \
                 or given back. A miracle that adds demon stock, such as Divine Garrison, may \
                 not add it when learned here.",
                miracles.len()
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
                    .hint_text("Find a miracle"),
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
        for m in miracles {
            let state = session.miracle(m.id);
            let lower = m.name.to_lowercase();
            if !filter.keeps(state) || !words.iter().all(|w| lower.contains(w.as_str())) {
                continue;
            }
            shown += 1;
            let field = Field::Miracle(m.id);
            let original = session.original(field) as u8;
            let changed = state != original;
            let mut hint = format!("{} Glory", widgets::grouped(m.cost as u64));
            if let Some(pre) = m.prerequisite.and_then(|p| game.miracle(p)) {
                hint += &format!(" · after {}", pre.name);
            }
            if changed {
                hint += &format!(" · was {}", miracle_state(original).to_lowercase());
            }
            let label = match changed {
                true => format!("{} · {}", m.name, miracle_state(state)),
                false => m.name.clone(),
            };
            widgets::row(ui, &label, Some(&hint), |ui| {
                // The row lays out right to left, so these are added last first, and stay
                // lined up at the right edge from row to row.
                ui.spacing_mut().item_spacing.x = 4.0;
                let choices = [
                    (LEARNED, "Learned"),
                    (SEEN, "Available"),
                    (0, "Not available"),
                ];
                for (target, name) in choices {
                    let current = match target {
                        0 => state == 0,
                        SEEN => state & BOUGHT == 0 && state & SEEN != 0,
                        _ => state & BOUGHT != 0,
                    };
                    let kind = if current {
                        Kind::Secondary
                    } else {
                        Kind::Quiet
                    };
                    if widgets::small_button(ui, name, kind).clicked() && !current {
                        actions.push(Action::SetMiracle(m.id, target));
                    }
                }
            });
            if !m.description.is_empty() {
                ui.label(
                    egui::RichText::new(&m.description)
                        .font(theme::body(12.5))
                        .color(theme::TEXT_SOFT),
                );
            }
            ui.separator();
        }
        if shown == 0 {
            ui.label(egui::RichText::new("No miracle matches that.").color(theme::MUTED));
        }
    });
}
