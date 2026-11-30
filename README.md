<p align="center"><img src="assets/icon/icon.png" width="128" alt=""></p>

# Aogami Save Editor

A save editor for **Shin Megami Tensei V: Vengeance** on PC (Steam), for Windows, Linux and
Steam Deck.

It is at its first step: the format engine and a command-line tool. The app comes next; see
[SCOPE.md](SCOPE.md) for the plan and where it stands.

## How it treats your saves

The game has a fixed set of save slots, so an edited save can't be written beside the
original as a new save. It is written back over the slot it came from, and every write:

1. refuses if the slot changed since it was opened (the game saved to it meanwhile);
2. copies the slot to a backups folder outside the game's save folder, and checks the copy;
3. writes the new save beside the slot under a temporary name and renames it into place, so
   the slot is never half written;
4. reads the slot back and checks it, and puts the backup back if anything is wrong.

Close the game before writing to a slot: it reads what the load screen shows once, when it
starts.

## The command-line tool

```bash
cargo run --release --bin aogami-cli
```

Without arguments it lists its commands: `list`, `info`, `check`, `fields`, `demons`,
`items`, `diff`, `decrypt`, `encrypt`, `set`, `restore` and `sample`. For example:

```bash
cargo run --release --bin aogami-cli -- list
```

```bash
cargo run --release --bin aogami-cli -- set "path/to/GameSave00.sav" macca=500000
```

`diff` is the research tool: save, change one thing in the game, save again, and compare the
two files to see where it is kept.

The game keeps its saves here:

| System | Folder |
| --- | --- |
| Windows | `%APPDATA%\SEGA\SMT5V\Steam\<Steam user ID>` |
| Linux and Steam Deck (Proton) | the same path inside the game's Proton prefix, `steamapps/compatdata/1875830/pfx/drive_c/users/steamuser/AppData/Roaming` |

The folder holds `GameSave01.sav` to `GameSave20.sav`, one per slot, and two settings files,
`SysSave.sav` and `SysSaveLocal.sav`. Steam Cloud keeps it: when the game starts, Steam
compares it with the cloud's copy. If Steam asks which to keep after a slot was edited,
choose the files on this computer.

Backups go to `%APPDATA%\Aogami Save Editor\Backups` on Windows and
`~/.local/share/aogami-save-editor/backups` elsewhere.

## Tests

```bash
cargo test
```

The tests make their own saves in code. Real saves are private and stay out of the
repository; to check the code against your own, point `AOGAMI_SAVES` at a folder holding them:

```bash
AOGAMI_SAVES="path/to/saves" cargo test
```

## Credits

The encryption key, the hash and most offsets were worked out and published by others: the
notes in [Kadishutu](https://github.com/Nyquis/kadishutu) (fnr1r and Nyquis) and
zmbkilla's [Aogami](https://github.com/zmbkilla/Aogami), a different editor of the same name,
after supremetakoyaki's. The code here is this project's own. [docs/FORMAT.md](docs/FORMAT.md) says what came from where.

Unofficial. Not affiliated with or endorsed by ATLUS or SEGA.

Licensed under GPL-3.0-only; see [LICENSE](LICENSE).
