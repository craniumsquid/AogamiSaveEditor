//! Drives the real interface without a window: feeds it input, runs frames, finds what it
//! drew, and saves pictures of it.
#![allow(dead_code)]

pub mod raster;

use aogami::sample::{self, Spec};
use aogami::ui::{theme, EditorApp, Options, Platform};
use eframe::egui::{
    self, Context, DroppedFile, Event, FullOutput, Key, Modifiers, PointerButton, Pos2, RawInput,
    Rect, Shape, Vec2, ViewportEvent, ViewportId,
};
use raster::Renderer;
use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::rc::Rc;

/// A time shortly after the newest sample save was made.
pub const NOW: i64 = 1_794_600_000;
/// The Steam account the sample saves belong to.
pub const USER: &str = "12345678";

/// What the app asked of the system, for tests to look at.
#[derive(Default)]
pub struct PlatformLog {
    /// The folder to answer the next "choose a folder" with.
    pub folder_to_pick: Option<PathBuf>,
    pub revealed: Vec<PathBuf>,
}

pub struct TestPlatform(pub Rc<RefCell<PlatformLog>>);

impl Platform for TestPlatform {
    fn pick_folder(&self, _title: &str, _start: Option<&Path>) -> Option<PathBuf> {
        self.0.borrow_mut().folder_to_pick.take()
    }
    fn reveal(&self, path: &Path) {
        self.0.borrow_mut().revealed.push(path.to_owned());
    }
}

pub struct Harness {
    pub ctx: Context,
    pub app: EditorApp,
    pub platform: Rc<RefCell<PlatformLog>>,
    renderer: Renderer,
    size: Vec2,
    time: f64,
    events: Vec<Event>,
    dropped: Vec<DroppedFile>,
    close_requested: bool,
    shapes: Vec<egui::epaint::ClippedShape>,
    pixels_per_point: f32,
    scale: f32,
    pub commands: Vec<egui::ViewportCommand>,
}

impl Harness {
    /// The app showing `saves_dir`, keeping backups in `backups_dir`.
    pub fn new(saves_dir: Option<PathBuf>, backups_dir: PathBuf, size: [f32; 2]) -> Harness {
        Harness::with_game(saves_dir, backups_dir, None, size)
    }

    /// With the game's folder, for names.
    pub fn with_game(
        saves_dir: Option<PathBuf>,
        backups_dir: PathBuf,
        game_dir: Option<PathBuf>,
        size: [f32; 2],
    ) -> Harness {
        let ctx = Context::default();
        let platform = Rc::new(RefCell::new(PlatformLog::default()));
        let app = EditorApp::new(
            &ctx,
            Box::new(TestPlatform(platform.clone())),
            Options {
                saves_dir,
                detect: false,
                open: None,
                backups_dir: Some(backups_dir),
                game_dir,
                now: Some(NOW),
            },
        );
        let mut harness = Harness {
            ctx,
            app,
            platform,
            renderer: Renderer::default(),
            size: size.into(),
            time: 0.0,
            events: Vec::new(),
            dropped: Vec::new(),
            close_requested: false,
            shapes: Vec::new(),
            pixels_per_point: 1.0,
            scale: 1.0,
            commands: Vec::new(),
        };
        harness.settle();
        harness
    }

    /// Runs one frame with the input queued so far.
    pub fn frame(&mut self) {
        let mut raw = RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, self.size)),
            time: Some(self.time),
            predicted_dt: 1.0 / 60.0,
            focused: true,
            events: std::mem::take(&mut self.events),
            dropped_files: std::mem::take(&mut self.dropped),
            ..RawInput::default()
        };
        let viewport = raw.viewports.entry(ViewportId::ROOT).or_default();
        viewport.native_pixels_per_point = Some(self.scale);
        if std::mem::take(&mut self.close_requested) {
            viewport.events.push(ViewportEvent::Close);
        }
        let app = &mut self.app;
        let FullOutput {
            shapes,
            textures_delta,
            pixels_per_point,
            viewport_output,
            ..
        } = self.ctx.run(raw, |ctx| app.update(ctx));
        self.renderer.update(&textures_delta);
        self.shapes = shapes;
        self.pixels_per_point = pixels_per_point;
        self.commands = viewport_output
            .get(&ViewportId::ROOT)
            .map(|v| v.commands.clone())
            .unwrap_or_default();
        self.time += 1.0 / 60.0;
    }

    /// Runs frames until nothing is loading and the layout has stopped moving.
    pub fn settle(&mut self) {
        for _ in 0..3 {
            self.frame();
        }
        let started = std::time::Instant::now();
        while !self.app.is_settled() && started.elapsed().as_secs() < 20 {
            std::thread::sleep(std::time::Duration::from_millis(5));
            self.frame();
        }
        for _ in 0..3 {
            self.frame();
        }
    }

    /// Lets `seconds` pass without input.
    pub fn wait(&mut self, seconds: f64) {
        self.time += seconds;
        self.settle();
    }

    fn texts(&self) -> Vec<(String, Rect)> {
        fn collect(shape: &Shape, out: &mut Vec<(String, Rect)>) {
            match shape {
                Shape::Text(text) => {
                    let rect = Rect::from_min_size(text.pos, text.galley.size());
                    out.push((text.galley.text().to_owned(), rect));
                }
                Shape::Vec(shapes) => shapes.iter().for_each(|s| collect(s, out)),
                _ => {}
            }
        }
        let mut out = Vec::new();
        for clipped in &self.shapes {
            let before = out.len();
            collect(&clipped.shape, &mut out);
            // Text outside its clip rectangle is not on the screen.
            let clip = clipped.clip_rect;
            let mut kept = out.split_off(before);
            kept.retain(|(_, rect)| clip.intersects(*rect));
            out.extend(kept);
        }
        out
    }

    /// Whether `text` is drawn anywhere, as a whole piece of text or part of one.
    pub fn sees(&self, text: &str) -> bool {
        self.texts().iter().any(|(t, _)| t.contains(text))
    }

    /// Where every piece of text exactly equal to `text` is, top to bottom.
    pub fn find_all(&self, text: &str) -> Vec<Rect> {
        let mut found: Vec<Rect> = self
            .texts()
            .into_iter()
            .filter(|(t, _)| t == text)
            .map(|(_, rect)| rect)
            .collect();
        found.sort_by(|a, b| {
            (a.top(), a.left())
                .partial_cmp(&(b.top(), b.left()))
                .unwrap_or(std::cmp::Ordering::Equal)
        });
        found
    }

    pub fn find(&self, text: &str) -> Rect {
        *self.find_all(text).first().unwrap_or_else(|| {
            let mut seen: Vec<String> = self.texts().into_iter().map(|(t, _)| t).collect();
            seen.dedup();
            panic!("{text:?} is not on the screen. What is: {seen:?}")
        })
    }

    pub fn click_at(&mut self, pos: Pos2) {
        self.events.push(Event::PointerMoved(pos));
        self.frame();
        self.events.push(Event::PointerButton {
            pos,
            button: PointerButton::Primary,
            pressed: true,
            modifiers: Modifiers::NONE,
        });
        self.frame();
        self.events.push(Event::PointerButton {
            pos,
            button: PointerButton::Primary,
            pressed: false,
            modifiers: Modifiers::NONE,
        });
        self.settle();
    }

    /// Clicks the first piece of text equal to `text`.
    pub fn click(&mut self, text: &str) {
        let at = self.find(text).center();
        self.click_at(at);
    }

    /// Clicks the `n`-th piece of text equal to `text`, counting from the top.
    pub fn click_nth(&mut self, text: &str, n: usize) {
        let found = self.find_all(text);
        let rect = found
            .get(n)
            .unwrap_or_else(|| panic!("only {} {text:?} on the screen", found.len()));
        self.click_at(rect.center());
    }

    /// Turns the mouse wheel over `pos` by `points` (negative scrolls down).
    pub fn scroll(&mut self, pos: Pos2, points: f32) {
        self.events.push(Event::PointerMoved(pos));
        self.frame();
        self.events.push(Event::MouseWheel {
            unit: egui::MouseWheelUnit::Point,
            delta: Vec2::new(0.0, points),
            modifiers: Modifiers::NONE,
        });
        self.settle();
    }

    pub fn press(&mut self, key: Key, modifiers: Modifiers) {
        for pressed in [true, false] {
            self.events.push(Event::Key {
                key,
                physical_key: None,
                pressed,
                repeat: false,
                modifiers,
            });
        }
        self.settle();
    }

    pub fn type_text(&mut self, text: &str) {
        self.events.push(Event::Text(text.to_owned()));
        self.settle();
    }

    pub fn drop_file(&mut self, path: &Path) {
        self.dropped.push(DroppedFile {
            path: Some(path.to_owned()),
            ..DroppedFile::default()
        });
        self.settle();
    }

    pub fn request_close(&mut self) {
        self.close_requested = true;
        self.settle();
    }

    pub fn resize(&mut self, size: [f32; 2]) {
        self.size = size.into();
        self.settle();
    }

    /// Draws at `scale` screen pixels per point from now on: 2 for sharp pictures.
    pub fn set_scale(&mut self, scale: f32) {
        self.scale = scale;
        self.settle();
    }

    /// Saves a picture of the screen as it stands to `target/ui-snapshots/<name>.png`.
    pub fn snapshot(&mut self, name: &str) {
        self.frame();
        let primitives = self
            .ctx
            .tessellate(self.shapes.clone(), self.pixels_per_point);
        let width = (self.size.x * self.pixels_per_point).round() as usize;
        let height = (self.size.y * self.pixels_per_point).round() as usize;
        let background = theme::BG.to_array();
        let pixels = self.renderer.render(
            &primitives,
            width,
            height,
            self.pixels_per_point,
            [background[0], background[1], background[2]],
        );
        let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("target/ui-snapshots");
        std::fs::create_dir_all(&dir).unwrap();
        image::RgbaImage::from_raw(width as u32, height as u32, pixels)
            .expect("the picture has the size it was drawn at")
            .save(dir.join(format!("{name}.png")))
            .unwrap();
    }
}

/// A new, empty folder for one test.
pub fn temp_dir(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("aogami-ui-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// A saves folder like a player's, under `root`: one Steam user with four slots, a
/// Vengeance run among them, and the two settings files.
pub fn sample_saves(root: &Path) -> PathBuf {
    let user = root.join(USER);
    std::fs::create_dir_all(&user).unwrap();
    let slots = [
        (1, "Kei", 4, 360, 1, 2, 31 * 60, NOW - 600),
        (
            7,
            "Kei",
            24,
            9_739,
            1,
            2,
            4 * 3600 + 15 * 60,
            NOW - 86_400 * 3,
        ),
        (
            12,
            "Kei",
            34,
            13_615,
            1,
            2,
            7 * 3600 + 18 * 60,
            NOW - 86_400 * 2,
        ),
        (20, "Shun", 3, 0, 2, 3, 4 * 60, NOW - 3600),
    ];
    for (n, name, level, macca, canon, difficulty, play, saved) in slots {
        let spec = Spec {
            first_name: name.into(),
            last_name: "Amamura".into(),
            level,
            macca,
            glory: 105,
            canon,
            difficulty,
            play_time: play,
            saved,
            ..Spec::default()
        };
        std::fs::write(
            user.join(format!("GameSave{n:02}.sav")),
            sample::game_save(&spec),
        )
        .unwrap();
    }
    std::fs::write(user.join("SysSave.sav"), sample::system_save()).unwrap();
    std::fs::write(user.join("SysSaveLocal.sav"), sample::local_save()).unwrap();
    user
}
