# Scope

Aogami is a save editor for Shin Megami Tensei V: Vengeance, written from scratch in Rust,
modelled on [Nautiloid](https://github.com/craniumsquid/NautiloidSE): a format engine first,
a command-line tool to work fields out, then an app with a Changes panel where every change
reverts on its own, and undo and redo.

## Target

- **Game:** Shin Megami Tensei V: Vengeance, Steam (app ID 1875830), Unreal Engine 4.27.
  Game saves of 449,680 bytes whose data starts at `0x4d0`. A save of another size or shape
  is listed but not edited until its layout has been checked.
- **Platforms:** Windows, Linux and Steam Deck (Proton). PC saves only.

## Safety rules

The game has fixed save slots, so unlike Nautiloid an edit can't go into a new save beside
the original: it replaces the slot. That makes the backup the safety net:

- Before a slot is written, it is backed up outside the game's save folder, and the copy is
  checked. Backups are never deleted by the editor.
- A slot that changed since it was opened is not written.
- The new file is written under a temporary name and renamed over the slot, then read back,
  decrypted and checked. If the check fails, the backup is put back.
- Every change is listed and reverts exactly.
- A save opened and written without changes comes out byte for byte the same. Every later
  feature depends on this.
- A field that has loaded in the game after being changed is listed in `layout::TRIED`.
  Editable fields not yet tried are offered too, so they can be tried from the app, but each
  is marked UNTRIED wherever it appears, and the write dialog says how to undo them. The
  command-line tool says the same.

## Build order

### Phase 0: format engine and command-line tool

Built, and checked against real saves (see Status); no edit has been tried in the game yet.

- Decrypting and encrypting (AES-256, ECB), the SHA-1 at the start of the decrypted file,
  and the Unreal save header, each writing back byte for byte.
- The known fields by offset, the demon table and the item amounts.
- Finding the slots (`GameSave01.sav` to `GameSave20.sav`) and the two settings files, by
  size and the save class inside, not by file name.
- Writing a slot back as above, and restoring a backup.
- `aogami-cli`: list, info, check, fields, demons, items, diff, decrypt, encrypt, set,
  restore, sample.
- Tests against saves made in code, and against real saves when `AOGAMI_SAVES` points at them.

To finish Phase 0:

1. ~~Run the checks on real saves.~~ Done on one player's 20 slots and both settings files.
   A Canon of Vengeance save on Hard has since confirmed the canon byte and the difficulty.
   Still to check: Safety and Casual difficulty, and New Game+.
2. ~~Change Macca with `aogami-cli set` and load the slot in the game.~~ Done: the slot
   loaded with the new amount, which proves the whole write path.
3. Find out whether Steam Cloud keeps a slot written while the game is closed. The folder is
   under Steam Auto-Cloud (`steam_autocloud.vdf`), which compares the local files with the
   cloud's when the game starts; the expectation is that Steam uploads the changed slot, or
   asks which copy to keep, and the local one should be chosen.

### Phase 1: the app

Built, and its tests click through every part of it; not yet run on Windows.

- Window, header, sidebar of tabs, Changes panel, undo and redo, written in egui as Nautiloid
  is, and tested the same way: driven without a window, each screen drawn to a picture. The
  look follows the game's menus: near black and charcoal, white bold type, the yellow of the
  MONEY and GLORY labels, and the red of the NEW tags for what has changed.
- Slot browser: each Steam user's slots with name, level, canon, difficulty, play time and
  when saved. The settings files are left out. A folder can be chosen, typed or dropped.
- **Overview**: Macca and Glory to change, the only values tried in the game so far; the
  Nahobino and the game's progress to look at.
- **Demons** and **Items**, read only, by number.
- **Save info**: the file, its hash, the Unreal header and whether the layout is the known one.
- **Write to Slot NN**, after a confirmation that names each change and asks for the game to
  be closed. A slot the game saved to since it was opened is not written.
- **Backups**: each backup of the slot, newest first, with what it holds and **Restore**.
  This is the undo for a write. Restoring backs up what the slot holds first.
- Leaving a slot or closing the window with changes unwritten asks first.

### Phase 2: edits, in this order

Each is tried in the game before its field is made editable.

1. **Macca and Glory.** Built, and tried in the game, from the command-line tool and from
   the app.
2. **Nahobino stats.** Built, and tried in the game, Max HP and MP included. Strength, Vitality, Magic, Agility and Luck: a change
   goes into the bonuses, as a Balm's does, so a stat can't go below its natural value. Max
   HP and MP have what skills add on top: Rooted Soul +30 and Life or Mana Spring about 15%
   of the rest. They change through their bonuses too, what skills add left as it is. Level
   and experience are better raised with the game's own
   Gospels and Grimoires.
3. **Items.** Built, and tried in the game. Amounts of consumables and relics, up to each item's limit in
   the game, and adding ones not held, by name. Essences have a second byte, their
   new/seen/used mark, and key items tie into the story, so both stay read only.
4. **Demon stats.** Built, and tried in the game. Strength, Vitality, Magic, Agility and Luck, through the
   bonuses as for the Nahobino, which keeps each total equal to natural plus bonuses as the
   game expects (it resets demons' stats that aren't). HP and MP, tried since (Loki's), go
   the same way, keeping what passive skills add on top (+30% MP on one demon).
5. **Skills**, the Nahobino's and the demons'. Built, and tried in the game. Each can be changed, taken
   away or added, from the skills the game's `SkillData` lets that holder have: shared skills,
   plus the Nahobino's own for the Nahobino, or a demon's own for that demon. Enemies'
   actions and other demons' skills aren't offered. Skills stay packed from the first slot
   with none twice, as in every real save, and new ones are marked learned (1), as the
   Nahobino's all are. A holder's skills revert together, so the list never has a gap.
6. **Demon Compendium.** Built, and tried in the game. Each registered demon's stats,
   through its bonuses, and its skills, by the same rules as demons in stock. An entry is at
   `0x18272 + ID × 224`; its natural stats, bonuses, skills, level, experience, affinities,
   potentials and innate skill match the demon in stock in real saves, and its skills follow
   the same rules (packed, none twice, all allowed, in 1,073 entries). Level and experience
   aren't offered: an entry's natural stats come with its level.
   Registering a demon in stock, or updating its registration once it has levelled up or
   changed, as the game does in the World of Shadows: built since, and tried in the game
   (Cait Sith given Agi, then updated, shows Agi in the Compendium). Found by
   comparing saves from before and after a fusion and after the game updated nine
   registrations; the entry is the demon's record laid out as the game lays it out, which
   matches 55 entries the game wrote. Demons whose entry is behind them are marked in the
   list. Compendium HP and MP, built since, are tried too.
7. **Essences.** Built, and tried in the game. Each essence the game names, with whether it is held (its
   amount, 0 or 1) and its status (a byte at `0x4ff2 + ID`: new `0x02`, seen `0x04`, used
   `0x10`). In 21 real saves only four combinations occur: never found (0, 0), held and new
   (1, `0x02`), held (1, `0x06`), and used in a fusion (0, `0x16`). So adding one never found
   gives (1, `0x02`), as from a box; taking one out marks it used, the game's only way to
   lose one; putting a used one back gives (1, `0x16`), as getting it again does; and taking
   out one added in the same session returns it to never found.
8. **Miracles.** Built, and tried in the game. Each of the 135 miracles the game uses, named and described
   from its own files, in its order, with its Glory cost and prerequisite, can be set to not
   available (0), available (`0x02`) or learned (`0x07`), the only states in real saves.
   Learning one learns its prerequisites; unlearning one makes what needs it available; no
   miracle in 21 real saves is learned without its prerequisite. Glory isn't spent or given
   back. Not offered: switching a learned miracle off (16 can be, in the game; no save has
   one off) and the unlock bits at `0x67a3`. A Divine Garrison learned here adds its demon
   stock: the game works the limit out from the miracles learned when a save loads, so
   `0x3d31` needn't change (slot 6 keeps 16 there; the game shows 18).

### Next

9. **Registering demons never had.** Built, and tried in the game: Kelpie, never had,
   registered and shown in the Compendium. From the Compendium tab, any of the
   275 demons the Compendium holds that isn't registered or in stock, at its base level, as
   the game registers a demon just recruited: base stats and skills from the game's
   `NKMBaseTable`, no experience, nothing counted. Which demons it holds comes from the
   game's fusion data: every demon used but Tao and Yoko, who join the party. Checked
   against 1,298 real entries (see `docs/FORMAT.md`); 23 the game wrote for demons just
   recruited match byte for byte, but for the stamp. A bit near `0x180c8` changed when a
   demon was fused, but no numbering by demon ID fits it; it isn't written.
10. **Miman found.** Built, and tried in the game: raised from 28 to 40 in slot 4, and
    Gustave gave the rewards for 30, 35 and 40. No count is kept: the game counts a bit per Miman, in
    five areas of 50 bits from `0x62f2` (see `docs/FORMAT.md`). The Overview tab sets how
    many are found, up to the game's 200: raising it marks the first not found, area by
    area; lowering it unmarks the last found. 50 of the 250 bits are never real Miman, and
    which isn't known; filling the first not found counted as expected in the game. The 5 Glory each gives on finding isn't added, and two bits at `0x80e7` that
    finding one cleared aren't understood or written.
11. **Switching miracles off.** Set aside for now: where a save keeps a learned miracle
    switched off is to be found the same way.

### Names from the game

Built. As in Nautiloid, nothing from the game is shipped: item and demon names, and each
item's limit, are read from the player's install when the app starts. The game's packages
aren't encrypted; their files are Oodle-compressed, decoded by `oozextract`, which needs
nothing from the game. The app finds a Steam install from Steam's library list, or asks for
the game's folder. Without the game, IDs are shown and items can't be added. Checked against
the game's own files; not yet run against a whole install, only against the parts of one.

## Packaging

Built. Each download, for Windows and for Linux, holds the editor, the command-line tool,
the guide as a PDF (`docs/HOW-TO-USE.md`, its pictures taken by `tests/guide.rs` on sample
saves), `THIRD-PARTY-LICENSES.txt` (made by `cargo-about`), and the licences. The Windows
editor carries its icon, in seven sizes, and the command-line tool its own, the Nahobeeho
(`assets/icon/cli-source.webp`, made into `cli.ico` by `packaging/make-icons.py`).

## Out of scope

- The system save (settings): the game's own menu covers them.
- Story progress, quests, alignment choices and the map: read only at most. The game acts
  on these when they change during play, so a change made in a save would leave undone
  whatever the game does about it.
- Moving the player or changing the last Leyline Fount: an invalid one sends the game back
  to the title screen.
- Switch saves.

## Status

Phase 0 is built and passes its tests on saves made in code and on real saves: 20 Canon of
Creation saves on Normal, from level 4 to 74 and 31 minutes to 21 hours of play, a Canon of
Vengeance save on Hard, `SysSave.sav` and `SysSaveLocal.sav`.

- Every file decrypts, and encrypts back byte for byte; every hash matches; every Unreal
  header writes back byte for byte.
- Every game save is 449,680 bytes with its data at `0x4d0`, so the published offsets apply.
- The values read are consistent across the saves: names, level, difficulty and play time
  match what each save is; stats rise with level; each save holds as many demons as its
  stock allows (16 at the end); Macca and Glory are plausible.
- Two published fields aren't what they were said to be. `stat_points` (`0x9ca`) grows with
  level (1 at level 4, 98 at 74), so it isn't the points waiting to be assigned, and is read
  only until it is understood. `exp` (`0x9c0`) falls between level 67 and 74, so it isn't the
  total experience.
- A copy of a real slot with Macca changed by `aogami-cli set` passes every check, differs
  from the original in those four bytes and the hash, and its backup is the original byte
  for byte. It loaded in the game with 500,000 Macca: the first edit tried in the game. A
  second slot, with Glory and Macca changed together, loaded with both.
- Not yet run on Windows.

Phase 1, the app, is built: see above. It hasn't been run on Windows or by anyone but its
tests yet; a write made by the app, as opposed to the command-line tool, hasn't been loaded in
the game yet.
