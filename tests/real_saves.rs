//! Checks against real saves. They are private and not in the repository: point
//! `AOGAMI_SAVES` at a folder holding them (searched to any depth) to run these. Without it
//! the tests pass without checking anything.

use aogami::container;
use aogami::game::GameSave;
use aogami::gvas::Header;
use aogami::layout;
use std::path::{Path, PathBuf};

fn saves() -> Vec<PathBuf> {
    let Some(root) = std::env::var_os("AOGAMI_SAVES") else {
        eprintln!("AOGAMI_SAVES isn't set: skipping the checks against real saves");
        return Vec::new();
    };
    let mut found = Vec::new();
    let mut stack = vec![PathBuf::from(root)];
    while let Some(dir) = stack.pop() {
        for entry in std::fs::read_dir(&dir).unwrap().flatten() {
            let path = entry.path();
            if path.is_dir() {
                stack.push(path);
            } else if path
                .extension()
                .is_some_and(|e| e.eq_ignore_ascii_case("sav"))
            {
                found.push(path);
            }
        }
    }
    found.sort();
    assert!(!found.is_empty(), "AOGAMI_SAVES holds no .sav files");
    found
}

fn check(path: &Path) {
    let bytes = std::fs::read(path).unwrap();
    let (plain, encrypted) = container::open(&bytes).unwrap();
    assert!(encrypted, "{}: not encrypted", path.display());
    assert!(container::hash_ok(&plain), "{}: hash", path.display());
    assert_eq!(
        container::seal(&plain).unwrap(),
        bytes,
        "{}: seal",
        path.display()
    );
    let (header, len) = Header::read(&plain[container::HASHED_FROM..]).unwrap();
    assert_eq!(
        header.write(),
        plain[container::HASHED_FROM..container::HASHED_FROM + len],
        "{}: header",
        path.display()
    );
    match header.class.text.as_str() {
        layout::GAME_CLASS => {
            let save = GameSave::from_plain(plain).unwrap();
            save.check_layout().unwrap();
            eprintln!(
                "{}: {}",
                path.display(),
                aogami::slots::Summary::of(&save).unwrap().line()
            );
        }
        layout::SYS_CLASS => {
            assert_eq!(bytes.len(), layout::SYS_SAVE_SIZE);
            assert_eq!(container::HASHED_FROM + len, layout::SYS_PAYLOAD_AT);
        }
        layout::LOCAL_CLASS => {
            assert_eq!(bytes.len(), layout::LOCAL_SAVE_SIZE);
            assert_eq!(container::HASHED_FROM + len, layout::LOCAL_PAYLOAD_AT);
        }
        other => panic!("{}: unknown class {other:?}", path.display()),
    }
}

#[test]
fn every_real_save_round_trips() {
    for path in saves() {
        check(&path);
    }
}

/// Registering a stocked demon writes the entry the game wrote for it: for each demon in
/// stock whose entry looks just registered (its counters 0, the same stats and level), clear
/// the entry, register the demon again, and compare everything but the stamp.
#[test]
fn registering_writes_what_the_game_wrote() {
    use aogami::layout::{compendium, demon};
    let mut compared = 0;
    for path in saves() {
        let bytes = std::fs::read(&path).unwrap();
        let Ok(save) = GameSave::from_file_bytes(&bytes) else {
            continue;
        };
        if save.check_layout().is_err() {
            continue;
        }
        for d in save.demons() {
            let at = compendium::TABLE + d.id as usize * compendium::SIZE;
            let entry = save.plain[at..at + compendium::SIZE].to_vec();
            let record_at = demon::TABLE + d.slot * demon::SIZE;
            let record = &save.plain[record_at..record_at + demon::SIZE];
            let fresh = entry[0x20..0x40].iter().all(|&b| b == 0)
                && entry[0xa8..0xc2].iter().all(|&b| b == 0)
                && entry[..0x20] == record[..0x20]
                && entry[compendium::LEVEL..compendium::LEVEL + 2]
                    == record[demon::LEVEL..demon::LEVEL + 2]
                && entry[compendium::EXP..compendium::EXP + 4]
                    == record[demon::EXP..demon::EXP + 4];
            if !fresh {
                continue;
            }
            let mut copy = save.clone();
            copy.plain[at..at + compendium::SIZE].fill(0);
            assert_eq!(copy.register(d.slot).unwrap(), d.id);
            let mut written = copy.plain[at..at + compendium::SIZE].to_vec();
            written[compendium::STAMP] = entry[compendium::STAMP];
            assert_eq!(written, entry, "{}: demon #{}", path.display(), d.id);
            compared += 1;
        }
    }
    eprintln!("{compared} entries registered as the game did");
}
