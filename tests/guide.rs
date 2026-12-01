//! The pictures in `docs/HOW-TO-USE.md`, taken by going through the guide's steps on the
//! sample saves and a sample of the game's files. Every run checks the steps still work and
//! saves the pictures to `target/ui-snapshots/`; with `AOGAMI_GUIDE_IMAGES` set, they also
//! replace the ones in `docs/images/guide/`:
//!
//! ```bash
//! AOGAMI_GUIDE_IMAGES=1 cargo test --test guide
//! ```

mod support;

use eframe::egui::{Key, Modifiers};
use std::path::Path;
use support::{sample_saves, temp_dir, Harness};

const WINDOW: [f32; 2] = [1280.0, 800.0];

/// Saves a picture for the guide.
fn picture(ui: &mut Harness, name: &str) {
    let snapshot = format!("guide-{name}");
    ui.snapshot(&snapshot);
    if std::env::var_os("AOGAMI_GUIDE_IMAGES").is_some() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR"));
        let dir = root.join("docs/images/guide");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::copy(
            root.join(format!("target/ui-snapshots/{snapshot}.png")),
            dir.join(format!("{name}.png")),
        )
        .unwrap();
    }
}

#[test]
fn the_guide() {
    let dir = temp_dir("guide");
    sample_saves(&dir.join("saves"));
    let game = aogami::gamedata::build_sample(&dir.join("steam"), &[5]).unwrap();
    let mut ui = Harness::with_game(
        Some(dir.join("saves")),
        dir.join("backups"),
        Some(game),
        WINDOW,
    );
    ui.set_scale(2.0);

    // 1. Choose a slot.
    assert!(ui.sees("Choose a slot"));
    picture(&mut ui, "01-choose-a-slot");

    // 2. The Overview, with Macca raised.
    ui.click("SLOT 07");
    for _ in 0..3 {
        ui.click_nth("+", 0);
    }
    picture(&mut ui, "02-overview");

    // 3. The Nahobino: Strength raised, and a skill to choose.
    ui.click("Nahobino");
    for _ in 0..4 {
        ui.click_nth("+", 2);
    }
    picture(&mut ui, "03-nahobino");
    ui.scroll(eframe::egui::pos2(700.0, 500.0), -700.0);
    ui.click("Add a skill…");
    ui.type_text("skill 1");
    picture(&mut ui, "04-choose-a-skill");
    ui.click_nth("Choose", 0);

    // 4. Demons.
    ui.click("Demons");
    picture(&mut ui, "05-demons");

    // 5. Items: one added.
    ui.click("Items");
    ui.click_at(
        ui.find("Search for an item to add, such as Life Stone")
            .center(),
    );
    ui.type_text("item 7");
    ui.click_nth("Add", 0);
    picture(&mut ui, "06-items");

    // 6. Essences.
    ui.click("Essences");
    picture(&mut ui, "07-essences");

    // 7. The Compendium.
    ui.click("Compendium");
    picture(&mut ui, "08-compendium");

    // 8. Miracles.
    ui.click("Miracles");
    picture(&mut ui, "09-miracles");

    // 9. Undo, and the Changes panel.
    ui.press(Key::Z, Modifiers::COMMAND);
    ui.press(Key::Y, Modifiers::COMMAND);
    ui.click("Overview");
    picture(&mut ui, "10-changes");

    // 10. Writing to the slot.
    ui.click("Write to Slot 07…");
    assert!(ui.sees("Write to Slot 07?"));
    picture(&mut ui, "11-write");
    ui.click("Write to Slot 07");
    assert!(ui.app.notices()[0].starts_with("Written to Slot 07"));

    // 11. Backups.
    ui.click("Backups");
    assert!(ui.sees("Backed up"));
    picture(&mut ui, "12-backups");
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn the_guide_without_the_game() {
    let dir = temp_dir("guide-no-game");
    sample_saves(&dir.join("saves"));
    let mut ui = Harness::new(Some(dir.join("saves")), dir.join("backups"), WINDOW);
    ui.set_scale(2.0);
    ui.click("SLOT 07");
    ui.click("Items");
    assert!(ui.sees("the game wasn't found"));
    picture(&mut ui, "13-game-not-found");

    let mut ui = Harness::new(None, dir.join("backups"), WINDOW);
    ui.set_scale(2.0);
    assert!(ui.sees("The game's saves weren't found"));
    picture(&mut ui, "14-saves-not-found");
    std::fs::remove_dir_all(&dir).unwrap();
}
