# Scope

Da'at is a save editor for Shin Megami Tensei V: Vengeance, written from scratch in Rust,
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
- Only fields marked editable can be changed. A field is made editable once a change to it
  has loaded in the game with the new value.

## Build order

### Phase 0: format engine and command-line tool

Built; not yet run against real saves.

- Decrypting and encrypting (AES-256, ECB), the SHA-1 at the start of the decrypted file,
  and the Unreal save header, each writing back byte for byte.
- The known fields by offset, the demon table and the item amounts.
- Finding the slots: by size and the save class inside, not by file name.
- Writing a slot back as above, and restoring a backup.
- `daat-cli`: list, info, check, fields, demons, items, diff, decrypt, encrypt, set,
  restore, sample.
- Tests against saves made in code, and against real saves when `DAAT_SAVES` points at them.

To finish Phase 0:

1. Run `daat-cli check` on real saves (several slots, both canons, a New Game+ save, and the
   system save), and `DAAT_SAVES=... cargo test`. This confirms the slot file names, the
   header shape and that the layout applies.
2. Change Macca with `daat-cli set`, load the slot in the game, and see the new amount. That
   is the first edit tried in the game, and it proves the whole write path.
3. Find out whether Steam Cloud keeps or replaces a slot written while the game is closed.

### Phase 1: the app

- Window, header, sidebar of tabs, Changes panel, undo and redo, written in egui as Nautiloid
  is, and tested the same way: driven without a window, each screen drawn to a picture.
- Slot browser: each Steam user's slots with name, level, difficulty, play time and when
  saved, and the system save set apart.
- Save info tab, read only.
- **Write to slot**, with the backup's place shown afterwards.
- **Backups**: each slot's backups by date, each with what it holds and Restore. This is the
  undo for a write, so it belongs in Phase 1.

### Phase 2: edits, in this order

Each is tried in the game before its field is made editable.

1. **Macca and Glory.**
2. **Items**: amounts. Item names come from the game's own files on the player's computer
   (see below); until then, IDs. Essences have a second byte, their new/seen/used mark, to
   keep consistent with the amount.
3. **Nahobino**: unassigned stat points. Level and experience are better raised with the
   game's own items (Gospels, Grimoires, Balms), which item editing covers; changing level
   directly leaves the stats at the old level's.
4. **Demons**: skills, then stats (natural plus bonuses must equal current, or the game
   resets them).
5. **Miracles.**

### Names from the game

As in Nautiloid, nothing from the game is shipped: demon, skill and item names are to be
read from the player's install. Shin Megami Tensei V keeps them in Unreal `.pak` files, as
data tables inside `.uasset` and `.uexp` files, so this needs a reader for those. That is
its own piece of work; the tabs show IDs until it is done.

## Out of scope

- The system save (settings): the game's own menu covers them.
- Story progress, quests, alignment choices and the map: read only at most. The game acts
  on these when they change during play, so a change made in a save would leave undone
  whatever the game does about it.
- Moving the player or changing the last Leyline Fount: an invalid one sends the game back
  to the title screen.
- Switch saves.

## Status

Phase 0 is built and passes its tests on saves made in code. Nothing has been tried against
real saves or in the game yet.
