//! Saves made in code, for tests and for trying the tools without a real save.
//!
//! The header is shaped like the game's (Unreal Engine 4.27, 55 custom versions), so the
//! game's data starts at the same offset as in a real save, but its values and identifiers
//! are made up. Everything not set from the [`Spec`] is zero, apart from the empty demon
//! records, which are shaped as the game leaves them.

use crate::container;
use crate::gvas::{CustomVersion, Encoding, FString, Header};
use crate::layout::{self, demon, items};
use crate::time;

/// What a sample game save holds.
#[derive(Clone, Debug)]
pub struct Spec {
    pub first_name: String,
    pub last_name: String,
    pub level: u16,
    pub exp: u64,
    pub macca: u32,
    pub glory: u32,
    pub play_time: u32,
    pub difficulty: u8,
    /// 1 Creation, 2 Vengeance.
    pub canon: u8,
    /// Seconds since 1970.
    pub saved: i64,
    /// (demon ID, level) for each demon, in the table's order.
    pub demons: Vec<(u16, u16)>,
    /// (item ID, amount).
    pub items: Vec<(usize, u8)>,
}

impl Default for Spec {
    fn default() -> Spec {
        Spec {
            first_name: "Shun".into(),
            last_name: "Kagami".into(),
            level: 24,
            exp: 31_337,
            macca: 12_345,
            glory: 678,
            play_time: 41 * 3600 + 7 * 60,
            difficulty: 2,
            canon: 1,
            saved: 1_794_500_000,
            demons: vec![(115, 22), (201, 19), (7, 25)],
            items: vec![(1, 12), (2, 3), (40, 1)],
        }
    }
}

/// A header like the game's, for a save of the given class.
pub fn header(class: &str) -> Header {
    Header {
        save_game_version: 2,
        ue4_version: 522,
        ue5_version: None,
        engine_major: 4,
        engine_minor: 27,
        engine_patch: 2,
        engine_changelist: 0,
        branch: FString::narrow("++UE4+Release-4.27"),
        custom_format: 3,
        custom_versions: (0..55u8)
            .map(|i| CustomVersion {
                guid: [i.wrapping_mul(37).wrapping_add(11); 16],
                version: i as i32 % 7,
            })
            .collect(),
        class: FString {
            text: class.into(),
            encoding: Encoding::Narrow,
        },
    }
}

fn put(plain: &mut [u8], at: usize, bytes: &[u8]) {
    plain[at..at + bytes.len()].copy_from_slice(bytes);
}

fn put_utf16(plain: &mut [u8], at: usize, max_bytes: usize, text: &str) {
    let bytes: Vec<u8> = text
        .encode_utf16()
        .flat_map(u16::to_le_bytes)
        .take(max_bytes)
        .collect();
    put(plain, at, &bytes);
}

/// A sample game save, decrypted, with its hash up to date.
pub fn game_save_plain(spec: &Spec) -> Vec<u8> {
    let mut plain = vec![0u8; layout::GAME_SAVE_SIZE];
    let head = header(layout::GAME_CLASS).write();
    put(&mut plain, container::HASHED_FROM, &head);
    assert_eq!(container::HASHED_FROM + head.len(), layout::PAYLOAD_AT);

    put_utf16(&mut plain, 0x4d8, 16, &spec.first_name);
    put(&mut plain, 0x4f4, &time::to_ticks(spec.saved).to_le_bytes());
    plain[0x4fc] = spec.difficulty;
    plain[0x53a] = spec.canon;
    plain[0x3d31] = 8;
    put(&mut plain, 0x5d0, &spec.play_time.to_le_bytes());
    // Natural stats, no bonuses, so current = natural.
    let stats: [u16; 8] = [180, 120, 20, 18, 22, 16, 14, 0];
    for (block, at) in [(0, 0x988), (1, 0x998), (2, 0x9a8)] {
        for (i, s) in stats.iter().enumerate() {
            let s = if block == 1 { 0 } else { *s };
            put(&mut plain, at + i * 2, &s.to_le_bytes());
        }
    }
    // Skills add 30 to Max HP and MP, as Rooted Soul does.
    for at in [0x9a8, 0x9aa] {
        let with_skills = u16::from_le_bytes([plain[at], plain[at + 1]]) + 30;
        put(&mut plain, at, &with_skills.to_le_bytes());
    }
    put(&mut plain, 0x9bc, &stats[0].to_le_bytes());
    put(&mut plain, 0x9be, &stats[1].to_le_bytes());
    put(&mut plain, 0x9c0, &spec.exp.to_le_bytes());
    put(&mut plain, 0x9c8, &spec.level.to_le_bytes());
    put_utf16(&mut plain, 0x9d0, 16, &spec.first_name);
    put_utf16(&mut plain, 0x9e8, 16, &spec.last_name);
    put_utf16(&mut plain, 0x9fc, 16, &spec.first_name);
    put_utf16(
        &mut plain,
        0xa10,
        40,
        &format!("{} {}", spec.first_name, spec.last_name),
    );

    for slot in 0..demon::COUNT {
        let at = demon::TABLE + slot * demon::SIZE;
        match spec.demons.get(slot) {
            Some(&(id, level)) => {
                put(&mut plain, at + demon::ID, &id.to_le_bytes());
                put(&mut plain, at + demon::LEVEL, &level.to_le_bytes());
                put(
                    &mut plain,
                    at + demon::EXP,
                    &(level as u64 * 1000).to_le_bytes(),
                );
                // Natural stats, no bonuses, so the totals are the natural values, as the
                // game keeps them.
                for i in 0..7 {
                    let s = level + i as u16;
                    for block in [demon::NATURAL_STATS, demon::CURRENT_STATS] {
                        put(&mut plain, at + block + i * 2, &s.to_le_bytes());
                    }
                }
                put(
                    &mut plain,
                    at + demon::SKILLS + 4,
                    &(100 + id as u32).to_le_bytes(),
                );
            }
            None => {
                put(&mut plain, at + demon::ID, &demon::EMPTY_ID.to_le_bytes());
                put(&mut plain, at + 0x74, &1u16.to_le_bytes());
                for i in (0x110..0x148).step_by(2) {
                    put(&mut plain, at + i, &100u16.to_le_bytes());
                }
            }
        }
    }
    // Each demon in stock is registered in the Compendium, as the game registers one: Demon
    // 201 isn't, and Demon 7 is as it was two levels before.
    for (slot, &(id, level)) in spec.demons.iter().enumerate() {
        if id == 201 {
            continue;
        }
        let record = demon::TABLE + slot * demon::SIZE;
        let at = layout::compendium::TABLE + id as usize * layout::compendium::SIZE;
        for (to, from, len) in layout::compendium::FROM_RECORD
            .into_iter()
            .chain(layout::compendium::COUNTERS)
        {
            plain.copy_within(record + from..record + from + len, at + to);
        }
        for i in 0..demon::SKILL_COUNT {
            let from = record + demon::SKILLS + i * 8 + 4;
            plain.copy_within(from..from + 2, at + layout::compendium::SKILLS + i * 2);
        }
        plain[at + layout::compendium::ONE] = 1;
        plain[at + layout::compendium::STAMP] = 5;
        put(&mut plain, at + layout::compendium::ID, &id.to_le_bytes());
        if id == 7 {
            let before = level - 2;
            for i in 0..7 {
                let s = before + i as u16;
                put(
                    &mut plain,
                    at + layout::compendium::NATURAL_STATS + i * 2,
                    &s.to_le_bytes(),
                );
            }
            put(
                &mut plain,
                at + layout::compendium::EXP,
                &(before as u32 * 1000).to_le_bytes(),
            );
            put(
                &mut plain,
                at + layout::compendium::LEVEL,
                &before.to_le_bytes(),
            );
        }
    }
    put(&mut plain, 0x3d32, &spec.macca.to_le_bytes());
    put(&mut plain, 0x3d4a, &spec.glory.to_le_bytes());
    for &(id, n) in &spec.items {
        plain[items::TABLE + id] = n;
    }
    // Miracles: 1 learned, 2 available to buy, the rest not available.
    plain[layout::miracles::TABLE + 1] = layout::miracles::LEARNED;
    plain[layout::miracles::TABLE + 2] = layout::miracles::SEEN;
    // Essences: #300 held and seen, #301 used in a fusion.
    plain[items::TABLE + 300] = 1;
    plain[items::METADATA + 300] = 0x06;
    plain[items::METADATA + 301] = 0x16;
    container::rehash(&mut plain);
    plain
}

/// A sample game save as the game writes it: encrypted.
pub fn game_save(spec: &Spec) -> Vec<u8> {
    container::encrypt(&game_save_plain(spec)).expect("a whole number of blocks")
}

/// A sample settings file of the given size and class, encrypted.
fn settings(size: usize, class: &str, payload_at: usize) -> Vec<u8> {
    let mut plain = vec![0u8; size];
    let head = header(class).write();
    put(&mut plain, container::HASHED_FROM, &head);
    assert_eq!(container::HASHED_FROM + head.len(), payload_at);
    container::seal(&plain).expect("a whole number of blocks")
}

/// A sample `SysSave.sav`, encrypted.
pub fn system_save() -> Vec<u8> {
    settings(
        layout::SYS_SAVE_SIZE,
        layout::SYS_CLASS,
        layout::SYS_PAYLOAD_AT,
    )
}

/// A sample `SysSaveLocal.sav`, encrypted.
pub fn local_save() -> Vec<u8> {
    settings(
        layout::LOCAL_SAVE_SIZE,
        layout::LOCAL_CLASS,
        layout::LOCAL_PAYLOAD_AT,
    )
}
