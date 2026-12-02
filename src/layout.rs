//! Where things are in a decrypted game save.
//!
//! Offsets are from the start of the decrypted file, hash included, as the existing notes give
//! them. They only hold while the file is the size below and the game's data starts at
//! [`PAYLOAD_AT`]; [`crate::game::GameSave::check_layout`] makes sure of both before anything
//! is read or changed.
//!
//! Most offsets come from the notes published with Kadishutu (`docs/GameSave.md` and
//! `docs/SaveSchema.md`), where each is marked verified or inferred; the player's stat block,
//! experience, level and names agree with Aogami's offsets too. A field is marked
//! [`Confidence::Verified`] here only if those notes say it was seen in a real save. Nothing
//! here has been tried in the game by this project yet: see `SCOPE.md`.

/// The size of a game save, encrypted or not.
pub const GAME_SAVE_SIZE: usize = 0x6dc90;
/// The size of the system save (settings shared by every slot).
pub const SYS_SAVE_SIZE: usize = 0x12e0;
/// The class a game save is written from, and where the game's own data starts after it.
pub const GAME_CLASS: &str = "SaveObject";
pub const PAYLOAD_AT: usize = 0x4d0;
pub const SYS_CLASS: &str = "SystemSaveObject";
pub const SYS_PAYLOAD_AT: usize = 0x4d6;
/// A second, smaller settings file, `SysSaveLocal.sav`. Not understood.
pub const LOCAL_SAVE_SIZE: usize = 0xc20;
pub const LOCAL_CLASS: &str = "SystemLocalSaveObject";
pub const LOCAL_PAYLOAD_AT: usize = 0x4db;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ty {
    U8,
    U16,
    U32,
    U64,
    /// UTF-16 text in a fixed number of bytes, ended by a NUL if shorter.
    Utf16(usize),
    /// Raw bytes, shown in hexadecimal.
    Bytes(usize),
}

impl Ty {
    pub fn size(self) -> usize {
        match self {
            Ty::U8 => 1,
            Ty::U16 => 2,
            Ty::U32 => 4,
            Ty::U64 => 8,
            Ty::Utf16(n) | Ty::Bytes(n) => n,
        }
    }

    /// The largest number the field holds, for number fields.
    pub fn max(self) -> Option<u64> {
        match self {
            Ty::U8 => Some(u8::MAX as u64),
            Ty::U16 => Some(u16::MAX as u64),
            Ty::U32 => Some(u32::MAX as u64),
            Ty::U64 => Some(u64::MAX),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Confidence {
    /// Seen in real saves by those who published it.
    Verified,
    /// Consistent with what is known, not proven.
    Inferred,
}

#[derive(Clone, Copy, Debug)]
pub struct FieldDef {
    /// The name the command-line tool knows it by.
    pub key: &'static str,
    pub label: &'static str,
    pub offset: usize,
    pub ty: Ty,
    pub confidence: Confidence,
    /// Whether the tools offer to change it. Fields the game derives or overwrites, and fields
    /// whose meaning isn't settled, are read only.
    pub editable: bool,
    pub note: &'static str,
}

impl FieldDef {
    pub fn end(&self) -> usize {
        self.offset + self.ty.size()
    }
}

use Confidence::{Inferred, Verified};

const fn field(
    key: &'static str,
    label: &'static str,
    offset: usize,
    ty: Ty,
    confidence: Confidence,
    editable: bool,
    note: &'static str,
) -> FieldDef {
    FieldDef {
        key,
        label,
        offset,
        ty,
        confidence,
        editable,
        note,
    }
}

/// The single values known so far, in file order.
#[rustfmt::skip]
pub const FIELDS: &[FieldDef] = &[
    field("save_name", "Name on the load screen", 0x4d8, Ty::Utf16(16), Verified, false,
        "The game copies the first name here whenever it saves."),
    field("save_time", "Time saved", 0x4f4, Ty::U64, Verified, false,
        "An Unreal FDateTime: 100 ns ticks since 1 January 0001."),
    field("difficulty", "Difficulty", 0x4fc, Ty::U8, Verified, false,
        "0 Safety, 1 Casual, 2 Normal, 3 Hard. Read only: whether the game takes a change \
         here hasn't been tried."),
    field("cycles_copy", "Cycles (header copy)", 0x502, Ty::U8, Verified, false,
        "Kept equal to `cycles`."),
    field("endings_copy", "Endings (header copy)", 0x503, Ty::U8, Verified, false,
        "Kept equal to `endings`."),
    field("location", "Location on the load screen", 0x524, Ty::U32, Inferred, false, ""),
    field("cleared", "Cleared", 0x528, Ty::U8, Inferred, false, ""),
    field("dlc", "DLC flags", 0x529, Ty::U8, Verified, false,
        "The game sets these from the DLC installed when it starts."),
    field("canon", "Canon", 0x53a, Ty::U8, Verified, false,
        "1 Creation, 2 Vengeance. Read only: the canon is a whole route, not a setting."),
    field("play_time", "Play time (seconds)", 0x5d0, Ty::U32, Verified, true, ""),
    field("hp_natural", "HP (natural)", 0x988, Ty::U16, Verified, false,
        "Natural stats are the level's own plus points assigned. The game recalculates them \
         from its tables after a New Testament Tablet."),
    field("mp_natural", "MP (natural)", 0x98a, Ty::U16, Verified, false, ""),
    field("st_natural", "Strength (natural)", 0x98c, Ty::U16, Verified, false, ""),
    field("vi_natural", "Vitality (natural)", 0x98e, Ty::U16, Verified, false, ""),
    field("ma_natural", "Magic (natural)", 0x990, Ty::U16, Verified, false, ""),
    field("ag_natural", "Agility (natural)", 0x992, Ty::U16, Verified, false, ""),
    field("lu_natural", "Luck (natural)", 0x994, Ty::U16, Verified, false, ""),
    field("hp_bonus", "HP (bonuses)", 0x998, Ty::U16, Verified, false,
        "Bonuses are from Balms. Natural plus bonuses is the current value."),
    field("mp_bonus", "MP (bonuses)", 0x99a, Ty::U16, Verified, false, ""),
    field("st_bonus", "Strength (bonuses)", 0x99c, Ty::U16, Verified, false, ""),
    field("vi_bonus", "Vitality (bonuses)", 0x99e, Ty::U16, Verified, false, ""),
    field("ma_bonus", "Magic (bonuses)", 0x9a0, Ty::U16, Verified, false, ""),
    field("ag_bonus", "Agility (bonuses)", 0x9a2, Ty::U16, Verified, false, ""),
    field("lu_bonus", "Luck (bonuses)", 0x9a4, Ty::U16, Verified, false, ""),
    field("hp_max", "Max HP", 0x9a8, Ty::U16, Verified, true,
        "Natural plus bonuses plus what skills add: Rooted Soul +30, Life Spring about 15%. A \
         change goes into the bonuses; what skills add is left as it is."),
    field("mp_max", "Max MP", 0x9aa, Ty::U16, Verified, true, ""),
    field("st", "Strength", 0x9ac, Ty::U16, Verified, true,
        "Natural plus bonuses, in every real save. Changing it changes the bonuses, as a Balm \
         does."),
    field("vi", "Vitality", 0x9ae, Ty::U16, Verified, true, ""),
    field("ma", "Magic", 0x9b0, Ty::U16, Verified, true, ""),
    field("ag", "Agility", 0x9b2, Ty::U16, Verified, true, ""),
    field("lu", "Luck", 0x9b4, Ty::U16, Verified, true, ""),
    field("hp", "HP", 0x9bc, Ty::U16, Verified, false,
        "Current HP. The game restores or clamps it."),
    field("mp", "MP", 0x9be, Ty::U16, Verified, false, ""),
    field("exp", "Experience", 0x9c0, Ty::U64, Verified, false,
        "Not the total: in real saves it is 38,890 at level 67 and 9,722 at level 74, so it \
         looks like experience within the level."),
    field("level", "Level", 0x9c8, Ty::U16, Verified, false,
        "Changing it leaves the natural stats at the old level's."),
    field("stat_points", "Stat points", 0x9ca, Ty::U16, Verified, false,
        "Published as points waiting to be assigned, but in real saves it grows with level \
         (0 at level 3, 1 at level 4, 98 at level 74), so it looks like the points granted \
         so far."),
    field("first_name", "First name", 0x9d0, Ty::Utf16(16), Verified, false, ""),
    field("last_name", "Last name", 0x9e8, Ty::Utf16(16), Verified, false, ""),
    field("full_name", "Full name", 0xa10, Ty::Utf16(40), Verified, false, ""),
    field("innate_skill", "Innate skill", 0xb50, Ty::U16, Verified, false, ""),
    field("max_stock", "Demon stock (as last kept)", 0x3d31, Ty::U8, Verified, false,
        "Not the game's limit: the game works it out from the Divine Garrison miracles when \
         a save loads. Slot 6 keeps 16 here; the game shows 18."),
    field("macca", "Macca", 0x3d32, Ty::U32, Verified, true,
        "The game's own cap hasn't been checked."),
    field("glory", "Glory", 0x3d4a, Ty::U32, Verified, true,
        "The game's own cap hasn't been checked."),
    field("magatsuhi", "Magatsuhi gauge", 0x3ece, Ty::U16, Inferred, false, "0 to 100."),
    field("last_leyline", "Last Leyline Fount", 0x68c5, Ty::U8, Verified, false,
        "An invalid fount sends the game back to the title screen."),
    field("alignment", "Vengeance alignment choices", 0x69cf5, Ty::Bytes(8), Verified, false,
        "A bit per choice."),
    field("cycles", "Cycles", 0x6a08a, Ty::U8, Verified, false, "The game caps it at 99."),
    field("endings", "Endings reached", 0x6a08b, Ty::U8, Verified, false, "A bit per ending."),
];

pub fn field_named(key: &str) -> Option<&'static FieldDef> {
    FIELDS.iter().find(|f| f.key == key)
}

/// The fields a change to which has loaded in the game with the new value. `docs/FORMAT.md`
/// lists each try. The app will offer only these; the command-line tool can change any
/// editable field, to try it, and says when one hasn't been tried.
/// The stats share one mechanism (the bonuses take the difference): the five tried together,
/// Max HP and MP after.
pub const TRIED: &[&str] = &[
    "macca", "glory", "hp_max", "mp_max", "st", "vi", "ma", "ag", "lu",
];

pub fn tried(key: &str) -> bool {
    TRIED.contains(&key)
}

/// The demons: a table of records, an empty one with ID 0xffff.
pub mod demon {
    use super::Ty;

    pub const TABLE: usize = 0xb60;
    pub const SIZE: usize = 0x1a8;
    /// In Vengeance; the original Shin Megami Tensei V had 24.
    pub const COUNT: usize = 30;
    pub const EMPTY_ID: u16 = 0xffff;

    /// Fields inside a record, from its start.
    pub const FIELDS: &[(&str, usize, Ty)] = &[
        ("natural stats", 0x00, Ty::Bytes(16)),
        ("stat bonuses", 0x10, Ty::Bytes(16)),
        ("current stats", 0x20, Ty::Bytes(16)),
        ("friendship", 0x44, Ty::U32),
        ("summoned", 0x60, Ty::U8),
        ("hp", 0x64, Ty::U16),
        ("mp", 0x66, Ty::U16),
        ("exp", 0x68, Ty::U64),
        ("level", 0x70, Ty::U16),
        ("id", 0x72, Ty::U16),
        ("skills", 0x78, Ty::Bytes(64)),
        ("affinities", 0x108, Ty::Bytes(64)),
        ("potentials", 0x180, Ty::Bytes(24)),
        ("innate skill", 0x198, Ty::U32),
    ];

    pub const LEVEL: usize = 0x70;
    pub const EXP: usize = 0x68;
    pub const ID: usize = 0x72;
    /// Three blocks of 8 u16 (HP, MP, Strength, Vitality, Magic, Agility, Luck, unused): the
    /// natural stats, the bonuses, and the totals. In real saves the total is always natural
    /// plus bonuses, apart from HP and MP raised by passive skills.
    pub const NATURAL_STATS: usize = 0x00;
    pub const BONUS_STATS: usize = 0x10;
    pub const CURRENT_STATS: usize = 0x20;
    pub const STAT_NAMES: [&str; 7] = [
        "HP", "MP", "Strength", "Vitality", "Magic", "Agility", "Luck",
    ];
    /// The stats the editor changes: all seven, each through its bonuses. HP and MP have what
    /// passive skills add on top, which is left as it is.
    pub const EDITABLE_STATS: std::ops::RangeInclusive<usize> = 0..=6;
    pub const SKILLS: usize = 0x78;
    pub const SKILL_COUNT: usize = 8;
    /// Where the affinities a Compendium entry copies start, and the potentials.
    pub const AFFINITIES_FROM: usize = 0x110;
    pub const POTENTIALS: usize = 0x180;
    pub const INNATE: usize = 0x198;
}

/// The Nahobino's skills: 8 × (u32 how learned, u32 skill ID), 0 for an empty slot. A demon
/// has the same at [`demon::SKILLS`] in its record.
pub const NAHOBINO_SKILLS: usize = 0xa38;
pub const SKILL_SLOTS: usize = 8;

/// The Demon Compendium: an entry per demon ID, at `TABLE + id * SIZE`, all zero until the
/// demon is registered. Summoning from the Compendium gives the demon as its entry has it.
pub mod compendium {
    pub const TABLE: usize = 0x18272;
    pub const SIZE: usize = 0xe0;
    /// Demon IDs 0 to 394; Eisheth, 394, is the last that can be registered.
    pub const COUNT: usize = 395;
    /// 8 × u16, as in a demon's record: HP, MP, Strength, Vitality, Magic, Agility, Luck.
    pub const NATURAL_STATS: usize = 0x00;
    /// 8 × u16. An entry has no totals: a demon summoned from it has natural plus bonuses.
    pub const BONUS_STATS: usize = 0x10;
    /// 8 × u16 skill IDs, without how each was learned.
    pub const SKILLS: usize = 0x40;
    pub const EXP: usize = 0x50;
    pub const LEVEL: usize = 0x54;
    pub const POTENTIALS: usize = 0x90;
    pub const INNATE: usize = 0xc2;
    /// Affinities, 28 × u16: as a demon's record has them from `demon::AFFINITIES_FROM`.
    pub const AFFINITIES: usize = 0x58;
    pub const AFFINITIES_LEN: usize = 0x38;
    /// Always 1.
    pub const ONE: usize = 0x56;
    /// A stamp, 4 to 8 in real saves, rising over a playthrough: not the game's version, nor
    /// the level, nor the number of skills. The game reads every value seen, and keeps it when
    /// it updates a registration.
    pub const STAMP: usize = 0x57;
    /// The demon's own ID, as a u16.
    pub const ID: usize = 0xc5;
    /// Counters the entry copies from the demon's record, which rise in battle without a
    /// level up; what they count isn't known. A u32 at `+0x20` (from `+0x40`), a byte at
    /// `+0x28` (from `+0x48`) and a byte at `+0xc1` (from `+0x160`).
    pub const COUNTERS: [(usize, usize, usize); 3] =
        [(0x20, 0x40, 4), (0x28, 0x48, 1), (0xc1, 0x160, 1)];

    /// What an entry copies from the demon's record, as (entry offset, record offset,
    /// length): everything but the skills (which drop how each was learned), the two fixed
    /// bytes and the ID. Found in saves from before and after the game registered demons and
    /// updated their registrations.
    pub const FROM_RECORD: [(usize, usize, usize); 6] = [
        (NATURAL_STATS, super::demon::NATURAL_STATS, 0x20),
        (EXP, super::demon::EXP, 4),
        (LEVEL, super::demon::LEVEL, 2),
        (AFFINITIES, super::demon::AFFINITIES_FROM, AFFINITIES_LEN),
        (POTENTIALS, super::demon::POTENTIALS, 0x18),
        (INNATE, super::demon::INNATE, 2),
    ];
}

/// Miman found: a bit per Miman, set once found. The save keeps no count; the game counts the
/// bits. Five map areas of 50 bits each, as the game's `MimanData` gives them, in the 32
/// bytes from `TABLE` (the bits after them are something else). The game has 200 Miman, as
/// Gustave's 40 rewards, every 5 to 200, show, so 50 of the 250 bits are never set; which
/// isn't known. Finding one also gives 5 Glory, which the save keeps in Glory as usual.
pub mod miman {
    pub const TABLE: usize = 0x62f2;
    pub const BITS: usize = 250;
    pub const TOTAL: u64 = 200;
}

/// Miracles: a byte per miracle ID. In real saves only 0 (not available), `SEEN` (available
/// to buy) and `LEARNED` occur, and a miracle is learned only with its prerequisite learned.
pub mod miracles {
    pub const TABLE: usize = 0x3d4e;
    pub const COUNT: usize = 146;
    pub const BOUGHT: u8 = 0x01;
    pub const SEEN: u8 = 0x02;
    pub const ENABLED: u8 = 0x04;
    pub const LEARNED: u8 = BOUGHT | SEEN | ENABLED;
}

/// After the demon table: which demons are in the party menu and summoned.
pub const PARTY_ORDER: usize = 0x3d10;
pub const SUMMONED: usize = 0x3d2e;

/// The Nahobino's stats that are natural plus bonuses: each total's key, and where its
/// natural part and bonus part are, as offsets back from the total.
pub mod stats {
    /// Max HP and MP are natural plus bonuses plus what skills add (Rooted Soul +30, Life and
    /// Mana Spring about 15%); the others are natural plus bonuses.
    pub const TOTALS: [&str; 7] = ["hp_max", "mp_max", "st", "vi", "ma", "ag", "lu"];
    /// The total is `NATURAL_BACK` bytes after the natural part and `BONUS_BACK` after the bonus.
    pub const NATURAL_BACK: usize = 0x20;
    pub const BONUS_BACK: usize = 0x10;
    /// The most the editor lets a stat be. The game's own cap hasn't been checked.
    pub const MAX: u64 = 999;
}

/// Items: one byte per item ID, the amount held.
pub mod items {
    pub const TABLE: usize = 0x4c72;
    pub const COUNT: usize = 0x380;

    /// What kind of item an ID is. The ranges come from the game's item table, as Kadishutu
    /// published them.
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub enum Kind {
        Consumable,
        /// At most one; a second byte marks it new, seen or used.
        Essence,
        Relic,
        KeyItem,
        Unused,
    }

    pub fn kind(id: usize) -> Kind {
        match id {
            1..=220 => Kind::Consumable,
            221..=615 => Kind::Essence,
            616..=655 | 856..=895 => Kind::Relic,
            656..=855 => Kind::KeyItem,
            _ => Kind::Unused,
        }
    }

    impl Kind {
        pub fn label(self) -> &'static str {
            match self {
                Kind::Consumable => "Consumable",
                Kind::Essence => "Essence",
                Kind::Relic => "Relic",
                Kind::KeyItem => "Key item",
                Kind::Unused => "Unused",
            }
        }

        /// Whether the editor offers to change how many are held. Essences have a second
        /// byte to keep in step, and key items tie into the story.
        pub fn editable(self) -> bool {
            matches!(self, Kind::Consumable | Kind::Relic)
        }
    }

    /// The most the editor lets an amount be where the game's own limit isn't known.
    pub const MAX: u64 = 99;

    /// An essence's status byte, at [`METADATA`] + its ID. In real saves only four
    /// combinations of amount and status occur: (0, 0) never found; (1, `NEW`) held, not yet
    /// looked at; (1, `NEW | SEEN`) held; (0, `NEW | SEEN | USED`) used in a fusion. A used
    /// essence got again is (1, `NEW | SEEN | USED`).
    pub mod essence {
        pub const NEW: u8 = 0x02;
        pub const SEEN: u8 = 0x04;
        pub const USED: u8 = 0x10;
    }
    /// A byte per item ID after the amounts. For essences it marks them new, seen or used;
    /// for other items it isn't understood.
    pub const METADATA: usize = TABLE + COUNT;
}

/// Quests: 224 records of 26 bytes.
pub mod quests {
    pub const TABLE: usize = 0x59d52;
    pub const SIZE: usize = 26;
    pub const COUNT: usize = 224;
}

/// Everything known about where an offset is, for the tools that compare saves.
pub fn describe(offset: usize) -> String {
    if offset < crate::container::HASH_LEN {
        return "hash".into();
    }
    if offset < crate::container::HASHED_FROM {
        return "unhashed prefix".into();
    }
    if offset < PAYLOAD_AT {
        return "GVAS header".into();
    }
    if let Some(f) = FIELDS
        .iter()
        .find(|f| (f.offset..f.end()).contains(&offset))
    {
        return f.key.into();
    }
    let demons = demon::TABLE..demon::TABLE + demon::SIZE * demon::COUNT;
    if demons.contains(&offset) {
        let slot = (offset - demon::TABLE) / demon::SIZE;
        let inner = (offset - demon::TABLE) % demon::SIZE;
        let name = demon::FIELDS
            .iter()
            .find(|(_, at, ty)| (*at..*at + ty.size()).contains(&inner))
            .map(|(name, _, _)| format!(" ({name})"))
            .unwrap_or_default();
        return format!("demon slot {slot} +{inner:#x}{name}");
    }
    if (PARTY_ORDER..PARTY_ORDER + 30).contains(&offset) {
        return "party order".into();
    }
    if (SUMMONED..SUMMONED + 3).contains(&offset) {
        return "summoned demons".into();
    }
    if (items::TABLE..items::METADATA).contains(&offset) {
        return format!("item #{} amount", offset - items::TABLE);
    }
    if (items::METADATA..items::METADATA + items::COUNT).contains(&offset) {
        return format!("item #{} metadata", offset - items::METADATA);
    }
    let entries = compendium::TABLE..compendium::TABLE + compendium::SIZE * compendium::COUNT;
    if entries.contains(&offset) {
        let id = (offset - compendium::TABLE) / compendium::SIZE;
        let inner = (offset - compendium::TABLE) % compendium::SIZE;
        return format!("compendium #{id} +{inner:#x}");
    }
    let quests = quests::TABLE..quests::TABLE + quests::SIZE * quests::COUNT;
    if quests.contains(&offset) {
        let q = (offset - quests::TABLE) / quests::SIZE;
        return format!("quest #{q} +{:#x}", (offset - quests::TABLE) % quests::SIZE);
    }
    "unknown".into()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fields_are_in_order_and_inside_the_file() {
        for pair in FIELDS.windows(2) {
            assert!(
                pair[0].end() <= pair[1].offset,
                "{} overlaps {}",
                pair[0].key,
                pair[1].key
            );
        }
        assert!(FIELDS.last().unwrap().end() <= GAME_SAVE_SIZE);
    }

    // The tables meet where the notes say, without overlapping.
    const _: () = assert!(demon::TABLE + demon::SIZE * demon::COUNT == PARTY_ORDER);
    const _: () = assert!(items::METADATA + items::COUNT <= quests::TABLE);
    const _: () = assert!(FIELDS[0].offset >= PAYLOAD_AT);
    const _: () =
        assert!(compendium::TABLE + compendium::SIZE * compendium::COUNT <= quests::TABLE);
}
