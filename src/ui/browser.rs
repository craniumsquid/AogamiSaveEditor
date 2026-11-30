//! The slot browser: every slot in the saves folder, with what the game's load screen would
//! show, grouped by Steam user.

use super::widgets::{self, Kind};
use super::{theme, Action};
use crate::slots::{self, Kind as SlotKind, Summary};
use crate::time;
use eframe::egui::{self, Align, Frame, Layout, Margin, Rounding, Sense, Ui, Vec2};
use std::path::{Path, PathBuf};

/// One slot, read for the browser.
pub struct Entry {
    pub path: PathBuf,
    pub number: Option<u32>,
    /// What the load screen would show, or why it can't be read.
    pub summary: Result<Summary, String>,
}

/// One Steam user's folder of slots.
pub struct Folder {
    pub path: PathBuf,
    pub slots: Vec<Entry>,
}

impl Folder {
    /// The folder's name: the Steam account's ID.
    pub fn label(&self) -> String {
        self.path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_else(|| self.path.display().to_string())
    }
}

pub struct BrowserState {
    /// The folders looked in: the game's own, or the one chosen.
    pub roots: Vec<PathBuf>,
    /// Whether the roots were found by looking, not chosen.
    pub detected: bool,
    pub folders: Vec<Folder>,
    /// Which of the folders is shown.
    pub selected: usize,
}

impl BrowserState {
    pub fn new(roots: Vec<PathBuf>, detected: bool) -> BrowserState {
        let mut state = BrowserState {
            roots,
            detected,
            folders: Vec::new(),
            selected: 0,
        };
        state.scan();
        state
    }

    /// Shows this folder from now on.
    pub fn set_dir(&mut self, dir: PathBuf) {
        self.roots = vec![dir];
        self.detected = false;
        self.selected = 0;
        self.scan();
    }

    /// Reads the folders again.
    pub fn scan(&mut self) {
        self.folders = self
            .roots
            .iter()
            .flat_map(|root| slots::save_folders(root))
            .map(|path| Folder {
                slots: slots::list(&path)
                    .into_iter()
                    .filter(|s| s.kind == SlotKind::Game)
                    .map(|s| Entry {
                        summary: s.summary().map_err(|e| format!("{e:#}")),
                        number: s.number,
                        path: s.path,
                    })
                    .collect(),
                path,
            })
            .filter(|f| !f.slots.is_empty())
            .collect();
        self.selected = self.selected.min(self.folders.len().saturating_sub(1));
    }

    pub fn slot_count(&self) -> usize {
        self.folders.iter().map(|f| f.slots.len()).sum()
    }
}

/// `then` as "5 minutes ago", against `now`, both in seconds since 1970.
pub fn ago(now: i64, then: i64) -> String {
    let secs = (now - then).max(0);
    let (n, unit) = match secs {
        0..60 => return "just now".into(),
        60..3600 => (secs / 60, "minute"),
        3600..86_400 => (secs / 3600, "hour"),
        _ => (secs / 86_400, "day"),
    };
    format!("{n} {unit}{} ago", if n == 1 { "" } else { "s" })
}

/// "Slot 07", or the file's name for a slot whose name has no number.
pub fn slot_name(path: &Path, number: Option<u32>) -> String {
    match number {
        Some(n) => format!("Slot {n:02}"),
        None => path
            .file_stem()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default(),
    }
}

pub fn show(ui: &mut Ui, state: &BrowserState, hovering: bool, actions: &mut Vec<Action>) {
    Frame::none()
        .inner_margin(Margin {
            left: 32.0,
            right: 32.0,
            top: 24.0,
            bottom: 24.0,
        })
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = 2.0;
                    ui.label(theme::heading("Choose a slot", 34.0));
                    let count = state.slot_count();
                    let line = match (count, state.roots.first()) {
                        (0, _) => "No slots found.".to_owned(),
                        (n, Some(root)) => format!(
                            "{n} slot{} in {}",
                            if n == 1 { "" } else { "s" },
                            root.display()
                        ),
                        (n, None) => format!("{n} slots"),
                    };
                    ui.label(egui::RichText::new(line).color(theme::MUTED));
                });
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if widgets::button(ui, "Refresh", Kind::Quiet).clicked() {
                        actions.push(Action::Refresh);
                    }
                    if widgets::button(ui, "Type a path…", Kind::Quiet).clicked() {
                        actions.push(Action::AskFolderPath(super::FolderFor::Saves));
                    }
                    if widgets::button(ui, "Choose folder…", Kind::Secondary).clicked() {
                        actions.push(Action::PickFolder);
                    }
                });
            });
            ui.add_space(14.0);
            if hovering {
                drop_zone(ui);
                return;
            }
            if state.folders.is_empty() {
                not_found(ui, state, actions);
                return;
            }
            if state.folders.len() > 1 {
                ui.horizontal_wrapped(|ui| {
                    for (i, folder) in state.folders.iter().enumerate() {
                        let kind = if i == state.selected {
                            Kind::Secondary
                        } else {
                            Kind::Quiet
                        };
                        let label = format!("Steam user {}", folder.label());
                        if widgets::button(ui, &label, kind).clicked() {
                            actions.push(Action::SelectUser(i));
                        }
                    }
                });
                ui.add_space(10.0);
            }
            let folder = &state.folders[state.selected];
            egui::ScrollArea::vertical()
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing = Vec2::splat(14.0);
                        for entry in &folder.slots {
                            if card(ui, entry).clicked() {
                                actions.push(Action::Open(entry.path.clone()));
                            }
                        }
                    });
                });
        });
}

const CARD: Vec2 = Vec2::new(318.0, 118.0);

fn card(ui: &mut Ui, entry: &Entry) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(CARD, Sense::click());
    if !ui.is_rect_visible(rect) {
        return response;
    }
    let hot = response.hovered();
    let painter = ui.painter_at(rect);
    painter.rect(
        rect,
        Rounding::same(6.0),
        if hot { theme::WIDGET } else { theme::PANEL },
        theme::stroke(1.0, if hot { theme::ACCENT_LINE } else { theme::LINE }),
    );
    let inner = rect.shrink2(Vec2::new(16.0, 12.0));
    let mut child = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(inner)
            .layout(Layout::top_down(Align::Min)),
    );
    child.spacing_mut().item_spacing.y = 2.0;
    child.horizontal(|ui| {
        ui.label(
            egui::RichText::new(slot_name(&entry.path, entry.number).to_uppercase())
                .font(theme::bold(13.0))
                .color(theme::ACCENT)
                .extra_letter_spacing(1.2),
        );
        if let Ok(summary) = &entry.summary {
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let canon = summary
                    .canon
                    .strip_prefix("Canon of ")
                    .unwrap_or(summary.canon);
                widgets::badge(ui, &canon.to_uppercase(), theme::LAVENDER, theme::SUNKEN);
            });
        }
    });
    match &entry.summary {
        Ok(s) => {
            widgets::clipped(&mut child, &s.name, theme::bold(20.0), theme::TEXT);
            widgets::clipped(
                &mut child,
                &format!(
                    "Lv {} · {} · {}",
                    s.level,
                    s.difficulty,
                    time::play_time(s.play_time)
                ),
                theme::medium(14.0),
                theme::TEXT_SOFT,
            );
            widgets::clipped(
                &mut child,
                &format!("Saved {}", &time::format(s.saved)[..16]),
                theme::body(13.0),
                theme::MUTED,
            );
        }
        Err(why) => {
            child.add(
                egui::Label::new(
                    egui::RichText::new(format!("Can't be read: {why}"))
                        .font(theme::body(13.0))
                        .color(theme::CORAL),
                )
                .wrap(),
            );
        }
    }
    response.on_hover_cursor(egui::CursorIcon::PointingHand)
}

fn drop_zone(ui: &mut Ui) {
    let (rect, _) = ui.allocate_exact_size(
        Vec2::new(ui.available_width(), ui.available_height().max(200.0)),
        Sense::hover(),
    );
    ui.painter().rect(
        rect,
        Rounding::same(10.0),
        theme::ACCENT_BG,
        theme::stroke(2.0, theme::ACCENT_LINE),
    );
    ui.painter().text(
        rect.center(),
        egui::Align2::CENTER_CENTER,
        "Drop a slot, or a folder of slots, to open it",
        theme::semibold(18.0),
        theme::ACCENT,
    );
}

fn not_found(ui: &mut Ui, state: &BrowserState, actions: &mut Vec<Action>) {
    widgets::card(ui, |ui| {
        ui.set_width(ui.available_width().min(720.0));
        let title = if state.roots.is_empty() || state.detected {
            "The game's saves weren't found"
        } else {
            "No slots in that folder"
        };
        ui.label(theme::heading(title, 22.0));
        ui.add(
            egui::Label::new(
                egui::RichText::new(
                    "The Steam version keeps its saves in a folder named after your Steam \
                     account, inside %APPDATA%\\SEGA\\SMT5V\\Steam. On Linux and Steam Deck, \
                     that is inside the game's Proton prefix, steamapps/compatdata/1875830. \
                     Choose that folder, type its path, or drop a slot onto this window.",
                )
                .color(theme::TEXT_SOFT),
            )
            .wrap(),
        );
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            if widgets::button(ui, "Choose folder…", Kind::Primary).clicked() {
                actions.push(Action::PickFolder);
            }
            if widgets::button(ui, "Type a path…", Kind::Secondary).clicked() {
                actions.push(Action::AskFolderPath(super::FolderFor::Saves));
            }
        });
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ages() {
        assert_eq!(ago(1000, 990), "just now");
        assert_eq!(ago(1000, 1000 - 60), "1 minute ago");
        assert_eq!(ago(10_000, 10_000 - 7200), "2 hours ago");
        assert_eq!(ago(1_000_000, 1_000_000 - 86_400 * 3), "3 days ago");
        assert_eq!(slot_name(Path::new("GameSave07.sav"), Some(7)), "Slot 07");
    }
}
