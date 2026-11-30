//! Checks against real saves. They are private and not in the repository: point
//! `DAAT_SAVES` at a folder holding them (searched to any depth) to run these. Without it
//! the tests pass without checking anything.

use daat::container;
use daat::game::GameSave;
use daat::gvas::Header;
use daat::layout;
use std::path::{Path, PathBuf};

fn saves() -> Vec<PathBuf> {
    let Some(root) = std::env::var_os("DAAT_SAVES") else {
        eprintln!("DAAT_SAVES isn't set: skipping the checks against real saves");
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
    assert!(!found.is_empty(), "DAAT_SAVES holds no .sav files");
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
                daat::slots::Summary::of(&save).unwrap().line()
            );
        }
        layout::SYS_CLASS => {
            assert_eq!(bytes.len(), layout::SYS_SAVE_SIZE);
            assert_eq!(container::HASHED_FROM + len, layout::SYS_PAYLOAD_AT);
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
