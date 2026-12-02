//! Drives the real interface without a window and saves a picture of each screen to
//! `target/ui-snapshots/`. The checks are about behaviour; the pictures are for people.

mod support;

use aogami::game::GameSave;
use aogami::session::Field;
use aogami::ui::Tab;
use eframe::egui::{Key, Modifiers};
use support::{sample_saves, temp_dir, Harness, USER};

const WINDOW: [f32; 2] = [1360.0, 860.0];
const MACCA: Field = Field::Value("macca");
const GLORY: Field = Field::Value("glory");

/// The app showing a sample saves folder, with backups kept beside it.
fn app(tag: &str) -> (std::path::PathBuf, Harness) {
    let dir = temp_dir(tag);
    sample_saves(&dir.join("saves"));
    let ui = Harness::new(Some(dir.join("saves")), dir.join("backups"), WINDOW);
    (dir, ui)
}

fn macca_on_disk(slot: &std::path::Path) -> u64 {
    GameSave::from_file_bytes(&std::fs::read(slot).unwrap())
        .unwrap()
        .int("macca")
}

#[test]
fn browser_lists_the_slots() {
    let (dir, mut ui) = app("browser");
    assert!(ui.sees("Choose a slot"));
    assert!(ui.sees("4 slots in"));
    for slot in ["SLOT 01", "SLOT 07", "SLOT 12", "SLOT 20"] {
        assert!(ui.sees(slot), "{slot}");
    }
    assert!(ui.sees("VENGEANCE"));
    assert!(ui.sees("Lv 24 · Normal · 4h 15m"));
    assert!(ui.sees("Lv 3 · Hard · 0h 04m"));
    // The settings files aren't slots.
    assert!(!ui.sees("SysSave"));
    ui.set_scale(2.0);
    ui.snapshot("01-browser");
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn a_missing_folder_says_where_to_look() {
    let dir = temp_dir("missing");
    let mut ui = Harness::new(None, dir.join("backups"), WINDOW);
    assert!(ui.sees("The game's saves weren't found"));
    // Choosing the folder shows its slots.
    sample_saves(&dir.join("saves"));
    ui.platform.borrow_mut().folder_to_pick = Some(dir.join("saves"));
    ui.click_nth("Choose folder…", 1);
    assert!(ui.sees("SLOT 07"));
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn changes_macca_and_glory_with_undo() {
    let (dir, mut ui) = app("edit");
    ui.click("SLOT 07");
    let session = ui.app.session().expect("clicking a slot opens it");
    assert_eq!(session.value(MACCA), Some(9_739));
    assert!(ui.sees("Overview"));
    assert!(ui.sees("Nothing changed yet."));
    assert!(ui.sees("Canon of Creation"));
    ui.set_scale(2.0);
    ui.snapshot("02-overview");

    // The first + is Macca's, a thousand at a time.
    ui.click_nth("+", 0);
    assert_eq!(ui.app.session().unwrap().value(MACCA), Some(10_739));
    // Max for Glory.
    ui.click_nth("Max", 1);
    assert_eq!(ui.app.session().unwrap().value(GLORY), Some(9_999_999));
    assert_eq!(ui.app.session().unwrap().changes().len(), 2);
    assert!(ui.sees("Write to Slot 07…"));
    assert!(ui.sees("NEW  2 changes not written"));
    ui.snapshot("03-changed");

    // Undo and redo, from the keyboard.
    ui.press(Key::Z, Modifiers::COMMAND);
    assert_eq!(ui.app.session().unwrap().value(GLORY), Some(105));
    ui.press(Key::Y, Modifiers::COMMAND);
    assert_eq!(ui.app.session().unwrap().value(GLORY), Some(9_999_999));
    // Reverting one keeps the other.
    ui.click("Revert all");
    assert!(!ui.app.session().unwrap().is_dirty());
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn writes_to_the_slot_and_restores_the_backup() {
    let (dir, mut ui) = app("write");
    let slot = dir.join("saves").join(USER).join("GameSave07.sav");
    let original = std::fs::read(&slot).unwrap();
    ui.click("SLOT 07");
    ui.click_nth("Max", 0);
    ui.click("Write to Slot 07…");
    assert!(ui.sees("Write to Slot 07?"));
    assert!(ui.sees("Close the game before writing"));
    ui.set_scale(2.0);
    ui.snapshot("04-confirm-write");
    ui.click("Write to Slot 07");

    // The slot holds the change, the session carries on from it, and the old slot is
    // backed up.
    assert_eq!(macca_on_disk(&slot), 9_999_999);
    let session = ui.app.session().unwrap();
    assert!(!session.is_dirty());
    assert_eq!(session.original(MACCA), 9_999_999);
    assert!(ui.app.notices()[0].starts_with("Written to Slot 07"));
    let backups = session.backups(&dir.join("backups"));
    assert_eq!(backups.len(), 1);
    assert_eq!(std::fs::read(&backups[0]).unwrap(), original);

    // The Backups tab lists it, and putting it back restores the slot byte for byte.
    ui.click("Backups");
    assert_eq!(ui.app.tab(), Tab::Backups);
    assert!(ui.sees("Backed up"));
    assert!(ui.sees("Kei · Lv 24 · 4h 15m · 9,739 Macca"));
    ui.snapshot("05-backups");
    ui.click("Restore…");
    assert!(ui.sees("Restore Slot 07?"));
    ui.click("Restore");
    assert_eq!(std::fs::read(&slot).unwrap(), original);
    assert_eq!(ui.app.session().unwrap().original(MACCA), 9_739);
    // Restoring kept what the slot held, too.
    assert_eq!(
        ui.app
            .session()
            .unwrap()
            .backups(&dir.join("backups"))
            .len(),
        2
    );
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn a_slot_the_game_saved_to_is_not_written() {
    let (dir, mut ui) = app("stale");
    let slot = dir.join("saves").join(USER).join("GameSave07.sav");
    ui.click("SLOT 07");
    ui.click_nth("+", 0);
    // The game saves to the slot meanwhile.
    let newer = std::fs::read(dir.join("saves").join(USER).join("GameSave12.sav")).unwrap();
    std::fs::write(&slot, &newer).unwrap();
    ui.click("Write to Slot 07…");
    ui.click("Write to Slot 07");
    assert!(ui.sees("has changed since it was opened"));
    assert_eq!(std::fs::read(&slot).unwrap(), newer);
    assert!(ui.app.session().unwrap().is_dirty());
    ui.set_scale(2.0);
    ui.snapshot("06-stale");
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn leaving_with_changes_asks_first() {
    let (dir, mut ui) = app("leave");
    ui.click("SLOT 01");
    ui.click_nth("+", 0);
    ui.click("⬅  All slots");
    assert!(ui.sees("Write your changes first?"));
    ui.click("Keep editing");
    assert!(ui.app.session().is_some());
    // Closing the window asks too.
    ui.request_close();
    assert!(ui.sees("Write your changes first?"));
    ui.click("Drop them");
    assert!(ui.app.may_close());
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn the_read_only_tabs_show_the_save() {
    let (dir, mut ui) = app("tabs");
    ui.click("SLOT 07");
    ui.click("Demons");
    assert!(ui.sees("3 in stock"));
    assert!(ui.sees("#115"));
    ui.set_scale(2.0);
    ui.snapshot("07-demons");
    ui.click("Items");
    assert!(ui.sees("3 kinds held"));
    ui.click("Save info");
    assert!(ui.sees("4.27.2-0+++UE4+Release-4.27"));
    assert!(ui.sees("Matches its contents"));
    ui.snapshot("08-info");
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn a_dropped_slot_opens() {
    let (dir, mut ui) = app("drop");
    ui.drop_file(&dir.join("saves").join(USER).join("GameSave20.sav"));
    let session = ui.app.session().expect("the dropped slot opens");
    assert_eq!(session.summary().canon, "Canon of Vengeance");
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn raises_a_stat_through_its_bonuses() {
    let (dir, mut ui) = app("stats");
    let slot = dir.join("saves").join(USER).join("GameSave07.sav");
    ui.click("SLOT 07");
    ui.click("Nahobino");
    assert_eq!(ui.app.tab(), Tab::Nahobino);
    assert!(ui.sees("Natural 20 · bonuses 0 · up to 999"));
    // All tried in the game, so none is marked.
    assert!(!ui.sees("UNTRIED"));
    // Strength is the first stat: up five.
    for _ in 0..5 {
        ui.click_nth("+", 2);
    }
    assert_eq!(
        ui.app.session().unwrap().value(Field::Value("st")),
        Some(25)
    );
    assert!(ui.sees("Natural 20 · bonuses 5 · up to 999"));
    ui.set_scale(2.0);
    ui.snapshot("09-nahobino");
    ui.click("Write to Slot 07…");
    assert!(!ui.sees("haven't been loaded in the game yet"));
    ui.click("Write to Slot 07");
    let save = GameSave::from_file_bytes(&std::fs::read(&slot).unwrap()).unwrap();
    assert_eq!(save.int("st"), 25);
    assert_eq!(save.natural("st"), 20);
    assert_eq!(save.bonus("st"), 5);
    // Nothing else moved.
    assert_eq!(save.int("vi"), 18);
    assert_eq!(save.bonus("vi"), 0);
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn changes_how_many_of_an_item_is_held() {
    let (dir, mut ui) = app("items");
    let slot = dir.join("saves").join(USER).join("GameSave07.sav");
    ui.click("SLOT 07");
    ui.click("Items");
    assert!(ui.sees("CONSUMABLES (3)"));
    assert!(ui.sees("Item #1"));
    // The first item, #1, holds 12: up one, then all the way down.
    ui.click_nth("+", 0);
    assert_eq!(ui.app.session().unwrap().value(Field::Item(1)), Some(13));
    ui.click_nth("Max", 1);
    assert_eq!(ui.app.session().unwrap().value(Field::Item(2)), Some(99));
    ui.set_scale(2.0);
    ui.snapshot("10-items");
    ui.click("Write to Slot 07…");
    ui.click("Write to Slot 07");
    let save = GameSave::from_file_bytes(&std::fs::read(&slot).unwrap()).unwrap();
    assert_eq!(save.item(1), Some(13));
    assert_eq!(save.item(2), Some(99));
    assert_eq!(save.item(40), Some(1));
    std::fs::remove_dir_all(&dir).unwrap();
}

/// The app showing a sample saves folder, with a sample of the game's files for names.
fn app_with_game(tag: &str) -> (std::path::PathBuf, Harness) {
    let dir = temp_dir(tag);
    sample_saves(&dir.join("saves"));
    let game = aogami::gamedata::build_sample(&dir.join("steam"), &[5]).unwrap();
    let ui = Harness::with_game(
        Some(dir.join("saves")),
        dir.join("backups"),
        Some(game),
        WINDOW,
    );
    (dir, ui)
}

#[test]
fn names_come_from_the_games_files() {
    let (dir, mut ui) = app_with_game("names");
    ui.click("SLOT 07");
    ui.click("Demons");
    assert!(ui.sees("Demon 115"));
    assert!(!ui.sees("the game wasn't found"));
    ui.click("Items");
    assert!(ui.sees("Item 1"));
    assert!(ui.sees("#40 · up to 50"));
    // Item 1 holds 12, more than its limit of 11 in the sample: the limit never takes
    // away what is held.
    assert!(ui.sees("#1 · up to 12"));
    ui.set_scale(2.0);
    ui.snapshot("11-items-named");
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn adds_an_item_not_held() {
    let (dir, mut ui) = app_with_game("add");
    let slot = dir.join("saves").join(USER).join("GameSave07.sav");
    ui.click("SLOT 07");
    ui.click("Items");
    ui.click_at(
        ui.find("Search for an item to add, such as Life Stone")
            .center(),
    );
    ui.type_text("item 7");
    // Items 7 and 70 to 79 match; 7 isn't held. The unused item 5 is never offered.
    assert!(ui.sees("Item 70"));
    ui.click_nth("Add", 0);
    assert_eq!(ui.app.session().unwrap().value(Field::Item(7)), Some(1));
    ui.set_scale(2.0);
    ui.snapshot("12-add-item");
    ui.click("Write to Slot 07…");
    ui.click("Write to Slot 07");
    let save = GameSave::from_file_bytes(&std::fs::read(&slot).unwrap()).unwrap();
    assert_eq!(save.item(7), Some(1));
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn asks_for_the_games_folder_when_it_isnt_found() {
    let (dir, mut ui) = app("game-folder");
    ui.click("SLOT 07");
    ui.click("Items");
    assert!(ui.sees("the game wasn't found"));
    assert!(ui.sees("Item #1"));
    let game = aogami::gamedata::build_sample(&dir.join("steam"), &[]).unwrap();
    ui.platform.borrow_mut().folder_to_pick = Some(game);
    ui.click("Choose the game's folder…");
    assert!(!ui.sees("the game wasn't found"));
    assert!(ui.sees("Item 1"));
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn raises_a_demons_stat_through_its_bonuses() {
    let (dir, mut ui) = app_with_game("demon-stats");
    let slot = dir.join("saves").join(USER).join("GameSave07.sav");
    ui.click("SLOT 07");
    ui.click("Demons");
    // The first demon, Demon 115 at level 22, is chosen; its Strength is 24, all natural.
    assert!(ui.sees("Demon 115"));
    assert!(ui.sees("Natural 24 · bonuses 0"));
    // All tried in the game, so none is marked.
    assert!(!ui.sees("UNTRIED"));
    for _ in 0..6 {
        ui.click_nth("+", 2);
    }
    assert_eq!(
        ui.app.session().unwrap().value(Field::DemonStat(0, 2)),
        Some(30)
    );
    // Choosing another demon shows its own stats; the first is marked as changed.
    ui.click("Demon 201");
    assert!(ui.sees("Natural 21 · bonuses 0"));
    assert!(ui.sees("NEW"));
    assert!(ui.sees("Demon 115: Strength"));
    ui.set_scale(2.0);
    ui.snapshot("13-demons");
    ui.click("Write to Slot 07…");
    ui.click("Write to Slot 07");
    let save = GameSave::from_file_bytes(&std::fs::read(&slot).unwrap()).unwrap();
    assert_eq!(save.demon_stat(0, 2), Some((24, 6, 30)));
    // Nothing else moved: its Vitality, and the second demon's Strength.
    assert_eq!(save.demon_stat(0, 3), Some((25, 0, 25)));
    assert_eq!(save.demon_stat(1, 2), Some((21, 0, 21)));
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn skills_are_shown_by_name() {
    let (dir, mut ui) = app_with_game("skills");
    ui.click("SLOT 07");
    // The sample's first demon, number 115, has skill 215 in its first slot.
    ui.click("Demons");
    assert!(ui.sees("SKILLS"));
    assert!(ui.sees("Skill 215"));
    ui.set_scale(2.0);
    ui.snapshot("14-demon-skills");
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn changes_a_demons_skills() {
    use aogami::game::{SkillHolder, LEARNED};
    let (dir, mut ui) = app_with_game("demon-skills");
    let slot = dir.join("saves").join(USER).join("GameSave07.sav");
    ui.click("SLOT 07");
    ui.click("Demons");
    // Demon 115 has Skill 215. Give it its own Skill 4.
    ui.click("Add a skill…");
    assert!(ui.sees("Give Demon 115 a skill"));
    ui.type_text("skill 4");
    let offered = |ui: &Harness, name: &str| !ui.find_all(name).is_empty();
    assert!(offered(&ui, "Skill 4"), "its own skill");
    // The search box keeps the cursor: select what is there and type over it.
    ui.press(Key::A, Modifiers::COMMAND);
    ui.type_text("skill 3");
    assert!(
        !offered(&ui, "Skill 3"),
        "the Nahobino's own skill isn't offered"
    );
    ui.press(Key::A, Modifiers::COMMAND);
    ui.type_text("skill 5");
    assert!(!offered(&ui, "Skill 5"), "an enemy's action isn't offered");
    ui.press(Key::A, Modifiers::COMMAND);
    ui.type_text("skill 4");
    ui.set_scale(2.0);
    ui.snapshot("15-choose-skill");
    ui.click_nth("Choose", 0);
    let holder = SkillHolder::Demon(0);
    let ids = |ui: &Harness| -> Vec<u32> {
        let session = ui.app.session().unwrap();
        session.skills(holder).iter().map(|s| s.1).collect()
    };
    assert_eq!(ids(&ui)[..3], [215, 4, 0]);
    // Taking the first away moves the second up.
    ui.click_nth("✖", 0);
    assert_eq!(ids(&ui)[..2], [4, 0]);
    assert!(ui.sees("Demon 115: skills"));
    assert!(ui.sees("Skill 215"));
    ui.snapshot("16-skill-changed");
    ui.click("Write to Slot 07…");
    ui.click("Write to Slot 07");
    let save = GameSave::from_file_bytes(&std::fs::read(&slot).unwrap()).unwrap();
    assert_eq!(save.skill_slot(holder, 0), Some((LEARNED, 4)));
    assert_eq!(save.skill_slot(holder, 1).unwrap().1, 0);
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn reverting_skills_puts_the_whole_list_back() {
    use aogami::game::SkillHolder;
    let (dir, mut ui) = app_with_game("revert-skills");
    ui.click("SLOT 07");
    ui.click("Nahobino");
    ui.click("Add a skill…");
    ui.type_text("skill 3");
    // The Nahobino may have its own Skill 3.
    ui.click_nth("Choose", 0);
    let session = ui.app.session().unwrap();
    assert_eq!(session.skills(SkillHolder::Nahobino)[0].1, 3);
    ui.click("Revert all");
    let session = ui.app.session().unwrap();
    assert!(!session.is_dirty());
    assert_eq!(session.skills(SkillHolder::Nahobino)[0].1, 0);
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn changes_a_compendium_entry() {
    use aogami::game::SkillHolder;
    let (dir, mut ui) = app_with_game("compendium");
    let slot = dir.join("saves").join(USER).join("GameSave07.sav");
    ui.click("SLOT 07");
    ui.click("Compendium");
    assert!(ui.sees("2 demons registered"));
    // The first registered, by ID, is Demon 7, registered at level 23, two levels before
    // the one in stock: Strength 25, all natural.
    assert!(ui.sees("Demon 7"));
    assert!(ui.sees("Natural 25 · bonuses 0"));
    // All tried in the game, so none is marked.
    assert!(!ui.sees("UNTRIED"));
    for _ in 0..3 {
        ui.click_nth("+", 2);
    }
    assert!(ui.sees("Demon 7 in the Compendium: Strength"));
    // Its skill, Skill 107, swapped for Skill 6.
    ui.click("Change…");
    ui.type_text("skill 6");
    ui.click_nth("Choose", 0);
    ui.set_scale(2.0);
    ui.snapshot("17-compendium");
    ui.click("Write to Slot 07…");
    ui.click("Write to Slot 07");
    let save = GameSave::from_file_bytes(&std::fs::read(&slot).unwrap()).unwrap();
    assert_eq!(save.compendium_stat(7, 2), Some((25, 3)));
    assert_eq!(save.skill_slot(SkillHolder::Compendium(7), 0), Some((0, 6)));
    // The demon in stock isn't touched.
    assert_eq!(save.demon_stat(2, 2), Some((27, 0, 27)));
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn adds_takes_out_and_puts_back_essences() {
    let (dir, mut ui) = app_with_game("essences");
    let slot = dir.join("saves").join(USER).join("GameSave07.sav");
    ui.click("SLOT 07");
    ui.click("Essences");
    assert!(ui.sees("1 held, 2 found of 395"));
    // Shows just the essence with this number, typed over what the search box holds.
    let mut typed = "Find an essence".to_owned();
    let mut find = |ui: &mut Harness, n: &str| {
        ui.click_at(ui.find(&typed).center());
        ui.press(Key::A, Modifiers::COMMAND);
        typed = format!("item {n}");
        ui.type_text(&typed);
    };
    // #300 held: take it out, and it is marked used.
    find(&mut ui, "300");
    ui.click("Take out");
    // #301 used: put it back, held with its use remembered.
    find(&mut ui, "301");
    ui.click("Put back");
    // #302 never found: add it, new.
    find(&mut ui, "302");
    ui.click("Add");
    let session = ui.app.session().unwrap();
    assert_eq!(session.essence(300), (0, 0x16));
    assert_eq!(session.essence(301), (1, 0x16));
    assert_eq!(session.essence(302), (1, 0x02));
    assert!(ui.sees("Held, new · was not found"));
    ui.set_scale(2.0);
    ui.snapshot("18-essences");
    // Taking out one just added puts it back to never found, not used.
    ui.click("Take out");
    assert_eq!(ui.app.session().unwrap().essence(302), (0, 0));
    ui.click("Add");
    // The Held filter lists what is held now.
    ui.click("Held");
    assert!(ui.sees("Held, used before"));
    ui.click("Write to Slot 07…");
    ui.click("Write to Slot 07");
    let save = GameSave::from_file_bytes(&std::fs::read(&slot).unwrap()).unwrap();
    assert_eq!(save.essence(300), Some((0, 0x16)));
    assert_eq!(save.essence(301), Some((1, 0x16)));
    assert_eq!(save.essence(302), Some((1, 0x02)));
    assert_eq!(save.essence(303), Some((0, 0)));
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn learns_miracles_with_their_prerequisites() {
    let (dir, mut ui) = app_with_game("miracles");
    let slot = dir.join("saves").join(USER).join("GameSave07.sav");
    ui.click("SLOT 07");
    ui.click("Miracles");
    assert!(ui.sees("1 of 20 learned"));
    ui.click_at(ui.find("Find a miracle").center());
    ui.type_text("miracle 3");
    // The filter buttons come first, then each row's; the first row is Miracle 3.
    ui.click_nth("Learned", 1);
    let state = |ui: &Harness, id| ui.app.session().unwrap().miracle(id);
    // Learning 3 learns 2, which it needs; 1 was learned already.
    assert_eq!((state(&ui, 1), state(&ui, 2), state(&ui, 3)), (7, 7, 7));
    ui.set_scale(2.0);
    ui.snapshot("19-miracles");
    // Making 2 not available makes 3, which needs it, available instead of learned.
    ui.click_at(ui.find("miracle 3").center());
    ui.press(Key::A, Modifiers::COMMAND);
    ui.type_text("miracle 2");
    ui.click_nth("Not available", 1);
    assert_eq!((state(&ui, 2), state(&ui, 3)), (0, 2));
    // Undo puts both back in one step.
    ui.press(Key::Z, Modifiers::COMMAND);
    assert_eq!((state(&ui, 2), state(&ui, 3)), (7, 7));
    ui.click("Write to Slot 07…");
    ui.click("Write to Slot 07");
    let save = GameSave::from_file_bytes(&std::fs::read(&slot).unwrap()).unwrap();
    assert_eq!(
        (
            save.miracle(1),
            save.miracle(2),
            save.miracle(3),
            save.miracle(4)
        ),
        (Some(7), Some(7), Some(7), Some(0))
    );
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn raises_max_hp_keeping_what_skills_add() {
    let (dir, mut ui) = app_with_game("max-hp");
    let slot = dir.join("saves").join(USER).join("GameSave07.sav");
    ui.click("SLOT 07");
    ui.click("Nahobino");
    // Max HP 210: natural 180, no bonuses, 30 from skills.
    assert!(ui.sees("Natural 180 · bonuses 0 · skills add 30 · up to 999"));
    assert!(!ui.sees("UNTRIED"));
    for _ in 0..5 {
        ui.click_nth("+", 0);
    }
    assert_eq!(
        ui.app.session().unwrap().value(Field::Value("hp_max")),
        Some(215)
    );
    assert!(ui.sees("Natural 180 · bonuses 5 · skills add 30 · up to 999"));
    ui.click("Write to Slot 07…");
    ui.click("Write to Slot 07");
    let save = GameSave::from_file_bytes(&std::fs::read(&slot).unwrap()).unwrap();
    assert_eq!(
        (
            save.natural("hp_max"),
            save.bonus("hp_max"),
            save.int("hp_max")
        ),
        (180, 5, 215)
    );
    assert_eq!(save.int("mp_max"), 150);
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn registers_a_demon_in_the_compendium() {
    let (dir, mut ui) = app_with_game("register");
    let slot = dir.join("saves").join(USER).join("GameSave07.sav");
    ui.click("SLOT 07");
    ui.click("Demons");
    // Demon 115 is registered as it is; Demon 201 isn't; Demon 7 is, as it was at level 23.
    assert!(ui.sees("Registered, as it is now."));
    ui.click("Demon 201");
    assert!(ui.sees("Not registered."));
    ui.click("Register in the Compendium");
    assert!(ui.sees("Registered when you write to the slot"));
    assert!(ui.sees("Demon 201: Compendium"));
    // Tried in the game, so not marked.
    assert!(!ui.sees("UNTRIED"));
    ui.set_scale(2.0);
    ui.snapshot("20-register");
    ui.set_scale(1.0);
    ui.click("Demon 7");
    assert!(ui.sees("Registered as it was at level 23."));
    ui.set_scale(2.0);
    ui.snapshot("21-out-of-date");
    ui.set_scale(1.0);
    ui.click("Update the Compendium");
    assert!(ui.sees("Updated when you write to the slot"));
    assert!(ui.sees("Out of date"));
    ui.click("Write to Slot 07…");
    ui.click("Write to Slot 07");
    assert!(
        ui.app.dialog().is_none(),
        "the write is checked and the dialog closes"
    );
    let save = GameSave::from_file_bytes(&std::fs::read(&slot).unwrap()).unwrap();
    let registered: Vec<u16> = save.compendium().iter().map(|r| r.id).collect();
    assert_eq!(registered, vec![7, 115, 201]);
    // Each entry has the demon as it is in stock.
    assert_eq!(save.compendium_stat(201, 2), Some((21, 0)));
    assert_eq!(
        save.skill_slot(aogami::game::SkillHolder::Compendium(201), 0),
        Some((0, 301))
    );
    assert_eq!(save.compendium_stat(7, 2), Some((27, 0)));
    assert_eq!(save.compendium()[0].level, 25);
    // After writing, both are as they are now, and the Compendium tab lists three.
    assert!(ui.sees("Registered, as it is now."));
    ui.click("Compendium");
    assert!(ui.sees("3 demons registered"));
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn registers_a_demon_never_had() {
    let (dir, mut ui) = app_with_game("register-new");
    let slot = dir.join("saves").join(USER).join("GameSave07.sav");
    ui.click("SLOT 07");
    ui.click("Compendium");
    assert!(ui.sees("2 demons registered"));
    ui.click("Register a demon…");
    assert!(ui.sees("Register a demon in the Compendium"));
    // Demons in stock (115, 201) and registered (7) aren't offered.
    ui.type_text("demon 12");
    assert!(ui.sees("Race 0 · Lv 13"));
    ui.click_nth("Register", 0);
    assert!(ui.app.dialog().is_none());
    assert!(ui.sees("Lv 13 · when written"));
    assert!(ui.sees("Demon 12: Compendium"));
    assert!(ui.sees("Registered at level 13"));
    ui.set_scale(2.0);
    ui.snapshot("22-register-new");
    ui.set_scale(1.0);
    // Offered no more while it's being registered.
    let session = ui.app.session().unwrap();
    assert!(!session.addable().iter().any(|d| d.id == 12));
    assert!(!session
        .addable()
        .iter()
        .any(|d| [7, 115, 201].contains(&d.id)));
    ui.click("Write to Slot 07…");
    ui.click("Write to Slot 07");
    assert!(
        ui.app.dialog().is_none(),
        "the write is checked and the dialog closes"
    );
    let save = GameSave::from_file_bytes(&std::fs::read(&slot).unwrap()).unwrap();
    let registered: Vec<u16> = save.compendium().iter().map(|r| r.id).collect();
    assert_eq!(registered, vec![7, 12, 115]);
    let entry = save.compendium().into_iter().find(|r| r.id == 12).unwrap();
    assert_eq!((entry.level, entry.exp), (13, 0));
    // Strength: 20 + 12 + 2, from the sample's table, no bonuses.
    assert_eq!(save.compendium_stat(12, 2), Some((34, 0)));
    assert_eq!(
        save.skill_slot(aogami::game::SkillHolder::Compendium(12), 1),
        Some((0, 212))
    );
    assert_eq!(save.compendium_innate(12), Some(512));
    assert!(ui.sees("3 demons registered"));
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn changes_the_miman_found() {
    let (dir, mut ui) = app("miman");
    let slot = dir.join("saves").join(USER).join("GameSave07.sav");
    ui.click("SLOT 07");
    assert!(ui.sees("Miman found"));
    // The sample has none found; + marks one at a time.
    for _ in 0..5 {
        ui.click_nth("+", 2);
    }
    assert_eq!(ui.app.session().unwrap().value(Field::MimanFound), Some(5));
    // Tried in the game, so not marked.
    assert!(!ui.sees("UNTRIED"));
    ui.set_scale(2.0);
    ui.snapshot("23-miman");
    ui.set_scale(1.0);
    ui.click("Write to Slot 07…");
    ui.click("Write to Slot 07");
    assert!(ui.app.dialog().is_none());
    let save = GameSave::from_file_bytes(&std::fs::read(&slot).unwrap()).unwrap();
    assert_eq!(save.miman_found(), 5);
    std::fs::remove_dir_all(&dir).unwrap();
}
