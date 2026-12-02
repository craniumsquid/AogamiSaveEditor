//! The dialogs: writing to the slot, restoring a backup, leaving with changes unwritten,
//! typing a folder's path, and saying what went wrong.

use super::widgets::{self, Kind};
use super::{browser, theme, Action, FolderFor};
use crate::game::SkillHolder;
use crate::session::Session;
use eframe::egui::{
    self, Align, Align2, Color32, Context, Frame, Id, Key, Layout, Margin, Order, Rounding, Sense,
    Ui,
};
use std::path::PathBuf;

/// Remembers that the path box has had the cursor put in it, so it is done once.
pub const FOLDER_PATH_FOCUSED: &str = "folder-path-focused";
/// The same for the skill search.
pub const SKILL_SEARCH_FOCUSED: &str = "skill-search-focused";
/// How many matching skills the skill dialog shows at once.
const SKILLS_SHOWN: usize = 14;

/// What to do once the person has dealt with their unwritten changes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum After {
    /// Go back to the slot browser.
    Back,
    /// Open this slot.
    Open(PathBuf),
    /// Close the window.
    Close,
}

#[derive(Debug)]
pub enum Dialog {
    /// About to write the changes over the slot.
    ConfirmWrite {
        /// What the person was doing when they chose to write first.
        then: Option<After>,
        /// Why the last try failed.
        error: Option<String>,
    },
    /// About to put a backup back over the slot.
    ConfirmRestore { backup: PathBuf },
    /// About to leave a slot with changes that have not been written.
    Unwritten { then: After },
    /// Asking for the saves folder's path as text.
    FolderPath {
        what: FolderFor,
        path: String,
        /// Why the last path wasn't taken.
        error: Option<String>,
    },
    /// Choosing a skill for a holder, to replace one (`slot`) or to add.
    Skill {
        holder: SkillHolder,
        slot: Option<usize>,
        query: String,
    },
    /// Choosing a demon never had to register in the Compendium.
    NewDemon { query: String },
    /// Something could not be done.
    Problem { title: String, detail: String },
}

pub fn show(
    ctx: &Context,
    dialog: &mut Dialog,
    session: Option<&Session>,
    actions: &mut Vec<Action>,
) {
    // Dim everything behind and swallow clicks meant for it.
    let screen = ctx.screen_rect();
    egui::Area::new(Id::new("dialog-backdrop"))
        .order(Order::Middle)
        .fixed_pos(screen.min)
        .show(ctx, |ui| {
            ui.allocate_response(screen.size(), Sense::click());
            ui.painter()
                .rect_filled(screen, Rounding::ZERO, Color32::from_black_alpha(180));
        });
    egui::Area::new(Id::new("dialog"))
        .order(Order::Foreground)
        .anchor(Align2::CENTER_CENTER, [0.0, -20.0])
        .show(ctx, |ui| {
            Frame::none()
                .fill(theme::DIALOG)
                .stroke(theme::stroke(1.0, theme::LINE_STRONG))
                .rounding(Rounding::same(10.0))
                .inner_margin(Margin::same(24.0))
                .show(ui, |ui| {
                    ui.set_width(match dialog {
                        Dialog::FolderPath { .. }
                        | Dialog::Skill { .. }
                        | Dialog::NewDemon { .. } => 640.0,
                        _ => 480.0,
                    });
                    ui.spacing_mut().item_spacing.y = 10.0;
                    match dialog {
                        Dialog::ConfirmWrite { error, .. } => {
                            confirm_write(ui, error, session, actions)
                        }
                        Dialog::ConfirmRestore { backup } => {
                            confirm_restore(ui, backup, session, actions)
                        }
                        Dialog::Unwritten { .. } => unwritten(ui, session, actions),
                        Dialog::FolderPath { what, path, error } => {
                            folder_path(ui, *what, path, error, actions)
                        }
                        Dialog::Skill {
                            holder,
                            slot,
                            query,
                        } => skill(ui, *holder, *slot, query, session, actions),
                        Dialog::NewDemon { query } => new_demon(ui, query, session, actions),
                        Dialog::Problem { title, detail } => problem(ui, title, detail, actions),
                    }
                });
        });
    if ctx.input(|i| i.key_pressed(Key::Escape)) {
        actions.push(Action::CloseDialog);
    }
}

fn title(ui: &mut Ui, text: &str) {
    ui.label(theme::heading(text, 24.0));
}

fn text(ui: &mut Ui, text: &str, color: Color32) {
    ui.add(egui::Label::new(egui::RichText::new(text).color(color)).wrap());
}

fn buttons(ui: &mut Ui, add: impl FnOnce(&mut Ui)) {
    ui.add_space(4.0);
    ui.with_layout(Layout::right_to_left(Align::Center), add);
}

fn slot_of(session: Option<&Session>) -> String {
    session.map_or_else(
        || "the slot".to_owned(),
        |s| browser::slot_name(s.slot(), s.slot_number()),
    )
}

fn error_box(ui: &mut Ui, error: &str) {
    Frame::none()
        .fill(theme::CORAL_BG)
        .stroke(theme::stroke(1.0, theme::CORAL_LINE))
        .rounding(Rounding::same(6.0))
        .inner_margin(Margin::symmetric(12.0, 8.0))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            text(ui, error, theme::CORAL);
        });
}

fn confirm_write(
    ui: &mut Ui,
    error: &Option<String>,
    session: Option<&Session>,
    actions: &mut Vec<Action>,
) {
    let slot = slot_of(session);
    title(ui, &format!("Write to {slot}?"));
    if let Some(session) = session {
        for entry in super::changes::entries(session) {
            ui.horizontal_wrapped(|ui| {
                ui.label(egui::RichText::new(&entry.label).font(theme::semibold(15.0)));
                if !entry.tried {
                    widgets::untried(ui);
                }
                ui.label(egui::RichText::new(&entry.before).color(theme::MUTED));
                ui.label(egui::RichText::new("➡").color(theme::MUTED));
                ui.label(
                    egui::RichText::new(&entry.after)
                        .font(theme::semibold(15.0))
                        .color(theme::CHANGED),
                );
            });
        }
    }
    if session.is_some_and(|s| s.changes().iter().any(|c| !c.field.tried())) {
        text(
            ui,
            "Changes marked UNTRIED haven't been loaded in the game yet. Load the slot to \
             check them; if it doesn't load, or shows the wrong values, restore the backup \
             from the Backups tab.",
            theme::LAVENDER,
        );
    }
    text(
        ui,
        &format!(
            "The game has a fixed set of slots, so this replaces {slot}. What it holds now is \
             backed up first, and can be put back from the Backups tab."
        ),
        theme::TEXT_SOFT,
    );
    text(
        ui,
        "Close the game before writing: it reads the load screen once, when it starts, and \
         could save over the slot.",
        theme::ACCENT,
    );
    if let Some(error) = error {
        error_box(ui, error);
    }
    buttons(ui, |ui| {
        if widgets::button(ui, &format!("Write to {slot}"), Kind::Primary).clicked() {
            actions.push(Action::Write);
        }
        if widgets::button(ui, "Cancel", Kind::Quiet).clicked() {
            actions.push(Action::CloseDialog);
        }
    });
}

fn confirm_restore(
    ui: &mut Ui,
    backup: &std::path::Path,
    session: Option<&Session>,
    actions: &mut Vec<Action>,
) {
    let slot = slot_of(session);
    title(ui, &format!("Restore {slot}?"));
    let name = backup
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    text(
        ui,
        &format!(
            "This puts the backup {name} back over {slot}. What {slot} holds now is backed up \
             first, so this can be undone the same way."
        ),
        theme::TEXT_SOFT,
    );
    if session.is_some_and(Session::is_dirty) {
        text(
            ui,
            "Your changes that aren't written yet will be dropped.",
            theme::CHANGED,
        );
    }
    text(ui, "Close the game before restoring.", theme::ACCENT);
    buttons(ui, |ui| {
        if widgets::button(ui, "Restore", Kind::Primary).clicked() {
            actions.push(Action::Restore(backup.to_owned()));
        }
        if widgets::button(ui, "Cancel", Kind::Quiet).clicked() {
            actions.push(Action::CloseDialog);
        }
    });
}

fn unwritten(ui: &mut Ui, session: Option<&Session>, actions: &mut Vec<Action>) {
    let count = session.map_or(0, |s| super::changes::entries(s).len());
    title(ui, "Write your changes first?");
    text(
        ui,
        &format!(
            "{} to {} {} not been written. Leaving now drops {}.",
            match count {
                1 => "One change".to_owned(),
                n => format!("{n} changes"),
            },
            slot_of(session),
            if count == 1 { "has" } else { "have" },
            if count == 1 { "it" } else { "them" },
        ),
        theme::TEXT_SOFT,
    );
    buttons(ui, |ui| {
        if widgets::button(ui, "Write…", Kind::Primary).clicked() {
            actions.push(Action::AskWrite);
        }
        if widgets::button(ui, "Drop them", Kind::Secondary).clicked() {
            actions.push(Action::Discard);
        }
        if widgets::button(ui, "Keep editing", Kind::Quiet).clicked() {
            actions.push(Action::CloseDialog);
        }
    });
}

fn folder_path(
    ui: &mut Ui,
    what: FolderFor,
    path: &mut String,
    error: &Option<String>,
    actions: &mut Vec<Action>,
) {
    let (heading, explain, hint) = match what {
        FolderFor::Saves => (
            "Type the saves folder's path",
            "The folder named after your Steam account, the folder that holds it, or a single \
             slot's file. Pasting a path copied from a file manager works too.",
            "%APPDATA%\\SEGA\\SMT5V\\Steam",
        ),
        FolderFor::Game => (
            "Type the game's path",
            "The game's folder, SMT5V, in your Steam library: in Steam, right-click the game, \
             then Manage, then Browse local files, and copy the path from there.",
            "C:\\Program Files (x86)\\Steam\\steamapps\\common\\SMT5V",
        ),
    };
    title(ui, heading);
    text(ui, explain, theme::TEXT_SOFT);
    let response = ui.add(
        egui::TextEdit::singleline(path)
            .desired_width(f32::INFINITY)
            .font(theme::body(15.0))
            .hint_text(hint),
    );
    let focused = Id::new(FOLDER_PATH_FOCUSED);
    if !ui.data(|d| d.get_temp::<bool>(focused).unwrap_or(false)) {
        response.request_focus();
        ui.data_mut(|d| d.insert_temp(focused, true));
    }
    let entered = response.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter));
    if let Some(error) = error {
        error_box(ui, error);
    }
    buttons(ui, |ui| {
        if widgets::button(ui, "Open", Kind::Primary).clicked() || entered {
            actions.push(Action::UseFolderPath(what, path.clone()));
        }
        if widgets::button(ui, "Cancel", Kind::Quiet).clicked() {
            actions.push(Action::CloseDialog);
        }
    });
}

fn skill(
    ui: &mut Ui,
    holder: SkillHolder,
    slot: Option<usize>,
    query: &mut String,
    session: Option<&Session>,
    actions: &mut Vec<Action>,
) {
    let Some(session) = session else {
        return;
    };
    let who = session.holder_label(holder);
    let heading = match slot {
        Some(i) => {
            let now = session.skills(holder)[i].1;
            format!("Replace {}", session.skill_label(now))
        }
        None => format!("Give {who} a skill"),
    };
    title(ui, &heading);
    text(
        ui,
        &format!(
            "The skills {who} can have that it doesn't yet: shared skills{}. Skills that belong \
             to another demon, and enemies' actions, aren't offered.",
            match holder {
                SkillHolder::Nahobino => " and the Nahobino's own",
                SkillHolder::Demon(_) | SkillHolder::Compendium(_) => " and its own",
            }
        ),
        theme::TEXT_SOFT,
    );
    let response = ui.add(
        egui::TextEdit::singleline(query)
            .desired_width(f32::INFINITY)
            .font(theme::body(15.0))
            .hint_text("Search, such as Agi"),
    );
    let focused = Id::new(SKILL_SEARCH_FOCUSED);
    if !ui.data(|d| d.get_temp::<bool>(focused).unwrap_or(false)) {
        response.request_focus();
        ui.data_mut(|d| d.insert_temp(focused, true));
    }
    let words: Vec<String> = query.split_whitespace().map(str::to_lowercase).collect();
    let typed = words.join(" ");
    let mut matches: Vec<(u32, String)> = session
        .offerable_skills(holder)
        .into_iter()
        .filter(|(_, name)| {
            let name = name.to_lowercase();
            words.iter().all(|w| name.contains(w.as_str()))
        })
        .collect();
    // The name typed first, then names starting with it, then the rest, each by name.
    matches.sort_by_key(|(_, name)| {
        let name = name.to_lowercase();
        (name != typed, !name.starts_with(&typed))
    });
    egui::ScrollArea::vertical()
        .max_height(380.0)
        .auto_shrink([false, true])
        .show(ui, |ui| {
            if matches.is_empty() {
                ui.label(egui::RichText::new("No skill matches that.").color(theme::MUTED));
            }
            for (id, name) in matches.iter().take(SKILLS_SHOWN) {
                widgets::row(ui, name, Some(&format!("#{id}")), |ui| {
                    if widgets::small_button(ui, "Choose", Kind::Secondary).clicked() {
                        actions.push(Action::SetSkill(holder, slot, *id));
                    }
                });
            }
            if matches.len() > SKILLS_SHOWN {
                ui.label(
                    egui::RichText::new(format!(
                        "{} more; type more of the name to narrow it down.",
                        matches.len() - SKILLS_SHOWN
                    ))
                    .color(theme::MUTED),
                );
            }
        });
    buttons(ui, |ui| {
        if widgets::button(ui, "Cancel", Kind::Quiet).clicked() {
            actions.push(Action::CloseDialog);
        }
    });
}

fn new_demon(
    ui: &mut Ui,
    query: &mut String,
    session: Option<&Session>,
    actions: &mut Vec<Action>,
) {
    let Some(session) = session else {
        return;
    };
    title(ui, "Register a demon in the Compendium");
    text(
        ui,
        "Demons not yet registered, as the game's tables have them at their base level, with \
         their base skills, as a demon just recruited is registered. Demons in stock are \
         registered from the Demons tab, as they are.",
        theme::TEXT_SOFT,
    );
    let response = ui.add(
        egui::TextEdit::singleline(query)
            .desired_width(f32::INFINITY)
            .font(theme::body(15.0))
            .hint_text("Search by name or race, such as Pixie or Fairy"),
    );
    let focused = Id::new(SKILL_SEARCH_FOCUSED);
    if !ui.data(|d| d.get_temp::<bool>(focused).unwrap_or(false)) {
        response.request_focus();
        ui.data_mut(|d| d.insert_temp(focused, true));
    }
    let words: Vec<String> = query.split_whitespace().map(str::to_lowercase).collect();
    let typed = words.join(" ");
    let game = session.game();
    let race = |r: u16| game.and_then(|g| g.race_name(r)).unwrap_or("").to_owned();
    let mut matches: Vec<(u16, String, String)> = session
        .addable()
        .into_iter()
        .map(|d| {
            let name = session
                .demon_name(d.id)
                .map_or_else(|| format!("Demon #{}", d.id), str::to_owned);
            let line = match race(d.race).as_str() {
                "" => format!("Lv {}", d.level),
                r => format!("{r} · Lv {}", d.level),
            };
            (d.id, name, line)
        })
        .filter(|(_, name, line)| {
            let both = format!("{} {}", name.to_lowercase(), line.to_lowercase());
            words.iter().all(|w| both.contains(w.as_str()))
        })
        .collect();
    matches.sort_by_key(|(_, name, _)| {
        let name = name.to_lowercase();
        (name != typed, !name.starts_with(&typed), name)
    });
    egui::ScrollArea::vertical()
        .max_height(380.0)
        .auto_shrink([false, true])
        .show(ui, |ui| {
            if matches.is_empty() {
                ui.label(
                    egui::RichText::new("No demon to register matches that.").color(theme::MUTED),
                );
            }
            for (id, name, line) in matches.iter().take(SKILLS_SHOWN) {
                widgets::row(ui, name, Some(line), |ui| {
                    if widgets::small_button(ui, "Register", Kind::Secondary).clicked() {
                        actions.push(Action::AddEntry(*id, true));
                    }
                });
            }
            if matches.len() > SKILLS_SHOWN {
                ui.label(
                    egui::RichText::new(format!(
                        "{} more; type more of the name to narrow it down.",
                        matches.len() - SKILLS_SHOWN
                    ))
                    .color(theme::MUTED),
                );
            }
        });
    buttons(ui, |ui| {
        if widgets::button(ui, "Cancel", Kind::Quiet).clicked() {
            actions.push(Action::CloseDialog);
        }
    });
}

fn problem(ui: &mut Ui, title_text: &str, detail: &str, actions: &mut Vec<Action>) {
    title(ui, title_text);
    text(ui, detail, theme::TEXT_SOFT);
    buttons(ui, |ui| {
        if widgets::button(ui, "OK", Kind::Primary).clicked() {
            actions.push(Action::CloseDialog);
        }
    });
}
