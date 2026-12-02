//! The interface: a slot browser, and an editor for the slot that is open.
//!
//! [`EditorApp::update`] draws one frame. Everything a person does in a frame is collected as
//! [`Action`]s and applied afterwards, so drawing never changes what is being drawn. The
//! folder picker and the system file manager are behind [`Platform`], which lets the tests
//! drive the whole interface without a screen.

pub mod backups;
pub mod browser;
pub mod changes;
pub mod compendium;
pub mod demons;
pub mod dialogs;
pub mod essences;
pub mod game;
pub mod info;
pub mod items;
pub mod miracles;
pub mod nahobino;
pub mod overview;
pub mod skills;
pub mod theme;
pub mod toast;
pub mod widgets;

use crate::game::SkillHolder;
use crate::session::{Field, Session};
use browser::BrowserState;
use dialogs::{After, Dialog};
use eframe::egui::{
    self, Align, Align2, Context, CursorIcon, Frame, Key, KeyboardShortcut, Layout, Margin,
    Modifiers, Pos2, Rounding, Sense, Ui, Vec2, ViewportCommand,
};
use std::path::{Path, PathBuf};
use toast::{Toast, Toasts, Tone};
use widgets::Kind;

/// Below this width the Changes panel is hidden until asked for.
const NARROW_WINDOW: f32 = 1180.0;

/// What the app needs from the system it runs on.
pub trait Platform {
    /// Asks the person to choose a folder. `None` if they cancel.
    fn pick_folder(&self, title: &str, start: Option<&Path>) -> Option<PathBuf>;
    /// Shows `path` in the system's file manager.
    fn reveal(&self, path: &Path);
}

/// How the app starts.
#[derive(Default)]
pub struct Options {
    /// The saves folder to show. Without one, the game's own is looked for.
    pub saves_dir: Option<PathBuf>,
    /// Whether to look for the game's saves folder when none is given.
    pub detect: bool,
    /// A slot to open straight away.
    pub open: Option<PathBuf>,
    /// Where backups go. Without one, the app's own data folder.
    pub backups_dir: Option<PathBuf>,
    /// The game's folder, for names. Without one, it is looked for if `detect` is set.
    pub game_dir: Option<PathBuf>,
    /// The current time in seconds since 1970, fixed. For tests; normally the clock is read.
    pub now: Option<i64>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tab {
    Overview,
    Nahobino,
    Demons,
    Items,
    Essences,
    Compendium,
    Miracles,
    Backups,
    Info,
}

impl Tab {
    pub const ALL: [Tab; 9] = [
        Tab::Overview,
        Tab::Nahobino,
        Tab::Demons,
        Tab::Items,
        Tab::Essences,
        Tab::Compendium,
        Tab::Miracles,
        Tab::Backups,
        Tab::Info,
    ];

    /// The tab a field is edited on.
    pub fn of(field: Field) -> Tab {
        match field {
            Field::Item(_) => Tab::Items,
            Field::Essence(_) => Tab::Essences,
            Field::Miracle(_) => Tab::Miracles,
            Field::Register(_) => Tab::Demons,
            Field::DemonStat(..) => Tab::Demons,
            Field::Skill(SkillHolder::Nahobino, _) => Tab::Nahobino,
            Field::Skill(SkillHolder::Compendium(_), _)
            | Field::CompendiumStat(..)
            | Field::NewEntry(_) => Tab::Compendium,
            Field::Skill(..) => Tab::Demons,
            f if f.is_stat() => Tab::Nahobino,
            _ => Tab::Overview,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Tab::Overview => "Overview",
            Tab::Nahobino => "Nahobino",
            Tab::Demons => "Demons",
            Tab::Items => "Items",
            Tab::Essences => "Essences",
            Tab::Miracles => "Miracles",
            Tab::Compendium => "Compendium",
            Tab::Backups => "Backups",
            Tab::Info => "Save info",
        }
    }
}

/// What a folder is being asked for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FolderFor {
    /// The folder the saves are in.
    Saves,
    /// The folder the game is installed in.
    Game,
}

/// A folder's path as someone typed or pasted it: without the quotes a file manager's "copy
/// path" puts around it or a `file://` in front, and with `~` as their home folder.
pub fn typed_path(text: &str, home: Option<&Path>) -> PathBuf {
    let mut text = text.trim();
    for quote in ['"', '\''] {
        if let Some(inner) = text.strip_prefix(quote).and_then(|t| t.strip_suffix(quote)) {
            text = inner.trim();
        }
    }
    let text = text.strip_prefix("file://").unwrap_or(text);
    match (text.strip_prefix('~'), home) {
        (Some(rest), Some(home)) if rest.is_empty() || rest.starts_with(['/', '\\']) => {
            home.join(rest.trim_start_matches(['/', '\\']))
        }
        _ => PathBuf::from(text),
    }
}

/// Something a person did, to be applied once the frame is drawn.
#[derive(Clone, Debug, PartialEq)]
pub enum Action {
    /// Open the slot in this file.
    Open(PathBuf),
    /// Go back to the slot browser.
    Back,
    Refresh,
    PickFolder,
    SetFolder(PathBuf),
    /// Ask for the saves folder's path as text.
    AskFolderPath(FolderFor),
    UseFolderPath(FolderFor, String),
    /// Ask where the game is, for names.
    PickGameFolder,
    /// Show this Steam user's slots.
    SelectUser(usize),
    Tab(Tab),
    Set(Field, u64),
    Revert(Field),
    RevertAll,
    /// Choose a skill for a holder: to replace the one in a slot, or (`None`) to add.
    AskSkill(SkillHolder, Option<usize>),
    /// Give a holder this skill, in place of the one in a slot or (`None`) added.
    SetSkill(SkillHolder, Option<usize>, u32),
    RemoveSkill(SkillHolder, usize),
    RevertSkills(SkillHolder),
    /// Put an essence in the inventory (`true`) or take it out.
    HoldEssence(usize, bool),
    /// Set a miracle's state, with its prerequisites kept whole.
    SetMiracle(u16, u8),
    /// Register the demon in this stock slot, with this ID, in the Compendium, or not.
    Register(usize, u16, bool),
    /// Open the dialog for choosing a demon never had to register in the Compendium.
    AskNewDemon,
    /// Register a demon never had in the Compendium, at its base level, or not.
    AddEntry(u16, bool),
    Undo,
    Redo,
    ToggleChanges,
    /// Ask before writing the changes over the slot.
    AskWrite,
    Write,
    /// Ask before putting this backup back over the slot.
    AskRestore(PathBuf),
    Restore(PathBuf),
    /// Drop the changes and carry on with what was asked.
    Discard,
    CloseDialog,
    Reveal(PathBuf),
}

pub struct EditorApp {
    platform: Box<dyn Platform>,
    fixed_now: Option<i64>,
    backups_dir: PathBuf,
    browser: BrowserState,
    session: Option<Session>,
    tab: Tab,
    show_changes: bool,
    /// Whether the window is too narrow to keep the Changes panel beside the content.
    narrow: bool,
    dialog: Option<Dialog>,
    toasts: Toasts,
    /// Set once the person has agreed to close with changes unwritten.
    allow_close: bool,
    /// The game's own files, for names and limits.
    game: game::GameFiles,
}

impl EditorApp {
    pub fn new(ctx: &Context, platform: Box<dyn Platform>, options: Options) -> EditorApp {
        theme::apply(ctx);
        let (roots, detected) = match options.saves_dir {
            Some(dir) => (vec![dir], false),
            None if options.detect => (crate::slots::default_roots(), true),
            None => (Vec::new(), false),
        };
        let game_dir = match options.game_dir {
            Some(dir) => Some(dir),
            None if options.detect => crate::gamedata::detect(),
            None => None,
        };
        let mut app = EditorApp {
            platform,
            fixed_now: options.now,
            backups_dir: options
                .backups_dir
                .unwrap_or_else(crate::write::default_backups_dir),
            browser: BrowserState::new(roots, detected),
            session: None,
            tab: Tab::Overview,
            show_changes: true,
            narrow: false,
            dialog: None,
            toasts: Toasts::default(),
            allow_close: false,
            game: match game_dir {
                Some(dir) => game::GameFiles::start(dir),
                None => game::GameFiles::Missing,
            },
        };
        if let Some(path) = options.open {
            app.open_path(&path);
        }
        app
    }

    fn now(&self) -> i64 {
        self.fixed_now.unwrap_or_else(crate::time::now)
    }

    /// The slot that is open, if one is.
    pub fn session(&self) -> Option<&Session> {
        self.session.as_ref()
    }

    pub fn browser(&self) -> &BrowserState {
        &self.browser
    }

    pub fn tab(&self) -> Tab {
        self.tab
    }

    pub fn backups_dir(&self) -> &Path {
        &self.backups_dir
    }

    /// The dialog that is up, if one is.
    pub fn dialog(&self) -> Option<&Dialog> {
        self.dialog.as_ref()
    }

    /// The notices showing, oldest first.
    pub fn notices(&self) -> Vec<&str> {
        self.toasts.texts()
    }

    /// Whether the window may close: nothing is unwritten, or the person said to go ahead.
    pub fn may_close(&self) -> bool {
        self.allow_close || !self.is_dirty()
    }

    fn is_dirty(&self) -> bool {
        self.session.as_ref().is_some_and(Session::is_dirty)
    }

    /// Whether anything is still loading in the background. Tests wait for this.
    pub fn is_settled(&self) -> bool {
        !self.game.is_loading()
    }

    /// Draws one frame and applies what the person did in it.
    pub fn update(&mut self, ctx: &Context) {
        if let Some(data) = self.game.poll() {
            if let Some(session) = &mut self.session {
                session.set_game(data);
            }
        }
        if self.game.is_loading() {
            // Keep looking until the names arrive.
            ctx.request_repaint_after(std::time::Duration::from_millis(100));
        }
        let mut actions = Vec::new();
        self.handle_close_request(ctx);
        if self.dialog.is_none() {
            self.handle_dropped_files(ctx, &mut actions);
            self.handle_shortcuts(ctx, &mut actions);
        }
        let modal = self.dialog.is_some();
        let hovering = ctx.input(|i| !i.raw.hovered_files.is_empty());
        let narrow = ctx.screen_rect().width() < NARROW_WINDOW;
        if narrow != self.narrow {
            self.narrow = narrow;
            self.show_changes = !narrow;
        }

        self.header(ctx, modal, &mut actions);
        if self.session.is_some() {
            self.sidebar(ctx, modal, &mut actions);
            if self.show_changes {
                self.changes_panel(ctx, modal, &mut actions);
            }
        }
        self.content(ctx, modal, hovering, &mut actions);
        if let Some(dialog) = &mut self.dialog {
            dialogs::show(ctx, dialog, self.session.as_ref(), &mut actions);
        }
        self.toasts.show(ctx, &mut actions);

        let time = ctx.input(|i| i.time);
        for action in actions {
            self.apply(ctx, action, time);
        }
    }

    fn handle_close_request(&mut self, ctx: &Context) {
        if !ctx.input(|i| i.viewport().close_requested()) || self.may_close() {
            return;
        }
        ctx.send_viewport_cmd(ViewportCommand::CancelClose);
        if self.dialog.is_none() {
            self.dialog = Some(Dialog::Unwritten { then: After::Close });
        }
    }

    fn handle_dropped_files(&mut self, ctx: &Context, actions: &mut Vec<Action>) {
        let dropped = ctx.input(|i| i.raw.dropped_files.clone());
        if let Some(path) = dropped.into_iter().find_map(|f| f.path) {
            actions.push(Action::SetFolder(path));
        }
    }

    fn handle_shortcuts(&mut self, ctx: &Context, actions: &mut Vec<Action>) {
        if self.session.is_none() {
            return;
        }
        let pressed = |modifiers: Modifiers, key: Key| {
            ctx.input_mut(|i| i.consume_shortcut(&KeyboardShortcut::new(modifiers, key)))
        };
        let shift = Modifiers::COMMAND | Modifiers::SHIFT;
        // The longer shortcut first, or Ctrl+Shift+Z would be taken as Ctrl+Z.
        if pressed(shift, Key::Z) || pressed(Modifiers::COMMAND, Key::Y) {
            actions.push(Action::Redo);
        } else if pressed(Modifiers::COMMAND, Key::Z) {
            actions.push(Action::Undo);
        }
        if pressed(Modifiers::COMMAND, Key::S) {
            actions.push(Action::AskWrite);
        }
    }

    fn header(&mut self, ctx: &Context, modal: bool, actions: &mut Vec<Action>) {
        egui::TopBottomPanel::top("header")
            .exact_height(theme::HEADER_HEIGHT)
            .frame(
                Frame::none()
                    .fill(theme::BG_HEADER)
                    .inner_margin(Margin::symmetric(20.0, 0.0)),
            )
            .show_separator_line(false)
            .show(ctx, |ui| {
                let rect = ui.max_rect();
                ui.painter().hline(
                    rect.left() - 20.0..=rect.right() + 20.0,
                    rect.bottom(),
                    theme::stroke(1.0, theme::LINE),
                );
                ui.add_enabled_ui(!modal, |ui| {
                    ui.horizontal_centered(|ui| {
                        logo(ui);
                        let Some(session) = &self.session else {
                            return;
                        };
                        ui.add_space(18.0);
                        if widgets::button(ui, "⬅  All slots", Kind::Quiet).clicked() {
                            actions.push(Action::Back);
                        }
                        ui.add_space(4.0);
                        ui.vertical(|ui| {
                            ui.spacing_mut().item_spacing.y = 0.0;
                            ui.add_space(13.0);
                            ui.set_max_width(380.0);
                            let s = session.summary();
                            let slot = browser::slot_name(session.slot(), session.slot_number());
                            widgets::clipped(
                                ui,
                                &format!("{slot} · {}", s.name),
                                theme::semibold(15.0),
                                theme::TEXT,
                            );
                            widgets::clipped(
                                ui,
                                &format!("Lv {} · {} · {}", s.level, s.canon, s.difficulty),
                                theme::body(12.5),
                                theme::MUTED,
                            );
                        });
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            // The way out is in the Changes panel; when that is hidden it
                            // is here.
                            if !self.show_changes
                                && widgets::button(ui, "Write…", Kind::Primary).clicked()
                            {
                                actions.push(Action::AskWrite);
                            }
                            let count = changes::entries(session).len();
                            let label = match count {
                                0 => "Changes".to_owned(),
                                n => format!("Changes  {n}"),
                            };
                            let kind = match self.show_changes {
                                true => Kind::Secondary,
                                false => Kind::Quiet,
                            };
                            if widgets::button(ui, &label, kind).clicked() {
                                actions.push(Action::ToggleChanges);
                            }
                            ui.add_enabled_ui(session.can_redo(), |ui| {
                                if widgets::button(ui, "Redo", Kind::Quiet).clicked() {
                                    actions.push(Action::Redo);
                                }
                            });
                            ui.add_enabled_ui(session.can_undo(), |ui| {
                                if widgets::button(ui, "Undo", Kind::Quiet).clicked() {
                                    actions.push(Action::Undo);
                                }
                            });
                        });
                    });
                });
            });
    }

    fn sidebar(&mut self, ctx: &Context, modal: bool, actions: &mut Vec<Action>) {
        let Some(session) = &self.session else {
            return;
        };
        egui::SidePanel::left("sidebar")
            .exact_width(theme::SIDEBAR_WIDTH)
            .resizable(false)
            .frame(
                Frame::none()
                    .fill(theme::BG_SIDEBAR)
                    .inner_margin(Margin::symmetric(0.0, 14.0)),
            )
            .show_separator_line(false)
            .show(ctx, |ui| {
                ui.add_enabled_ui(!modal, |ui| {
                    ui.spacing_mut().item_spacing.y = 2.0;
                    let changes = session.changes();
                    for tab in Tab::ALL {
                        let count = changes.iter().filter(|c| Tab::of(c.field) == tab).count();
                        if tab_button(ui, tab.label(), self.tab == tab, count).clicked() {
                            actions.push(Action::Tab(tab));
                        }
                    }
                    Frame::none()
                        .inner_margin(Margin::symmetric(14.0, 0.0))
                        .show(ui, |ui| {
                            ui.spacing_mut().item_spacing.y = 6.0;
                            ui.add_space(16.0);
                            slot_card(ui, session);
                            ui.add_space(6.0);
                            let n = changes::entries(session).len();
                            if n > 0 {
                                ui.label(
                                    egui::RichText::new(format!(
                                        "NEW  {n} change{} not written",
                                        if n == 1 { "" } else { "s" }
                                    ))
                                    .font(theme::bold(13.0))
                                    .italics()
                                    .color(theme::CHANGED),
                                );
                            }
                            ui.add(
                                egui::Label::new(
                                    egui::RichText::new(
                                        "Writing replaces the slot, after backing it up. Close \
                                         the game first.",
                                    )
                                    .font(theme::body(12.5))
                                    .color(theme::MUTED),
                                )
                                .wrap(),
                            );
                            ui.with_layout(Layout::bottom_up(Align::Min), |ui| {
                                ui.label(
                                    egui::RichText::new(concat!("v", env!("CARGO_PKG_VERSION")))
                                        .font(theme::body(12.0))
                                        .color(theme::MUTED),
                                );
                            });
                        });
                });
            });
    }

    fn changes_panel(&mut self, ctx: &Context, modal: bool, actions: &mut Vec<Action>) {
        let Some(session) = &self.session else {
            return;
        };
        egui::SidePanel::right("changes")
            .exact_width(theme::CHANGES_WIDTH)
            .resizable(false)
            .frame(
                Frame::none()
                    .fill(theme::BG_HEADER)
                    .inner_margin(Margin::same(16.0)),
            )
            .show_separator_line(false)
            .show(ctx, |ui| {
                let rect = ui.max_rect();
                ui.painter().vline(
                    rect.left() - 16.0,
                    rect.top() - 16.0..=rect.bottom() + 16.0,
                    theme::stroke(1.0, theme::LINE),
                );
                ui.add_enabled_ui(!modal, |ui| changes::show(ui, session, actions));
            });
    }

    fn content(&mut self, ctx: &Context, modal: bool, hovering: bool, actions: &mut Vec<Action>) {
        let now = self.now();
        egui::CentralPanel::default()
            .frame(Frame::none().fill(theme::BG))
            .show(ctx, |ui| {
                ui.add_enabled_ui(!modal, |ui| match &self.session {
                    None => browser::show(ui, &self.browser, hovering, actions),
                    Some(session) => {
                        // Each tab keeps its own place.
                        egui::ScrollArea::vertical()
                            .id_salt(self.tab.label())
                            .auto_shrink([false, false])
                            .show(ui, |ui| {
                                Frame::none()
                                    .inner_margin(Margin {
                                        left: 28.0,
                                        right: 28.0,
                                        top: 22.0,
                                        bottom: 28.0,
                                    })
                                    .show(ui, |ui| match self.tab {
                                        Tab::Overview => overview::show(ui, session, actions),
                                        Tab::Nahobino => nahobino::show(ui, session, actions),
                                        Tab::Demons => {
                                            game::notice(ui, &self.game, actions);
                                            demons::show(ui, session, actions)
                                        }
                                        Tab::Items => {
                                            game::notice(ui, &self.game, actions);
                                            items::show(ui, session, actions)
                                        }
                                        Tab::Essences => {
                                            game::notice(ui, &self.game, actions);
                                            essences::show(ui, session, actions)
                                        }
                                        Tab::Miracles => {
                                            game::notice(ui, &self.game, actions);
                                            miracles::show(ui, session, actions)
                                        }
                                        Tab::Compendium => {
                                            game::notice(ui, &self.game, actions);
                                            compendium::show(ui, session, actions)
                                        }
                                        Tab::Backups => backups::show(
                                            ui,
                                            session,
                                            &self.backups_dir,
                                            now,
                                            actions,
                                        ),
                                        Tab::Info => info::show(ui, session),
                                    });
                            });
                    }
                });
            });
    }

    /// Opens a slot, or shows a folder of them.
    fn open_path(&mut self, path: &Path) {
        if path.is_dir() {
            self.browser.set_dir(path.to_owned());
        } else {
            self.open_slot(path);
        }
    }

    fn open_slot(&mut self, path: &Path) {
        match Session::open(path) {
            Ok(mut session) => {
                if let Some(data) = self.game.data() {
                    session.set_game(data);
                }
                self.session = Some(session);
                self.tab = Tab::Overview;
                self.dialog = None;
            }
            Err(error) => {
                let name = path
                    .file_name()
                    .map(|n| n.to_string_lossy().into_owned())
                    .unwrap_or_default();
                self.dialog = Some(Dialog::Problem {
                    title: format!("{name} can't be opened"),
                    detail: format!("{error:#}"),
                });
            }
        }
    }

    /// Does what was put off while the person decided about unwritten changes.
    fn carry_on(&mut self, ctx: &Context, then: After) {
        match then {
            After::Back => {
                self.session = None;
                self.browser.scan();
            }
            After::Open(path) => {
                self.session = None;
                self.open_slot(&path);
            }
            After::Close => {
                self.allow_close = true;
                ctx.send_viewport_cmd(ViewportCommand::Close);
            }
        }
    }

    /// Leaves the open slot for `then`, asking first if there are unwritten changes.
    fn leave(&mut self, ctx: &Context, then: After) {
        if self.is_dirty() {
            self.dialog = Some(Dialog::Unwritten { then });
        } else {
            self.carry_on(ctx, then);
        }
    }

    fn apply(&mut self, ctx: &Context, action: Action, time: f64) {
        match action {
            Action::Open(path) => {
                if self.session.is_some() {
                    self.leave(ctx, After::Open(path));
                } else {
                    self.open_slot(&path);
                }
            }
            Action::Back => self.leave(ctx, After::Back),
            Action::Refresh => self.browser.scan(),
            Action::PickFolder => {
                let start = self.browser.roots.first().cloned();
                if let Some(dir) = self
                    .platform
                    .pick_folder("Choose your saves folder", start.as_deref())
                {
                    self.apply(ctx, Action::SetFolder(dir), time);
                }
            }
            Action::SetFolder(path) => {
                if path.is_dir() {
                    if self.session.is_none() {
                        self.browser.set_dir(path);
                    }
                } else {
                    self.apply(ctx, Action::Open(path), time);
                }
            }
            Action::AskFolderPath(what) => {
                let path = match what {
                    FolderFor::Saves => self.browser.roots.first().cloned(),
                    FolderFor::Game => None,
                }
                .map(|d| d.display().to_string())
                .unwrap_or_default();
                ctx.data_mut(|d| d.remove::<bool>(egui::Id::new(dialogs::FOLDER_PATH_FOCUSED)));
                self.dialog = Some(Dialog::FolderPath {
                    what,
                    path,
                    error: None,
                });
            }
            Action::UseFolderPath(what, text) => {
                let var = |name: &str| std::env::var_os(name).map(PathBuf::from);
                let home = var("HOME").or_else(|| var("USERPROFILE"));
                let path = typed_path(&text, home.as_deref());
                let problem = match what {
                    _ if !path.exists() => Some("There is nothing at that path."),
                    FolderFor::Saves => {
                        self.dialog = None;
                        self.apply(ctx, Action::SetFolder(path), time);
                        None
                    }
                    FolderFor::Game => match crate::gamedata::paks_dir(&path) {
                        Some(paks) => {
                            self.dialog = None;
                            self.game = game::GameFiles::start(paks);
                            None
                        }
                        None => Some(
                            "That folder doesn't hold the game's files. Give the SMT5V folder \
                             in your Steam library.",
                        ),
                    },
                };
                if let (Some(problem), Some(Dialog::FolderPath { error, .. })) =
                    (problem, &mut self.dialog)
                {
                    *error = Some(problem.to_owned());
                }
            }
            Action::PickGameFolder => {
                let picked = self
                    .platform
                    .pick_folder("Choose the game's folder (SMT5V)", None);
                if let Some(picked) = picked {
                    match crate::gamedata::paks_dir(&picked) {
                        Some(paks) => self.game = game::GameFiles::start(paks),
                        None => self.toasts.push(Toast::new(
                            "That folder doesn't hold the game's files. Choose the SMT5V \
                             folder in your Steam library.",
                            Tone::Problem,
                        )),
                    }
                }
            }
            Action::SelectUser(i) => self.browser.selected = i,
            Action::Tab(tab) => self.tab = tab,
            Action::Set(field, value) => {
                if let Some(session) = &mut self.session {
                    session.set(field, value, time);
                }
            }
            Action::Revert(field) => {
                if let Some(session) = &mut self.session {
                    session.revert(field, time);
                }
            }
            Action::RevertAll => {
                if let Some(session) = &mut self.session {
                    session.revert_all(time);
                }
            }
            Action::AskSkill(holder, slot) => {
                ctx.data_mut(|d| d.remove::<bool>(egui::Id::new(dialogs::SKILL_SEARCH_FOCUSED)));
                self.dialog = Some(Dialog::Skill {
                    holder,
                    slot,
                    query: String::new(),
                });
            }
            Action::SetSkill(holder, slot, id) => {
                self.dialog = None;
                if let Some(session) = &mut self.session {
                    match slot {
                        Some(i) => session.replace_skill(holder, i, id, time),
                        None => session.add_skill(holder, id, time),
                    }
                }
            }
            Action::RemoveSkill(holder, i) => {
                if let Some(session) = &mut self.session {
                    session.remove_skill(holder, i, time);
                }
            }
            Action::Register(slot, id, register) => {
                if let Some(session) = &mut self.session {
                    session.set_registering(slot, id, register, time);
                }
            }
            Action::AskNewDemon => {
                ctx.data_mut(|d| d.remove::<bool>(egui::Id::new(dialogs::SKILL_SEARCH_FOCUSED)));
                self.dialog = Some(Dialog::NewDemon {
                    query: String::new(),
                });
            }
            Action::AddEntry(id, add) => {
                if add {
                    self.dialog = None;
                }
                if let Some(session) = &mut self.session {
                    session.set_adding(id, add, time);
                }
                // Show the demon just chosen.
                if add {
                    ctx.data_mut(|d| d.insert_temp(egui::Id::new(compendium::CHOSEN), id));
                }
            }
            Action::SetMiracle(id, state) => {
                if let Some(session) = &mut self.session {
                    session.set_miracle(id, state, time);
                }
            }
            Action::HoldEssence(id, held) => {
                if let Some(session) = &mut self.session {
                    session.set_essence_held(id, held, time);
                }
            }
            Action::RevertSkills(holder) => {
                if let Some(session) = &mut self.session {
                    session.revert_skills(holder, time);
                }
            }
            Action::Undo => {
                if let Some(session) = &mut self.session {
                    session.undo();
                }
            }
            Action::Redo => {
                if let Some(session) = &mut self.session {
                    session.redo();
                }
            }
            Action::ToggleChanges => self.show_changes = !self.show_changes,
            Action::AskWrite => {
                if self.session.as_ref().is_some_and(Session::is_dirty) {
                    let then = match self.dialog.take() {
                        Some(Dialog::Unwritten { then }) => Some(then),
                        _ => None,
                    };
                    self.dialog = Some(Dialog::ConfirmWrite { then, error: None });
                }
            }
            Action::Write => self.write(ctx),
            Action::AskRestore(backup) => self.dialog = Some(Dialog::ConfirmRestore { backup }),
            Action::Restore(backup) => self.restore(&backup),
            Action::Discard => {
                if let Some(Dialog::Unwritten { then }) = self.dialog.take() {
                    self.carry_on(ctx, then);
                }
            }
            Action::CloseDialog => self.dialog = None,
            Action::Reveal(path) => self.platform.reveal(&path),
        }
    }

    fn write(&mut self, ctx: &Context) {
        let (Some(session), Some(Dialog::ConfirmWrite { then, .. })) =
            (&mut self.session, self.dialog.take())
        else {
            return;
        };
        let slot = browser::slot_name(session.slot(), session.slot_number());
        match session.write(&self.backups_dir) {
            Ok(backup) => {
                let folder = backup.parent().map(Path::to_path_buf).unwrap_or(backup);
                self.toasts.push(
                    Toast::new(
                        format!("Written to {slot}. Its old save is backed up."),
                        Tone::Success,
                    )
                    .with_action("Show backups", Action::Reveal(folder)),
                );
                if let Some(then) = then {
                    self.carry_on(ctx, then);
                }
            }
            Err(error) => {
                self.dialog = Some(Dialog::ConfirmWrite {
                    then,
                    error: Some(format!("{error:#}")),
                });
            }
        }
    }

    fn restore(&mut self, backup: &Path) {
        self.dialog = None;
        let Some(session) = &mut self.session else {
            return;
        };
        let slot = browser::slot_name(session.slot(), session.slot_number());
        match session.restore(backup, &self.backups_dir) {
            Ok(_) => self.toasts.push(Toast::new(
                format!("{slot} restored. What it held is backed up too."),
                Tone::Success,
            )),
            Err(error) => {
                self.dialog = Some(Dialog::Problem {
                    title: "The backup wasn't restored".to_owned(),
                    detail: format!("{error:#}"),
                })
            }
        }
    }
}

fn logo(ui: &mut Ui) {
    ui.vertical(|ui| {
        ui.spacing_mut().item_spacing.y = 0.0;
        ui.add_space(9.0);
        ui.label(
            egui::RichText::new("AOGAMI")
                .font(theme::bold(24.0))
                .italics()
                .color(theme::TEXT)
                .extra_letter_spacing(1.5),
        );
        ui.label(
            egui::RichText::new("SAVE EDITOR")
                .font(theme::bold(10.5))
                .color(theme::ACCENT)
                .extra_letter_spacing(2.6),
        );
    });
}

/// A tab in the side panel. The selected one is a black band across the panel, as the
/// game's menu marks its choice.
fn tab_button(ui: &mut Ui, label: &str, selected: bool, count: usize) -> egui::Response {
    let (rect, response) =
        ui.allocate_exact_size(Vec2::new(ui.available_width(), 44.0), Sense::click());
    if ui.is_rect_visible(rect) {
        let hot = ui.is_enabled() && response.hovered();
        if selected {
            ui.painter().rect_filled(rect, Rounding::ZERO, theme::BAND);
        } else if hot {
            ui.painter()
                .rect_filled(rect, Rounding::ZERO, theme::WIDGET_HOVER);
        }
        let color = if selected || hot {
            theme::TEXT
        } else {
            theme::TEXT_SOFT
        };
        let font = if selected {
            theme::bold(20.0)
        } else {
            theme::semibold(19.0)
        };
        ui.painter().text(
            Pos2::new(rect.left() + 66.0, rect.center().y),
            Align2::LEFT_CENTER,
            label,
            font,
            color,
        );
        if count > 0 {
            // The game's own mark for something new, before the name.
            ui.painter().text(
                Pos2::new(rect.left() + 16.0, rect.center().y),
                Align2::LEFT_CENTER,
                "NEW",
                theme::bold(15.0),
                theme::CHANGED,
            );
        }
    }
    response.on_hover_cursor(CursorIcon::PointingHand)
}

/// The open slot, as its card in the browser but smaller.
fn slot_card(ui: &mut Ui, session: &Session) {
    let s = session.summary();
    widgets::card(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.spacing_mut().item_spacing.y = 2.0;
        ui.label(
            egui::RichText::new(
                browser::slot_name(session.slot(), session.slot_number()).to_uppercase(),
            )
            .font(theme::bold(12.5))
            .color(theme::ACCENT)
            .extra_letter_spacing(1.2),
        );
        widgets::clipped(ui, &s.name, theme::bold(18.0), theme::TEXT);
        widgets::clipped(
            ui,
            &format!("Lv {} · {}", s.level, s.difficulty),
            theme::body(13.0),
            theme::TEXT_SOFT,
        );
        widgets::clipped(ui, s.canon, theme::body(13.0), theme::LAVENDER);
        widgets::clipped(
            ui,
            &crate::time::play_time(s.play_time),
            theme::body(13.0),
            theme::MUTED,
        );
    });
}

#[cfg(test)]
mod path_tests {
    use super::typed_path;
    use std::path::{Path, PathBuf};

    #[test]
    fn reads_a_typed_path() {
        let home = Path::new("/home/deck");
        let typed = |text: &str| typed_path(text, Some(home));
        assert_eq!(typed("  /mnt/games/x \n"), PathBuf::from("/mnt/games/x"));
        assert_eq!(typed("\"/mnt/My Games\""), PathBuf::from("/mnt/My Games"));
        assert_eq!(typed("file:///mnt/games"), PathBuf::from("/mnt/games"));
        assert_eq!(typed("~/saves"), PathBuf::from("/home/deck/saves"));
        assert_eq!(typed("~other/x"), PathBuf::from("~other/x"));
    }
}
