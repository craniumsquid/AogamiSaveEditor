//! The Overview tab: Macca and Glory to change, and the game's progress to look at.

use super::widgets;
use super::{theme, Action};
use crate::session::{Field, Session};
use eframe::egui::{self, Ui};

/// A row with a stepper for `field`, a Max button, and a revert button once it has changed.
pub fn field_row(
    ui: &mut Ui,
    session: &Session,
    field: Field,
    hint: &str,
    step: u64,
    actions: &mut Vec<Action>,
) {
    let label = session.label(field);
    labelled_row(ui, session, field, &label, hint, step, actions);
}

/// [`field_row`] under a label of its own.
pub fn labelled_row(
    ui: &mut Ui,
    session: &Session,
    field: Field,
    label: &str,
    hint: &str,
    step: u64,
    actions: &mut Vec<Action>,
) {
    let Some(value) = session.value(field) else {
        return;
    };
    let range = session.range(field);
    let original = session.original(field);
    let changed = value != original;
    widgets::marked_row(ui, label, Some(hint), !field.tried(), |ui| {
        if changed {
            let tip = format!("Put back {}", widgets::grouped(original));
            if widgets::icon_button(ui, "⟲", &tip).clicked() {
                actions.push(Action::Revert(field));
            }
        } else {
            // Keeps the steppers lined up whether or not a row has changed.
            ui.add_space(30.0 + ui.spacing().item_spacing.x);
        }
        if let Some(new) = widgets::stepper(ui, value, range.clone(), step, 110.0, changed) {
            actions.push(Action::Set(field, new));
        }
        // Disabled at the maximum rather than hidden, so the row doesn't shift.
        ui.add_enabled_ui(value < *range.end(), |ui| {
            if widgets::small_button(ui, "Max", widgets::Kind::Quiet)
                .on_hover_text(format!("Set to {}", widgets::grouped(*range.end())))
                .clicked()
            {
                actions.push(Action::Set(field, *range.end()));
            }
        });
    });
}

pub fn show(ui: &mut Ui, session: &Session, actions: &mut Vec<Action>) {
    ui.label(theme::heading("Overview", 34.0));
    ui.add_space(10.0);

    widgets::card(ui, |ui| {
        ui.set_width(ui.available_width());
        widgets::section_title(ui, "Money");
        for (key, step) in [("macca", 1000), ("glory", 100)] {
            let field = Field::Value(key);
            let hint = format!("Up to {}", widgets::grouped(*session.range(field).end()));
            field_row(ui, session, field, &hint, step, actions);
        }
    });
    ui.add_space(12.0);
    widgets::card(ui, |ui| {
        ui.set_width(ui.available_width());
        widgets::section_title(ui, "Miman");
        let hint = format!(
            "Of {}. Raising it marks Miman found, area by area; lowering it unmarks the last \
             found. Gustave's rewards are claimed from him as usual; the 5 Glory each gives on \
             finding isn't added.",
            crate::layout::miman::TOTAL
        );
        field_row(ui, session, Field::MimanFound, &hint, 5, actions);
    });
    ui.add_space(12.0);

    let save = session.save();
    let s = session.summary();
    widgets::card(ui, |ui| {
        ui.set_width(ui.available_width());
        widgets::section_title(ui, "Progress");
        read_only(ui, "Canon", s.canon);
        read_only(ui, "Difficulty", s.difficulty);
        read_only(ui, "Play time", &crate::time::play_time(s.play_time));
        read_only(ui, "Cycles", &save.int("cycles").to_string());
        // Only how many are held: the game works out how many it can hold from the Divine
        // Garrison miracles learned, and the byte the save keeps can be behind that.
        read_only(ui, "Demons in stock", &s.demons.to_string());
        read_only(ui, "Saved", &crate::time::format(s.saved)[..16]);
    });
}

pub fn read_only(ui: &mut Ui, label: &str, value: &str) {
    ui.horizontal(|ui| {
        ui.spacing_mut().interact_size.y = 24.0;
        ui.label(egui::RichText::new(label).color(theme::MUTED));
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.label(egui::RichText::new(value).font(theme::semibold(15.0)));
        });
    });
}
