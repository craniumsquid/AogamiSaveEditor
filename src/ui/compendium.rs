//! The Compendium tab: the demons registered, and the chosen one's entry to change. A
//! demon summoned from the Compendium has what its entry has.

use super::demons::{list_row, LIST_WIDTH};
use super::overview::{labelled_row, read_only};
use super::{theme, widgets, Action};
use crate::game::SkillHolder;
use crate::layout::{demon, SKILL_SLOTS};
use crate::session::{Field, Session};
use eframe::egui::{self, Align, Id, Layout, Ui};

/// Where the tab keeps which entry is chosen, by demon ID, and what is typed to find one.
pub const CHOSEN: &str = "compendium-chosen";
const SEARCH: &str = "compendium-search";

fn changed(session: &Session, id: u16) -> bool {
    let stats = demon::EDITABLE_STATS
        .clone()
        .map(|stat| Field::CompendiumStat(id, stat));
    let skills = (0..SKILL_SLOTS).map(|i| Field::Skill(SkillHolder::Compendium(id), i));
    stats
        .chain(skills)
        .any(|field| session.value(field) != Some(session.original(field)))
}

pub fn show(ui: &mut Ui, session: &Session, actions: &mut Vec<Action>) {
    let save = session.save();
    let registered = save.compendium();
    let adding = session.being_added();
    ui.horizontal(|ui| {
        ui.label(theme::heading("Compendium", 34.0));
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            let can = session
                .game()
                .is_some_and(|g| !g.compendium_demons().is_empty());
            let button = ui.add_enabled_ui(can, |ui| {
                widgets::button(ui, "Register a demon…", widgets::Kind::Secondary)
            });
            if button.inner.clicked() {
                actions.push(Action::AskNewDemon);
            }
            if !Field::NewEntry(0).tried() {
                widgets::untried(ui);
            }
        });
    });
    ui.add(
        egui::Label::new(
            egui::RichText::new(format!(
                "{} demons registered. A demon summoned from the Compendium has what its entry \
                 has: its stats, as natural values plus bonuses, and its skills. Changes go into \
                 the bonuses, as for demons in stock.",
                registered.len()
            ))
            .color(theme::MUTED),
        )
        .wrap(),
    );
    ui.add_space(10.0);
    if registered.is_empty() && adding.is_empty() {
        widgets::card(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(egui::RichText::new("No demons registered yet.").color(theme::MUTED));
        });
        return;
    }
    let chosen_id = Id::new(CHOSEN);
    let first = adding
        .first()
        .copied()
        .or(registered.first().map(|r| r.id))
        .unwrap_or_default();
    let mut chosen: u16 = ui.data(|d| d.get_temp(chosen_id)).unwrap_or(first);
    if !adding.contains(&chosen) && !registered.iter().any(|r| r.id == chosen) {
        chosen = first;
    }
    let name = |id: u16| {
        session
            .demon_name(id)
            .map_or_else(|| format!("Demon #{id}"), str::to_owned)
    };

    ui.horizontal_top(|ui| {
        ui.vertical(|ui| {
            ui.set_width(LIST_WIDTH);
            let search_id = Id::new(SEARCH);
            let mut query: String = ui.data(|d| d.get_temp(search_id).unwrap_or_default());
            if ui
                .add(
                    egui::TextEdit::singleline(&mut query)
                        .desired_width(LIST_WIDTH)
                        .hint_text("Find a demon"),
                )
                .changed()
            {
                ui.data_mut(|d| d.insert_temp(search_id, query.clone()));
            }
            let query = query.to_lowercase();
            egui::ScrollArea::vertical()
                .id_salt("compendium-list")
                .max_height(560.0)
                .show(ui, |ui| {
                    ui.spacing_mut().item_spacing.y = 4.0;
                    for &id in adding
                        .iter()
                        .filter(|&&id| name(id).to_lowercase().contains(&query))
                    {
                        let level = session
                            .game()
                            .and_then(|g| g.demon_base(id))
                            .map_or(0, |b| b.level);
                        let line = format!("Lv {level} · when written");
                        if list_row(ui, &name(id), &line, None, id == chosen, true).clicked() {
                            ui.data_mut(|d| d.insert_temp(chosen_id, id));
                        }
                    }
                    for r in registered
                        .iter()
                        .filter(|r| name(r.id).to_lowercase().contains(&query))
                    {
                        let line = format!("Lv {}", r.level);
                        if list_row(
                            ui,
                            &name(r.id),
                            &line,
                            None,
                            r.id == chosen,
                            changed(session, r.id),
                        )
                        .clicked()
                        {
                            ui.data_mut(|d| d.insert_temp(chosen_id, r.id));
                        }
                    }
                });
        });
        ui.add_space(8.0);
        if adding.contains(&chosen) {
            ui.vertical(|ui| new_entry(ui, session, chosen, &name(chosen), actions));
            return;
        }
        let Some(chosen) = registered.iter().find(|r| r.id == chosen) else {
            return;
        };
        ui.vertical(|ui| {
            widgets::card(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    ui.label(theme::heading(&name(chosen.id), 26.0));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.label(
                            egui::RichText::new(format!("Lv {}", chosen.level))
                                .font(theme::bold(18.0))
                                .color(theme::FINE),
                        );
                    });
                });
                ui.add_space(4.0);
                widgets::section_title(ui, "Stats");
                for stat in demon::EDITABLE_STATS {
                    let field = Field::CompendiumStat(chosen.id, stat);
                    if session.value(field).is_none() {
                        continue;
                    }
                    let hint = session.stat_hint(field);
                    labelled_row(
                        ui,
                        session,
                        field,
                        demon::STAT_NAMES[stat],
                        &hint,
                        1,
                        actions,
                    );
                }
                ui.add_space(8.0);
                super::skills::show(ui, session, SkillHolder::Compendium(chosen.id), actions);
                ui.add_space(8.0);
                widgets::section_title(ui, "Read only");
                read_only(ui, "Experience", &widgets::grouped(chosen.exp));
                match save.compendium_innate(chosen.id) {
                    Some(0) | None => read_only(ui, "Innate skill", "None"),
                    Some(innate) => read_only(ui, "Innate skill", &session.skill_label(innate)),
                }
                read_only(
                    ui,
                    "Number in the game's tables",
                    &format!("#{}", chosen.id),
                );
            });
        });
    });
}

/// A demon being registered new: what its entry will have, from the game's tables, and a way
/// not to register it.
fn new_entry(ui: &mut Ui, session: &Session, id: u16, name: &str, actions: &mut Vec<Action>) {
    let Some(game) = session.game() else {
        return;
    };
    let Some(base) = game.demon_base(id) else {
        return;
    };
    widgets::card(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.horizontal(|ui| {
            ui.label(theme::heading(name, 26.0));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.label(
                    egui::RichText::new(format!("Lv {}", base.level))
                        .font(theme::bold(18.0))
                        .color(theme::FINE),
                );
            });
        });
        ui.add(
            egui::Label::new(
                egui::RichText::new(
                    "Registered when you write to the slot, as the game registers a demon just \
                     recruited. Its stats and skills can be changed once it's written.",
                )
                .color(theme::CHANGED),
            )
            .wrap(),
        );
        ui.horizontal(|ui| {
            if widgets::small_button(ui, "Don't register", widgets::Kind::Quiet).clicked() {
                actions.push(Action::AddEntry(id, false));
            }
        });
        ui.add_space(4.0);
        widgets::section_title(ui, "Stats");
        for (stat, value) in base.stats.iter().enumerate() {
            read_only(ui, demon::STAT_NAMES[stat], &value.to_string());
        }
        ui.add_space(8.0);
        widgets::section_title(ui, "Skills");
        for (i, skill) in base.skills.iter().enumerate() {
            read_only(
                ui,
                &format!("{}", i + 1),
                &session.skill_label(*skill as u32),
            );
        }
        ui.add_space(8.0);
        widgets::section_title(ui, "Read only");
        if let Some(race) = game.race_name(base.race) {
            read_only(ui, "Race", race);
        }
        let innate = match base.innate {
            0 => "None".to_owned(),
            skill => session.skill_label(skill as u32),
        };
        read_only(ui, "Innate skill", &innate);
        read_only(ui, "Number in the game's tables", &format!("#{id}"));
    });
}
