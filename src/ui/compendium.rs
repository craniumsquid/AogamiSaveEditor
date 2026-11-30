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
const CHOSEN: &str = "compendium-chosen";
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
    ui.label(theme::heading("Compendium", 34.0));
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
    if registered.is_empty() {
        widgets::card(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(egui::RichText::new("No demons registered yet.").color(theme::MUTED));
        });
        return;
    }
    let chosen_id = Id::new(CHOSEN);
    let chosen: u16 = ui
        .data(|d| d.get_temp(chosen_id))
        .unwrap_or(registered[0].id);
    let chosen = registered
        .iter()
        .find(|r| r.id == chosen)
        .unwrap_or(&registered[0]);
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
                    for r in registered
                        .iter()
                        .filter(|r| name(r.id).to_lowercase().contains(&query))
                    {
                        let line = format!("Lv {}", r.level);
                        if list_row(
                            ui,
                            &name(r.id),
                            &line,
                            r.id == chosen.id,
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
                    let Some((natural, _)) = save.compendium_stat(chosen.id, stat) else {
                        continue;
                    };
                    let field = Field::CompendiumStat(chosen.id, stat);
                    let bonus = session
                        .value(field)
                        .unwrap_or(natural)
                        .saturating_sub(natural);
                    let hint = format!("Natural {natural} · bonuses {bonus}");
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
                for stat in 0..2 {
                    if let Some((natural, bonus)) = save.compendium_stat(chosen.id, stat) {
                        read_only(ui, demon::STAT_NAMES[stat], &format!("{}", natural + bonus));
                    }
                }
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
