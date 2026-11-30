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

`%APPDATA%\SEGA\SMT5V\Steam\<Steam user ID>\`, with a `.sav` file per slot and one system
save. Under Proton, the same path inside `steamapps/compatdata/1875830/pfx`. The editor
tells the files apart by size and save class, so the exact file names don't matter to it;
they are still to be confirmed against real saves.

| File | Size | Save class | Game's data starts |
| --- | --- | --- | --- |
| Game save (one per slot) | 449,680 bytes (`0x6dc90`) | `SaveObject` | `0x4d0` |
| System save | 4,832 bytes (`0x12e0`) | `SystemSaveObject` | `0x4d6` |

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
| `0x53a` | Canon: 1 Creation, 2 Vengeance | inferred |
| `0x5d0` | Play time, seconds, u32 | verified |
| `0x988..0x9b8` | Nahobino stats: natural, bonuses, current; 8 u16 each (HP, MP, St, Vi, Ma, Ag, Lu, unused) | verified |
| `0x9bc`, `0x9be` | Current HP and MP | verified |
| `0x9c0` | Experience, u64 | verified |
| `0x9c8` | Level, u16 | verified |
| `0x9ca` | Unassigned stat points, u16 | verified |
| `0x9d0`, `0x9e8`, `0xa10` | First, last and full name, UTF-16 | verified |
| `0xa38..0xa78` | Nahobino skills: 8 × (u32 how learned, u32 skill ID) | verified |
| `0xb50` | Nahobino innate skill | verified |
| `0xb60..0x3d10` | Demons: 30 records of `0x1a8` bytes; ID `0xffff` is an empty record | verified |
| `0x3d10` | Party menu order, 30 bytes | verified |
| `0x3d2e` | Summoned demons, 3 bytes | verified |
| `0x3d31` | Demon stock | verified |
| `0x3d32` | Macca, u32 | verified |
| `0x3d4a` | Glory, u32 | verified |
| `0x4c72..0x4ff2` | Item amounts, a byte per item ID | verified |
| `0x4ff2..0x5372` | A byte per item ID; for essences, new/seen/used bits | inferred |
| `0x59d52` | Quests: 224 × 26 bytes | inferred |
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

## Tried in the game

| Change | Result |
| --- | --- |
| (none yet) | |
