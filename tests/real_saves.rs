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

/// Registering a stocked demon writes the entry the game wrote for it, or would write
/// updating it. For each demon in stock registered as it is now, register it again on a copy:
/// the entry must come out the same, but for the counters, which may have risen in battle
/// since (never fallen).
#[test]
fn registering_writes_what_the_game_wrote() {
    use aogami::game::Registration;
    use aogami::layout::compendium;
    let (mut same, mut counted_on) = (0, 0);
    for path in saves() {
        let bytes = std::fs::read(&path).unwrap();
        let Ok(save) = GameSave::from_file_bytes(&bytes) else {
            continue;
        };
        if save.check_layout().is_err() {
            continue;
        }
        for d in save.demons() {
            if save.registration(d.slot) != Some(Registration::Current) {
                continue;
            }
            let at = compendium::TABLE + d.id as usize * compendium::SIZE;
            let entry = save.plain[at..at + compendium::SIZE].to_vec();
            let mut copy = save.clone();
            copy.plain[at..at + compendium::SIZE].fill(0);
            assert_eq!(copy.register(d.slot).unwrap(), d.id);
            let mut written = copy.plain[at..at + compendium::SIZE].to_vec();
            // A new registration takes the newest stamp; the game kept this one.
            written[compendium::STAMP] = entry[compendium::STAMP];
            let mut behind = false;
            for (to, _, len) in compendium::COUNTERS {
                let le = |b: &[u8]| b.iter().rev().fold(0u64, |n, &x| n << 8 | x as u64);
                let (was, now) = (le(&entry[to..to + len]), le(&written[to..to + len]));
                assert!(was <= now, "{}: demon #{}", path.display(), d.id);
                behind |= was < now;
                written[to..to + len].copy_from_slice(&entry[to..to + len]);
            }
            assert_eq!(written, entry, "{}: demon #{}", path.display(), d.id);
            match behind {
                false => same += 1,
                true => counted_on += 1,
            }
        }
    }
    eprintln!(
        "{same} entries registered as the game did, and {counted_on} with counters since risen"
    );
}

/// Registering a demon never had writes the entry the game wrote for one just recruited: for
/// each entry still as the game's demon table has the demon at its base level (no experience,
/// no bonuses, nothing counted, only its base skills), clear it, register the demon from the
/// table, and compare everything but the stamp. Needs `AOGAMI_GAME` too.
#[test]
fn registering_a_new_demon_writes_what_the_game_wrote() {
    use aogami::layout::compendium;
    let Some(game) = std::env::var_os("AOGAMI_GAME") else {
        eprintln!("AOGAMI_GAME isn't set: skipping registering new demons");
        return;
    };
    let game = aogami::gamedata::GameData::load(Path::new(&game)).unwrap();
    let (mut same, mut grown) = (0, 0);
    for path in saves() {
        let bytes = std::fs::read(&path).unwrap();
        let Ok(save) = GameSave::from_file_bytes(&bytes) else {
            continue;
        };
        if save.check_layout().is_err() {
            continue;
        }
        for r in save.compendium() {
            let base = game.demon_base(r.id).unwrap_or_else(|| {
                panic!(
                    "{}: demon #{} isn't one the Compendium holds",
                    path.display(),
                    r.id
                )
            });
            let at = compendium::TABLE + r.id as usize * compendium::SIZE;
            let entry = save.plain[at..at + compendium::SIZE].to_vec();
            let mut copy = save.clone();
            copy.plain[at..at + compendium::SIZE].fill(0);
            copy.register_new(base).unwrap();
            let mut written = copy.plain[at..at + compendium::SIZE].to_vec();
            written[compendium::STAMP] = entry[compendium::STAMP];
            // Entries the demon has grown into since aren't comparable.
            let fresh = r.level == base.level
                && r.exp == 0
                && entry[..0x40] == written[..0x40]
                && entry[0xc1] == 0
                && entry[compendium::SKILLS..compendium::SKILLS + 16]
                    == written[compendium::SKILLS..compendium::SKILLS + 16];
            if !fresh {
                grown += 1;
                continue;
            }
            assert_eq!(written, entry, "{}: demon #{}", path.display(), r.id);
            same += 1;
        }
    }
    eprintln!("{same} entries registered new as the game did; {grown} grown since");
    assert!(same > 0 || saves().is_empty());
}
