//! The game's own files, read in the background for names and limits, and the notice the
//! tabs that use them show while they aren't there.

use super::widgets::{self, Kind};
use super::{theme, Action, FolderFor};
use crate::gamedata::GameData;
use eframe::egui::{self, Ui};
use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::sync::Arc;

pub enum GameFiles {
    /// Not found, and none chosen.
    Missing,
    Loading(Receiver<Result<GameData, String>>),
    Ready(Arc<GameData>),
    /// The folder chosen couldn't be read, and why.
    Failed(String),
}

impl GameFiles {
    /// Starts reading the game's files in `dir`.
    pub fn start(dir: PathBuf) -> GameFiles {
        let (send, receive) = mpsc::channel();
        std::thread::spawn(move || {
            let _ = send.send(GameData::load(&dir).map_err(|e| format!("{e:#}")));
        });
        GameFiles::Loading(receive)
    }

    /// Takes the result once it is ready, and returns the names when they have just arrived.
    pub fn poll(&mut self) -> Option<Arc<GameData>> {
        let GameFiles::Loading(receive) = self else {
            return None;
        };
        match receive.try_recv() {
            Ok(Ok(data)) => {
                let data = Arc::new(data);
                *self = GameFiles::Ready(data.clone());
                Some(data)
            }
            Ok(Err(why)) => {
                *self = GameFiles::Failed(why);
                None
            }
            Err(TryRecvError::Empty) => None,
            Err(TryRecvError::Disconnected) => {
                *self = GameFiles::Failed("reading the game's files stopped".to_owned());
                None
            }
        }
    }

    pub fn is_loading(&self) -> bool {
        matches!(self, GameFiles::Loading(_))
    }

    pub fn data(&self) -> Option<Arc<GameData>> {
        match self {
            GameFiles::Ready(data) => Some(data.clone()),
            _ => None,
        }
    }
}

/// A notice saying why names aren't shown, with the way to fix it. Shows nothing once the
/// names are there.
pub fn notice(ui: &mut Ui, game: &GameFiles, actions: &mut Vec<Action>) {
    let (text, color) = match game {
        GameFiles::Ready(_) => return,
        GameFiles::Loading(_) => (
            "Reading names from the game's files…".to_owned(),
            theme::MUTED,
        ),
        GameFiles::Missing => (
            "Names come from the game's own files, and the game wasn't found. Choose its \
             folder, SMT5V, in your Steam library."
                .to_owned(),
            theme::TEXT_SOFT,
        ),
        GameFiles::Failed(why) => (
            format!("The game's files couldn't be read: {why}"),
            theme::CORAL,
        ),
    };
    widgets::card(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.add(egui::Label::new(egui::RichText::new(text).color(color)).wrap());
        if !game.is_loading() {
            ui.horizontal(|ui| {
                if widgets::button(ui, "Choose the game's folder…", Kind::Secondary).clicked() {
                    actions.push(Action::PickGameFolder);
                }
                if widgets::button(ui, "Type its path…", Kind::Quiet).clicked() {
                    actions.push(Action::AskFolderPath(FolderFor::Game));
                }
            });
        }
    });
    ui.add_space(12.0);
}
