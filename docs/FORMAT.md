# Save format notes

What is known about the PC save format of Shin Megami Tensei V: Vengeance, and where it came
from. Offsets are into the **decrypted** file, hash included.

Nearly all of this was found by others and published with their editors:

- **Kadishutu** (fnr1r, continued by Nyquis; Apache-2.0): `docs/GameSave.md`,
  `docs/SaveSchema.md` and `docs/SysSave.md`, which mark each offset verified or inferred.
- **Aogami** (zmbkilla; after supremetakoyaki's Shin Megami Tensei V editor): the
  encryption key, and offsets for the player and items.

The code in this repository is written from these notes, not copied from either editor.
Where this project has checked something itself, the table at the end says so.

## The saves folder

`%APPDATA%\SEGA\SMT5V\Steam\<Steam user ID>\`; under Proton, the same path inside
`steamapps/compatdata/1875830/pfx`. The folder name is the Steam account ID, which
`steam_autocloud.vdf` in the folder repeats: Steam Auto-Cloud keeps the folder.

| File | Size | Save class | Game's data starts |
| --- | --- | --- | --- |
| `GameSave01.sav` to `GameSave20.sav`, one per slot | 449,680 bytes (`0x6dc90`) | `SaveObject` | `0x4d0` |
| `SysSave.sav`: settings | 4,832 bytes (`0x12e0`) | `SystemSaveObject` | `0x4d6` |
| `SysSaveLocal.sav`: not understood | 3,104 bytes (`0xc20`) | `SystemLocalSaveObject` | `0x4db` |

All three are encrypted and hashed the same way. The editor tells them apart by size and save
class, not by name. In the saves seen, the slots are numbered from 01; there is no
`GameSave00.sav`.

## Encryption

The whole file is AES-256 in ECB mode with no padding, keyed with the ASCII text
`0123456789abcdef0123456789abcdef`.

## The decrypted file

| Range | Contents |
| --- | --- |
| `0x00..0x14` | SHA-1 of `0x40` to the end |
| `0x14..0x40` | Not hashed; not understood |
| `0x40..` | Unreal Engine 4.27 save header (`GVAS`): save game version 2, package version 522, engine version and branch, 55 custom versions, then the save class name |
| after the class name | The game's own data, written by the game itself: no Unreal property tags, no `None` terminator. Read by offset |

The header ends exactly at `0x4d0` when the branch is `++UE4+Release-4.27` and the class
`SaveObject`, which matches the published offset. The editor checks where the data starts
in each save before it reads anything by offset.

## Game save layout

| Range | Contents | Confidence (as published) |
| --- | --- | --- |
| `0x4d8` | Load-screen name, UTF-16, 16 bytes; the game copies the first name here on saving | verified |
| `0x4f4` | Time saved, Unreal `FDateTime` (100 ns ticks since 0001-01-01) | verified |
| `0x4fc` | Difficulty: 0 Safety, 1 Casual, 2 Normal, 3 Hard | verified |
| `0x502`, `0x503` | Copies of cycles and endings | verified |
| `0x53a` | Canon: 1 Creation, 2 Vengeance | verified (here, see below) |
| `0x5d0` | Play time, seconds, u32 | verified |
| `0x988..0x9b8` | Nahobino stats: natural, bonuses, current; 8 u16 each (HP, MP, St, Vi, Ma, Ag, Lu, unused) | verified |
| `0x9bc`, `0x9be` | Current HP and MP | verified |
| `0x9c0` | Experience, u64; not the total (see below) | verified |
| `0x9c8` | Level, u16 | verified |
| `0x9ca` | Published as unassigned stat points, u16; grows with level (see below) | verified |
| `0x9d0`, `0x9e8`, `0xa10` | First, last and full name, UTF-16 | verified |
| `0xa38..0xa78` | Nahobino skills: 8 × (u32 how learned, u32 skill ID) | verified |
| `0xb50` | Nahobino innate skill | verified |
| `0xb60..0x3d10` | Demons: 30 records of `0x1a8` bytes; ID `0xffff` is an empty record | verified |
| `0x3d10` | Party menu order, 30 bytes | verified |
| `0x3d2e` | Summoned demons, 3 bytes | verified |
| `0x3d31` | Demon stock as last kept: not the game's limit, which it works out from the Divine Garrison miracles when a save loads | checked here |
| `0x3d32` | Macca, u32 | verified |
| `0x3d4a` | Glory, u32 | verified |
| `0x3d4e` | Miracles: a byte per miracle ID (146): 0 not available, `0x02` available, `0x07` learned (bought, seen, enabled) | checked here |
| `0x4c72..0x4ff2` | Item amounts, a byte per item ID | verified |
| `0x4ff2..0x5372` | A byte per item ID; for essences, new (`0x02`), seen (`0x04`) and used (`0x10`) bits | checked here for essences |
| `0x18272` | Demon Compendium: an entry of 224 bytes per demon ID (0 to 394), all zero until registered. See below | checked here |
| `0x59d52` | Quests: 224 × 26 bytes | inferred |
| `0x62f2` | Miman found: a bit per Miman, five map areas of 50 bits (32 bytes); no count is kept. See below | checked here |
| `0x68c5` | Last Leyline Fount; an invalid one sends the game to the title screen | verified |
| `0x69cf5..0x69cfd` | Vengeance alignment choices, a bit each | verified |
| `0x6a08a`, `0x6a08b` | Cycles and endings | verified |

Demon record, from its start: stats as for the Nahobino (`0x00`, `0x10`, `0x20`), friendship
`0x44`, summoned `0x60`, HP and MP `0x64`, experience `0x68`, level `0x70`, ID `0x72`, skills
`0x78` (8 × 8 bytes, as for the Nahobino), affinities `0x108`, potentials `0x180`, innate skill
`0x198`.

Aogami's offsets agree with these for the player's stats, experience, level and names. Its
offsets for Macca, Glory and items don't: they appear to assume the original game's table of
24 demons rather than Vengeance's 30. Kadishutu's are used here.

## Checked against real saves

One player's 20 Canon of Creation slots (levels 4 to 74, 31 minutes to 21 hours of play,
Normal), one Canon of Vengeance slot (level 3, Hard, 4 minutes in), and both settings files:

- All decrypt and encrypt back byte for byte; every hash matches; every header writes back
  byte for byte, with engine `4.27.2-0+++UE4+Release-4.27`, save game version 2, package
  version 522 and 55 custom versions, as published.
- Every game save is 449,680 bytes with its data at `0x4d0`.
- Read at the published offsets: names, level, difficulty, play time, save time (it matches
  the file's own time), stats that rise with level, Macca, Glory, a demon count equal to the
  demon stock (`0x3d31`), and item amounts all look right.
- `0x9ca` is 1 at level 4, 24 at 24, 45 at 36, 85 at 67 and 98 at 74. That fits a total of
  points granted (a point a level, and more from story events), not points waiting to be
  assigned, which a player would normally have spent. The editor keeps it read only.
- `0x9c0` is 38,890 at level 67 and 9,722 at level 74: not the total experience. Probably
  experience within the current level.
- The save time at `0x4f4` is the local time of the computer that saved.
- Strength, Vitality, Magic, Agility and Luck at `0x9ac`–`0x9b4` are always the natural value
  (`0x98c`–`0x994`) plus the bonuses (`0x99c`–`0x9a4`), in all 21 saves. Max HP and MP at
  `0x9a8` and `0x9aa` are not: they also have what the Nahobino's passive skills add. Rooted
  Soul adds 30 to each (every save that has it, none without), and Life Spring and Mana Spring
  about 15% of natural plus bonuses plus that 30 (slot 4: MP 318 + 20 + 30, + 55 = 423; slot
  5: HP 457 + 30, + 73 = 560). No miracle raises them.
- `0x53a` is `1` in every Creation save and `2` in the Vengeance save: it is the canon.
  `0x69ca2`, published as splitting the same way, is `0xf0` in the Vengeance save but goes
  from `0x28` to `0x2f` within Creation, so it is story progress, not the canon.
- `0x4fc` is `3` in the Hard save and `2` in the Normal ones, as published. The bytes at
  `0x28`, published as a second value that changes with difficulty, are `dce0b640` in every
  save, Hard and Normal alike; they are in the unhashed prefix and their meaning is unknown.
- A demon's stats (record `+0x00` natural, `+0x10` bonuses, `+0x20` totals) are natural plus
  bonuses in all 155 demons in the 21 saves, apart from one demon's MP, 30% higher in two
  saves: a passive skill.
- Skills (`0xa38` for the Nahobino, `+0x78` in a demon's record): 8 × (u32 how learned, u32
  ID). In all 176 lists in 21 saves, skills are packed from the first slot, none twice, and
  every one is allowed by the game's `SkillData` for its holder, the Nahobino's all marked
  learned (1). A skill's name is row `ID − 1` of `SkillName`.
- Essences (IDs 221–615, 297 named): amount and status occur in only four pairs in 5,959
  essence slots: (0, `0x00`) never found, (1, `0x02`) held and new, (1, `0x06`) held, and
  (0, `0x16`) used. No essence is seen but not held without having been used. Unused IDs
  are all zero.
- Miracles: in 21 saves only 0, `0x02` and `0x07` occur, on the 89 IDs ever set, all named;
  777 learned, every one with its prerequisite (from the game's `GodParameterDataTable`)
  learned too. Demon stock (`0x3d31`) follows the Divine Garrison miracles learned (6, then
  +1, +1, +2, +2, +2, +2, +2, +3, +3 by their descriptions) up to VI; slot 6 has VII learned
  and keeps 16, but the game shows 18: it works the limit out from the miracles on loading.
- A Compendium entry, for the demon ID it is indexed by: natural stats (8 × u16) at `+0x00`,
  bonuses at `+0x10` (no totals: a summoned demon has natural plus bonuses), a counter (u32)
  at `+0x20`, a byte at `+0x28`, skill IDs (8 × u16, no learn type) at `+0x40`, experience
  (u32) at `+0x50`, level (u16) at `+0x54`, a byte at `+0x56` that is always 1, a byte at
  `+0x57` (4 to 8, rising over a playthrough), affinities (`0x38` bytes) at `+0x58`,
  potentials (`0x18` bytes) at `+0x90`, a byte at `+0xc1`, the innate skill (u16) at `+0xc2`
  and the demon ID (u16) at `+0xc5`.
- Everything but the skills' learn types, `+0x56`, `+0x57` and the ID is a copy of the demon's
  record: stats from `+0x00`, `+0x20` from `+0x40`, `+0x28` from `+0x48`, experience from
  `+0x68`, level from `+0x70`, affinities from `+0x110`, `+0xc1` from `+0x160`, potentials
  from `+0x180`, innate skill from `+0x198`. Record `+0x40` and `+0x160` rise in battle
  without a level up; what they count isn't known. So an entry falls behind its demon as it
  levels up, learns skills or fights, until the game updates the registration.
- Registering and updating: in saves from before and after fusing Girimekhala (ID 232), and
  before and after updating the registrations of nine demons in stock, the game wrote the
  entry as above. Updating keeps `+0x57`; a new entry gets the same as the other entries in
  the save. Of the entries for demons in stock with their stats, skills and level as the
  demon has them, 55 match what the editor writes byte for byte, and 4 differ only in the
  counters, the demon's having risen since. Recruiting a demon not yet registered registers
  it too. Around `0x180c8` some bits changed with the fusion, but not with the updates;
  what they map to isn't known, so they aren't written.
- Miman: saves from just before and after finding the 28th have 27 and 28 bits set from
  `0x62f2`, and finding it set bit 4 of `0x62f3`, gave 5 Glory, raised every demon's
  `+0x44` by 10, and cleared bits 6 and 7 of `0x80e7` (not understood). No byte holds the
  count. The game's `Map/MimanData` gives five areas (60 to 64) 50 each, and Gustave's
  `Facility/ShopTable` table 1 has 40 rewards, at every 5 Miman to 200. Bits from
  `0x6312` on come and go between saves, so they're something else.
- `0x9ca` is `0` at level 3, which with `1` at level 4 fits a point a level.

## The game's own files

The editor reads names and limits from the player's install: the packages in
`SMT5V/Project/Content/Paks`. They are Unreal Engine 4.27 packages, version 11, not
encrypted (no key, index not encrypted), with each file compressed with Oodle. Everything the
editor needs is in `pakchunk0-WindowsNoEditor.pak`. `src/gamedata/` has the layouts.

| File | What it holds |
| --- | --- |
| `L10N/en/Blueprints/Gamedata/BinTable/Item/ItemName` | 896 texts, one per item ID in order; unused IDs say `NOT USED:` |
| `L10N/en/Blueprints/Gamedata/BinTable/Common/CharacterName` | A text per character ID; a demon's ID in the save is its index |
| `Blueprints/Gamedata/BinTable/Item/ItemTable` | TBCR tables. Table 0, consumables (100-byte rows): ID at `+0x10`, limit at `+0x3a`. Table 3, key items (16-byte rows): ID at `+0`, limit at `+5` |
| `L10N/en/Blueprints/Gamedata/BinTable/Common/DevilRace` | A name per race; a demon's race is a byte in its `NKMBaseTable` row |
| `L10N/en/Blueprints/Gamedata/BinTable/Battle/Skill/SkillName` | A name per skill: row `n` is skill ID `n + 1` |
| `Blueprints/Gamedata/BinTable/Devil/NKMBaseTable` | Table 0, 1,201 rows of 464 bytes, row `n` for demon ID `n` (u32 at `+0x00`). See below |
| `Blueprints/Gamedata/BinTable/Unite/UniteTable` | Fusions. Table 1 the race chart (4-byte rows: two races, the result); table 4 the 62 special fusions (12-byte rows: index, four ingredient IDs, 0 for none, and the result, all u16) |

A demon's row in `NKMBaseTable`, as it is at its base level (u32 unless said):

| Offset | What |
| --- | --- |
| `+0x08` | Race (a byte, indexing `DevilRace`); the next byte is set for some demons, such as Zeus and Girimekhala |
| `+0x14` | Base level |
| `+0x18` | 1 for a demon the game uses, 0 for the rows named `NOT USED` (a byte) |
| `+0x30`, `+0x34` | HP and MP |
| `+0x40`–`+0x50` | Strength, Vitality, Magic, Agility, Luck |
| `+0x6a` | Set for a demon normal fusion can't make (a byte) |
| `+0x6b` | Set for special fusions, and for Tao and Yoko, who join the party and aren't fused (a byte) |
| `+0x84` | Eight skill IDs: the skills it has at its base level |
| `+0xb4` | (level, skill) pairs: skills it learns as it levels up |
| `+0x114` | Innate skill |
| `+0x118` | 28 affinities, as a Compendium entry has them (as u16) |
| `+0x188` | 12 potentials (i32), as the entry has them (as i16) |

Checked against 1,298 Compendium entries in real saves: affinities, potentials and innate
skill match every one; the base skills come first in all 564 at the base level; base stats
match 547 of those (the rest have a point more in a stat or two), and 23 entries the game
wrote for demons just recruited match what the editor writes byte for byte, but for the
stamp. Experience in an entry is what has been earned toward the next level, so 0 at the base
level. The Compendium holds 275 demons: every one used but Tao and Yoko. Abdiel and Nuwa
each have two rows, both used: the second of each is made by a special fusion from the first.

Checked against the game: the item names match the player's inventory and 894 of
Kadishutu's 896 (the other two, Marici's Essence and Conqueror's Emblem, are unused in its
list and named in the game now); the demons in a save are named as the game's menu names
them; and no amount in 21 real saves is over its item's limit.

## Tried in the game

| Change | Result |
| --- | --- |
| Macca, `0x3d32`: 360 to 500,000, in a slot at level 4 (Creation, Normal), written by `aogami-cli set` | Loaded with 500,000 Macca |
| Glory, `0x3d4a`: 105 to 9,999, and Macca 9,739 to 100,000, in a slot at level 24 (Creation, Normal) | Loaded with both |
| Macca and Glory, written by the app to slot 11 (level 33, Creation, Normal) | Loaded with both |
| Nahobino stats, raised by the app through the bonuses (`0x99c`–`0x9a4`, with the totals) | Loaded with the new stats |
| An item's amount changed, and an item not held added, by the app | Loaded with both |
| Demon stats raised by the app through the bonuses: Pixie's Magic and Slime's Vitality to 20 | Loaded with both |
| Compendium entries, by the app: a registered demon's stat raised and a skill changed, then the demon summoned from the Compendium | Summoned with both |
| The Nahobino's Max HP and MP, raised by the app through the bonuses, Rooted Soul's 30 left on top | Loaded with both |
| A demon's Max HP and MP, raised by the app through the bonuses: Loki, in slot 6 | Loaded with both |
| Compendium registrations updated by the app in slot 1, one after giving Cait Sith Agi | The Compendium shows each as it is in stock, Agi included |
| A Compendium entry's Max HP and MP raised by the app, then the demon summoned | Summoned with both |
| Kelpie, never had, registered by the app from the game's `NKMBaseTable` | In the Compendium |
| Miman found raised from 28 to 40 by the app, in slot 4 | Gustave gave the rewards for 30, 35 and 40 |
| Essences, by the app: one never found added, one held taken out, one used put back | Each shown as such in the game |
| Miracles, by the app: Magatsuhi Wellspring made available, Demon Proficiency III learned with its prerequisites | Offered for purchase again, and learned |
| Divine Garrison VII learned, in slot 6, which keeps demon stock 16 | The game shows 18 |
| Skills, by the app: a demon's skill swapped, one taken away (the rest moved up), one added to an empty slot, and one given to the Nahobino | Each shown in its menu and usable |
