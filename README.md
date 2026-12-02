<p align="center"><img src="assets/icon/icon.png" width="128" alt=""></p>

# Aogami Save Editor

A save editor for **Shin Megami Tensei V: Vengeance** on PC (Steam), for Windows, Linux and
Steam Deck.

![The Overview tab with two changes made](docs/images/overview.png)

## What it can change

- **Macca** and **Glory**, up to 9,999,999 each.
- **The Nahobino's stats**: Max HP and MP, Strength, Vitality, Magic, Agility and Luck. A change goes into the stat's bonuses, as a Balm's does; what
  skills add to HP and MP is left as it is.
- **Items**: how many of each consumable and relic, up to the most the game lets you carry,
  and adding ones you don't have, searched by name.
- **Demons' stats**: Max HP and MP, Strength, Vitality, Magic, Agility and Luck, the same way.
- **Skills**, the Nahobino's and each demon's: change, take away or add, from the skills
  the game lets each have.
- **The Demon Compendium**: each registered demon's stats and skills, as a demon summoned
  from it will have them, and registering a demon in stock, or updating its registration
  once it has grown. Demons never had can be registered too, at their base level (not yet
  tried in the game).
- **Essences**: add ones never found, take ones held out, and put used ones back.
- **Miracles**: not available, available, or learned, with prerequisites kept whole.
- **Miman found**, up to 200 (not yet tried in the game).

Each of these has been changed in a save that then loaded in the game with the new value.
Anything added later is marked **UNTRIED** until it has been. The app also shows the demons, the canon, difficulty and play time, and the save file's details.
[SCOPE.md](SCOPE.md) has the plan and where it stands.

Item and demon names, and each item's limit, are read from your own install of the game
when the app starts; nothing from the game is shipped with the app. It finds a Steam install
by itself, or asks for the game's folder (`SMT5V` in your Steam library).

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

Every backup is listed on the slot's **Backups** tab, with **Restore** to put it back, which
backs up what the slot holds first.

![The Backups tab after a write](docs/images/backups.png)

## Getting it

Download the latest release for Windows or Linux from the repository's **Releases** page.
Builds of the newest changes are on the **Actions** page: open the latest **CI** run on
`main` and download `aogami-save-editor-windows-x64` or `aogami-save-editor-linux-x64` from
its artifacts.

- **Windows:** unzip and run `aogami-save-editor.exe`. The app isn't signed, so Windows may
  show "Windows protected your PC" the first time; choose **More info**, then **Run anyway**.
- **Linux and Steam Deck:** unpack the archive and run `aogami-save-editor`. It needs a
  desktop with OpenGL. Choosing a folder uses the desktop's file chooser (the XDG portal);
  without one, type the folder's path.

Each download includes the guide as a PDF, `How to use Aogami.pdf`, and
`THIRD-PARTY-LICENSES.txt`, the licences of the libraries and fonts built into the app.

Or build it from source with [Rust](https://rustup.rs) 1.88 or later:

```bash
cargo run --release
```

## Using it

For every step with pictures, see [How to use Aogami](docs/HOW-TO-USE.md).

1. Start the app. It looks for the game's saves and lists the slots. If it doesn't find
   them, choose the folder, type its path, or drop a slot onto the window.
2. Open a slot and change what you want. Every change is listed in the Changes panel, where
   each can be reverted on its own. Undo and redo work as usual (Ctrl+Z, Ctrl+Y).
3. Close the game, then choose **Write to Slot NN…**.

![The slot browser](docs/images/browser.png)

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

The tests make their own saves in code. The interface is tested without a window: the tests
click through the app and draw each screen to `target/ui-snapshots/`. Real saves are private and stay out of the
repository; to check the code against your own, point `AOGAMI_SAVES` at a folder holding them:

```bash
AOGAMI_SAVES="path/to/saves" cargo test
```

## Credits

The game's files are compressed with Oodle, decoded by
[oozextract](https://github.com/lvlvllvlvllvlvl/oozextract) (MIT).

The encryption key, the hash and most offsets were worked out and published by others: the
notes in [Kadishutu](https://github.com/Nyquis/kadishutu) (fnr1r and Nyquis) and
zmbkilla's [Aogami](https://github.com/zmbkilla/Aogami), a different editor of the same name,
after supremetakoyaki's. The code here is this project's own. [docs/FORMAT.md](docs/FORMAT.md) says what came from where.

Unofficial. Not affiliated with or endorsed by ATLUS or SEGA.

Licensed under GPL-3.0-only; see [LICENSE](LICENSE).
