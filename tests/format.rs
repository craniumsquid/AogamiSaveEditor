//! The format engine against saves made in code.

use aogami::container;
use aogami::game::{GameSave, Value};
use aogami::gvas::Header;
use aogami::layout::{self, field_named};
use aogami::sample::{self, Spec};
use aogami::slots::{self, Kind};
use aogami::write;
use std::path::PathBuf;

/// A fresh folder under the system's temporary folder.
fn temp_dir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("aogami-test-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn encryption_round_trips_byte_for_byte() {
    let file = sample::game_save(&Spec::default());
    assert_eq!(file.len(), layout::GAME_SAVE_SIZE);
    assert!(!container::is_decrypted(&file));
    let (plain, encrypted) = container::open(&file).unwrap();
    assert!(encrypted);
    assert!(container::hash_ok(&plain));
    assert_eq!(container::encrypt(&plain).unwrap(), file);
    assert_eq!(container::seal(&plain).unwrap(), file);
    // A decrypted copy opens as it is.
    let (again, encrypted) = container::open(&plain).unwrap();
    assert!(!encrypted);
    assert_eq!(again, plain);
}

#[test]
fn the_key_is_aes_256_ecb() {
    // ECB: equal blocks encrypt alike, each on its own.
    assert_eq!(container::KEY, b"0123456789abcdef0123456789abcdef");
    let plain = vec![7u8; 128];
    let enc = container::encrypt(&plain).unwrap();
    assert!(enc.chunks(16).all(|c| c == &enc[..16]));
    assert_eq!(container::decrypt(&enc).unwrap(), plain);
}

#[test]
fn header_reads_and_writes_back_the_same() {
    let plain = sample::game_save_plain(&Spec::default());
    let (header, len) = Header::read(&plain[container::HASHED_FROM..]).unwrap();
    assert_eq!(container::HASHED_FROM + len, layout::PAYLOAD_AT);
    assert_eq!(header.class.text, "SaveObject");
    assert_eq!(header.engine(), "4.27.2-0+++UE4+Release-4.27");
    assert_eq!(header.custom_versions.len(), 55);
    assert_eq!(
        header.write(),
        plain[container::HASHED_FROM..layout::PAYLOAD_AT]
    );
}

#[test]
fn the_system_save_is_told_apart() {
    let (plain, _) = container::open(&sample::system_save()).unwrap();
    assert!(GameSave::from_plain(plain).is_err());
}

#[test]
fn reads_the_known_values() {
    let save = GameSave::from_file_bytes(&sample::game_save(&Spec::default())).unwrap();
    save.check_layout().unwrap();
    assert_eq!(save.text("first_name"), "Shun");
    assert_eq!(save.text("full_name"), "Shun Kagami");
    assert_eq!(save.int("level"), 24);
    assert_eq!(save.int("exp"), 31_337);
    assert_eq!(save.int("macca"), 12_345);
    assert_eq!(save.int("glory"), 678);
    assert_eq!(save.int("difficulty"), 2);
    assert_eq!(save.int("st"), 20);
    let demons = save.demons();
    assert_eq!(demons.len(), 3);
    assert_eq!(
        (demons[0].slot, demons[0].id, demons[0].level),
        (0, 115, 22)
    );
    assert_eq!(demons[2].skills, vec![107]);
    assert_eq!(save.held_items(), vec![(1, 12), (2, 3), (40, 1), (300, 1)]);
    assert_eq!(save.essence(300), Some((1, 0x06)));
    assert_eq!(save.essence(301), Some((0, 0x16)));
}

#[test]
fn edits_touch_only_their_bytes() {
    let mut save = GameSave::from_file_bytes(&sample::game_save(&Spec::default())).unwrap();
    let before = save.plain.clone();
    save.set(field_named("macca").unwrap(), 9_999_999).unwrap();
    save.set_item(2, 99).unwrap();
    let lines = aogami::diff::report(&before, &save.plain);
    assert_eq!(lines.len(), 2, "{lines:#?}");
    assert!(lines[0].contains("macca") && lines[0].contains("(12345 -> 9999999)"));
    assert!(lines[1].contains("item #2 amount"));
    // Read only and out of range are refused.
    assert!(save.set(field_named("level").unwrap(), 99).is_err());
    assert!(save
        .set(field_named("play_time").unwrap(), 1 << 32)
        .is_err());
    assert!(save.set_item(layout::items::COUNT, 1).is_err());
    // The sealed file opens with the edits and a good hash.
    let back = GameSave::from_file_bytes(&save.seal().unwrap()).unwrap();
    assert!(back.hash_ok());
    assert_eq!(
        back.get(field_named("macca").unwrap()),
        Value::Int(9_999_999)
    );
}

#[test]
fn a_changed_byte_breaks_the_hash() {
    let mut plain = sample::game_save_plain(&Spec::default());
    plain[0x3d32] ^= 1;
    assert!(!container::hash_ok(&plain));
    // The unhashed prefix doesn't count.
    let mut plain = sample::game_save_plain(&Spec::default());
    plain[0x30] ^= 1;
    assert!(container::hash_ok(&plain));
}

#[test]
fn slots_are_found_by_what_they_hold() {
    let dir = temp_dir("slots");
    let user = dir.join("76561190000000000");
    std::fs::create_dir_all(&user).unwrap();
    std::fs::write(
        user.join("GameSave01.sav"),
        sample::game_save(&Spec::default()),
    )
    .unwrap();
    let other = Spec {
        first_name: "Nahobino".into(),
        ..Spec::default()
    };
    std::fs::write(user.join("GameSave02.sav"), sample::game_save(&other)).unwrap();
    std::fs::write(user.join("SysSave.sav"), sample::system_save()).unwrap();
    std::fs::write(user.join("SysSaveLocal.sav"), sample::local_save()).unwrap();
    std::fs::write(
        user.join("steam_autocloud.vdf"),
        b"\"steam_autocloud.vdf\"\n{\n}\n",
    )
    .unwrap();
    std::fs::write(user.join("notes.sav"), b"not a save").unwrap();
    assert_eq!(slots::save_folders(&dir), vec![user.clone()]);
    let found = slots::list(&user);
    let kinds: Vec<_> = found.iter().map(|s| (s.kind, s.number)).collect();
    assert_eq!(
        kinds,
        vec![
            (Kind::Game, Some(1)),
            (Kind::Game, Some(2)),
            (Kind::System, None),
            (Kind::Local, None),
        ]
    );
    let summary = found[1].summary().unwrap();
    assert_eq!(summary.name, "Nahobino");
    assert_eq!(
        summary.line(),
        "Nahobino · Lv 24 · Normal · 41h 07m · saved 2026-11-12 16:13:20"
    );
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn overwriting_a_slot_backs_it_up_and_checks_it() {
    let dir = temp_dir("overwrite");
    let slot = dir.join("saves/12345/GameSave02.sav");
    std::fs::create_dir_all(slot.parent().unwrap()).unwrap();
    let original = sample::game_save(&Spec::default());
    std::fs::write(&slot, &original).unwrap();
    let backups = dir.join("backups");

    let mut save = GameSave::from_file_bytes(&original).unwrap();
    save.set(field_named("glory").unwrap(), 5000).unwrap();
    let backup = write::overwrite_slot(&slot, &original, &save.plain, &backups).unwrap();

    // The backup is the slot as it was, in a folder named after the Steam user.
    assert_eq!(std::fs::read(&backup).unwrap(), original);
    assert!(backup.starts_with(backups.join("12345")));
    // The slot holds the edit, sealed.
    let written = std::fs::read(&slot).unwrap();
    let reread = GameSave::from_file_bytes(&written).unwrap();
    assert!(reread.hash_ok());
    assert_eq!(reread.int("glory"), 5000);
    // Nothing else changed.
    let (before, _) = container::open(&original).unwrap();
    let lines = aogami::diff::report(&before, &reread.plain);
    assert_eq!(lines.len(), 1, "{lines:#?}");
    // No temporary file is left beside the slot.
    let names: Vec<_> = std::fs::read_dir(slot.parent().unwrap())
        .unwrap()
        .map(|e| e.unwrap().file_name())
        .collect();
    assert_eq!(names, vec!["GameSave02.sav"]);
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn a_slot_the_game_saved_to_since_is_left_alone() {
    let dir = temp_dir("stale");
    let slot = dir.join("GameSave01.sav");
    let opened = sample::game_save(&Spec::default());
    // The game saves to the slot after it was opened.
    let newer = sample::game_save(&Spec {
        play_time: 999_999,
        ..Spec::default()
    });
    std::fs::write(&slot, &newer).unwrap();
    let save = GameSave::from_file_bytes(&opened).unwrap();
    let err = write::overwrite_slot(&slot, &opened, &save.plain, &dir.join("backups"))
        .unwrap_err()
        .to_string();
    assert!(err.contains("has changed since it was opened"), "{err}");
    assert_eq!(std::fs::read(&slot).unwrap(), newer);
    assert!(!dir.join("backups").exists());
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn a_save_of_another_size_is_refused() {
    let mut plain = sample::game_save_plain(&Spec::default());
    plain.truncate(layout::GAME_SAVE_SIZE - 16);
    let save = GameSave::from_plain(plain).unwrap();
    assert!(save.check_layout().is_err());
}

#[test]
fn a_stat_changes_through_its_bonuses() {
    let mut save = GameSave::from_file_bytes(&sample::game_save(&Spec::default())).unwrap();
    let st = field_named("st").unwrap();
    assert_eq!(
        (save.natural("st"), save.bonus("st"), save.int("st")),
        (20, 0, 20)
    );
    save.set(st, 31).unwrap();
    assert_eq!(
        (save.natural("st"), save.bonus("st"), save.int("st")),
        (20, 11, 31)
    );
    // Below its natural value is refused.
    assert!(save.set(st, 19).is_err());
    // Max HP has 30 from skills on top: the bonuses take the change, and the 30 stays.
    let hp = field_named("hp_max").unwrap();
    assert_eq!(
        (
            save.natural("hp_max"),
            save.bonus("hp_max"),
            save.int("hp_max")
        ),
        (180, 0, 210)
    );
    save.set(hp, 500).unwrap();
    assert_eq!((save.bonus("hp_max"), save.int("hp_max")), (290, 500));
    // Not below natural plus what skills add.
    assert!(save.set(hp, 209).is_err());
}

#[test]
fn a_demons_stat_changes_through_its_bonuses() {
    let mut save = GameSave::from_file_bytes(&sample::game_save(&Spec::default())).unwrap();
    // The sample's first demon is at level 22, its Strength 24, all natural.
    assert_eq!(save.demon_stat(0, 2), Some((24, 0, 24)));
    save.set_demon_stat(0, 2, 40).unwrap();
    assert_eq!(save.demon_stat(0, 2), Some((24, 16, 40)));
    assert!(save.set_demon_stat(0, 2, 23).is_err());
    // HP goes through its bonuses too; an empty slot is refused.
    save.set_demon_stat(0, 0, 500).unwrap();
    assert_eq!(save.demon_stat(0, 0), Some((22, 478, 500)));
    assert!(save.set_demon_stat(10, 2, 50).is_err());
}

#[test]
fn miman_found_are_counted_and_set_by_their_bits() {
    let mut save = GameSave::from_file_bytes(&sample::game_save(&Spec::default())).unwrap();
    let at = layout::miman::TABLE;
    // Two found, as a real save has them: the first and the 50th.
    save.plain[at] = 0b1;
    save.plain[at + 6] = 0b10;
    assert_eq!(save.miman_found(), 2);
    let before = save.plain.clone();
    // Raising marks the first not found; nothing outside the field changes.
    save.set_miman_found(5).unwrap();
    assert_eq!(save.miman_found(), 5);
    assert_eq!(save.plain[at], 0b1111);
    let lines = aogami::diff::report(&before, &save.plain);
    assert!(lines.len() <= 1, "{lines:#?}");
    // Lowering unmarks the last found: the 50th goes first.
    save.set_miman_found(4).unwrap();
    assert_eq!((save.plain[at], save.plain[at + 6]), (0b1111, 0));
    save.set_miman_found(0).unwrap();
    assert!(save.plain[at..at + 32].iter().all(|&b| b == 0));
    // All 200; no more.
    save.set_miman_found(200).unwrap();
    assert_eq!(save.miman_found(), 200);
    assert!(save.set_miman_found(201).is_err());
    // The bits after the field are left alone.
    assert_eq!(save.plain[at + 32..at + 40], before[at + 32..at + 40]);
}
