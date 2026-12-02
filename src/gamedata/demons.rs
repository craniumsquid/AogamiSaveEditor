//! Demons as the game's tables have them at their base level, for registering one in the
//! Compendium that the player has never had.
//!
//! `NKMBaseTable`'s first table has a row of 464 bytes per demon ID. Checked against 1,298
//! Compendium entries in real saves: affinities, potentials and innate skill match every
//! entry, its base skills come first in every entry at the base level, and its base stats
//! match 547 of the 564 entries at the base level (the rest have a point more in a stat or
//! two). `UniteTable`'s fifth table lists the special fusions.

use super::tables;
use anyhow::{bail, Result};
use std::collections::{HashMap, HashSet};

/// Row fields in `NKMBaseTable`'s first table.
mod row {
    pub const SIZE: usize = 464;
    pub const ID: usize = 0x00;
    /// A byte; the next is something else, set for some demons such as Zeus and Girimekhala.
    pub const RACE: usize = 0x08;
    pub const LEVEL: usize = 0x14;
    /// 1 for a demon the game uses; 0 for the rows named `NOT USED`.
    pub const USED: usize = 0x18;
    /// HP, MP, then Strength, Vitality, Magic, Agility and Luck: each a u32.
    pub const STATS: [usize; 7] = [0x30, 0x34, 0x40, 0x44, 0x48, 0x4c, 0x50];
    /// Set for a demon normal fusion can't make: special fusions, and demons met another way.
    pub const NOT_NORMAL_FUSION: usize = 0x6a;
    /// Set for special fusions, and for Tao and Yoko, who join the party and aren't fused.
    pub const SPECIAL: usize = 0x6b;
    /// Eight u32 skill IDs, 0 for none.
    pub const SKILLS: usize = 0x84;
    pub const INNATE: usize = 0x114;
    /// 28 u32, in the order a Compendium entry has them as u16.
    pub const AFFINITIES: usize = 0x118;
    /// 12 i32, as the entry has them as i16.
    pub const POTENTIALS: usize = 0x188;
}

/// A special fusion in `UniteTable`: an index, four ingredient IDs (0 for none), the result.
const SPECIAL_FUSIONS: usize = 4;
const SPECIAL_FUSION_SIZE: usize = 12;
const SPECIAL_FUSION_RESULT: usize = 10;

pub const AFFINITY_COUNT: usize = 28;
pub const POTENTIAL_COUNT: usize = 12;

/// A demon at its base level, as the game recruits one.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DemonBase {
    pub id: u16,
    pub race: u16,
    pub level: u16,
    /// HP, MP, Strength, Vitality, Magic, Agility, Luck.
    pub stats: [u16; 7],
    /// Its skills at the base level, in order.
    pub skills: Vec<u16>,
    pub innate: u16,
    pub affinities: [u16; AFFINITY_COUNT],
    pub potentials: [i16; POTENTIAL_COUNT],
    /// Made by a special fusion, or met another way, rather than by normal fusion.
    pub special: bool,
}

/// The demons the Compendium can hold, by ID below `count`: every one the game uses but the
/// two party members who aren't fused (marked special, without a special fusion).
pub fn read(nkm: &[u8], unite: &[u8], count: usize) -> Result<HashMap<u16, DemonBase>> {
    let unite = tables::tbcr(unite)?;
    let Some(fusions) = unite.get(SPECIAL_FUSIONS) else {
        bail!("the fusion table has no special fusions");
    };
    if fusions.row_size != SPECIAL_FUSION_SIZE {
        bail!(
            "the special fusions have rows of {} bytes",
            fusions.row_size
        );
    }
    let fused: HashSet<u16> = fusions
        .rows
        .iter()
        .map(|r| u16::from_le_bytes([r[SPECIAL_FUSION_RESULT], r[SPECIAL_FUSION_RESULT + 1]]))
        .collect();
    let nkm = tables::tbcr(nkm)?;
    let Some(rows) = nkm.first() else {
        bail!("the demon table has no tables");
    };
    if rows.row_size != row::SIZE || rows.rows.len() < count {
        bail!(
            "the demon table has {} rows of {} bytes",
            rows.rows.len(),
            rows.row_size
        );
    }
    let mut out = HashMap::new();
    for (id, r) in rows.rows.iter().take(count).enumerate() {
        let u32_at = |at: usize| u32::from_le_bytes(r[at..at + 4].try_into().expect("four bytes"));
        let i32_at = |at: usize| i32::from_le_bytes(r[at..at + 4].try_into().expect("four bytes"));
        if u32_at(row::ID) as usize != id {
            bail!(
                "the demon table's row {id} is for demon {}",
                u32_at(row::ID)
            );
        }
        let id = id as u16;
        if r[row::USED] != 1 || (r[row::SPECIAL] != 0 && !fused.contains(&id)) {
            continue;
        }
        let clamp = |v: u32| v.min(u16::MAX as u32) as u16;
        out.insert(
            id,
            DemonBase {
                id,
                race: r[row::RACE] as u16,
                level: clamp(u32_at(row::LEVEL)),
                stats: row::STATS.map(|at| clamp(u32_at(at))),
                skills: (0..8)
                    .map(|i| clamp(u32_at(row::SKILLS + i * 4)))
                    .filter(|&s| s != 0)
                    .collect(),
                innate: clamp(u32_at(row::INNATE)),
                affinities: std::array::from_fn(|i| clamp(u32_at(row::AFFINITIES + i * 4))),
                potentials: std::array::from_fn(|i| {
                    i32_at(row::POTENTIALS + i * 4).clamp(i16::MIN as i32, i16::MAX as i32) as i16
                }),
                special: r[row::NOT_NORMAL_FUSION] != 0,
            },
        );
    }
    Ok(out)
}

/// `NKMBaseTable` and `UniteTable` as the game lays them out, holding `demons`, for tests.
/// Demons not given are rows marked unused; `party` are marked special with no fusion.
pub fn build(demons: &[DemonBase], party: &[u16], rows: usize) -> (Vec<u8>, Vec<u8>) {
    let table: Vec<Vec<u8>> = (0..rows as u32)
        .map(|id| {
            let mut r = vec![0u8; row::SIZE];
            r[row::ID..row::ID + 4].copy_from_slice(&id.to_le_bytes());
            let put = |r: &mut Vec<u8>, at: usize, v: u32| {
                r[at..at + 4].copy_from_slice(&v.to_le_bytes())
            };
            if let Some(d) = demons.iter().find(|d| d.id as u32 == id) {
                r[row::USED] = 1;
                r[row::RACE] = d.race as u8;
                put(&mut r, row::LEVEL, d.level as u32);
                for (at, v) in row::STATS.iter().zip(d.stats) {
                    put(&mut r, *at, v as u32);
                }
                for (i, s) in d.skills.iter().enumerate() {
                    put(&mut r, row::SKILLS + i * 4, *s as u32);
                }
                put(&mut r, row::INNATE, d.innate as u32);
                for (i, a) in d.affinities.iter().enumerate() {
                    put(&mut r, row::AFFINITIES + i * 4, *a as u32);
                }
                for (i, p) in d.potentials.iter().enumerate() {
                    put(&mut r, row::POTENTIALS + i * 4, *p as i32 as u32);
                }
                r[row::NOT_NORMAL_FUSION] = d.special as u8;
                r[row::SPECIAL] = d.special as u8;
            } else if party.contains(&(id as u16)) {
                r[row::USED] = 1;
                r[row::NOT_NORMAL_FUSION] = 1;
                r[row::SPECIAL] = 1;
            } else {
                put(&mut r, row::LEVEL, 1);
            }
            r
        })
        .collect();
    let nkm = tables::build_tbcr(0x25, &[(row::SIZE, table)]);
    let fusions: Vec<Vec<u8>> = demons
        .iter()
        .filter(|d| d.special)
        .enumerate()
        .map(|(i, d)| {
            let mut r = vec![0u8; SPECIAL_FUSION_SIZE];
            r[..2].copy_from_slice(&(i as u16).to_le_bytes());
            r[SPECIAL_FUSION_RESULT..].copy_from_slice(&d.id.to_le_bytes());
            r
        })
        .collect();
    let mut unite: Vec<(usize, Vec<Vec<u8>>)> = vec![(4, vec![]); 4];
    unite.push((SPECIAL_FUSION_SIZE, fusions));
    (nkm, tables::build_tbcr(0x25, &unite))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn demon(id: u16, special: bool) -> DemonBase {
        DemonBase {
            id,
            race: 3,
            level: 10 + id,
            stats: [50, 40, 9, 8, 7, 6, 5],
            skills: vec![10, 20],
            innate: 500,
            affinities: [100; AFFINITY_COUNT],
            potentials: [-3, 0, 0, 2, -3, 2, 0, 0, 0, 2, 1, 1],
            special,
        }
    }

    #[test]
    fn reads_what_it_builds() {
        let demons = [demon(1, false), demon(4, true)];
        let (nkm, unite) = build(&demons, &[5], 8);
        let got = read(&nkm, &unite, 8).unwrap();
        // Unused rows and the party member that isn't fused are left out.
        assert_eq!(got.len(), 2);
        assert_eq!(got[&1], demons[0]);
        assert_eq!(got[&4], demons[1]);
        assert!(read(&nkm, &unite, 9).is_err());
    }
}
