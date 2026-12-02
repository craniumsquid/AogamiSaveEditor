# How to use Aogami

Aogami changes things in your Shin Megami Tensei V: Vengeance saves: Macca and Glory, the
Nahobino's and your demons' stats and skills, items and essences, the Demon Compendium, and
miracles.

**Your saves are kept safe.** The game has a fixed set of save slots, so Aogami writes your
changes back into the slot you opened. Before it does, it copies what the slot held to a
backups folder of its own, and it checks the slot afterwards. Any backup can be put back from
the **Backups** tab.

The pictures here use made-up sample saves and names, so the names and numbers won't match
yours.

Aogami is unofficial. It isn't made by, affiliated with, or endorsed by ATLUS or SEGA.

## Contents

1. [Start the app and choose a slot](#1-start-the-app-and-choose-a-slot)
2. [Macca and Glory](#2-macca-and-glory)
3. [The Nahobino](#3-the-nahobino)
4. [Demons](#4-demons)
5. [Items](#5-items)
6. [Essences](#6-essences)
7. [The Demon Compendium](#7-the-demon-compendium)
8. [Miracles](#8-miracles)
9. [Check and undo your changes](#9-check-and-undo-your-changes)
10. [Write to the slot and play](#10-write-to-the-slot-and-play)
11. [Put a slot back](#11-put-a-slot-back)
12. [If something looks wrong](#12-if-something-looks-wrong)

## Before you start

- **Close the game** before writing to a slot. The game reads its load screen once, when it
  starts, and could save over the slot while you edit it.
- Steam Cloud keeps your saves. If Steam asks which copy to keep after you've changed a
  slot, choose the files on this computer.
- Names of items, demons, skills and miracles come from your own install of the game. Aogami
  finds a Steam install by itself; if it can't, see [section 12](#12-if-something-looks-wrong).

## 1. Start the app and choose a slot

Start `aogami-save-editor`. It finds your saves and shows each slot with what the game's load
screen would: the name, level, canon, difficulty, play time and when it was saved.

![Choosing a slot](images/guide/01-choose-a-slot.png)

Click a slot to open it. The tabs on the left are what you can change; the panel on the
right lists your changes.

## 2. Macca and Glory

The **Overview** tab has Macca and Glory, each up to 9,999,999. Use **−** and **+**, type a
number, or click **Max**. Below them are your canon, difficulty and play time, to look at.

**Miman found** is there too, up to 200; **−** and **+** change it by one. Raising it marks Miman found, as if you had picked
them up, so they're gone from the map and Gustave rewards you for them as usual. Lowering it
puts the last ones back. The 5 Glory each gives when found isn't added; raise Glory for that.

![The Overview tab with Macca raised](images/guide/02-overview.png)

## 3. The Nahobino

The **Nahobino** tab has Max HP and MP, Strength, Vitality, Magic, Agility and Luck. Each is
its natural value (from your level and the points you assigned) plus bonuses from Balms. A
change here goes into the bonuses, as a Balm does, so a stat can't go below its natural
value. Max HP and MP also show what skills add, such as Rooted Soul's 30; that part is left
as it is.

![The Nahobino tab with Strength raised](images/guide/03-nahobino.png)

Below the stats are the Nahobino's eight skill slots. **Change…** replaces a skill, **✖**
takes it away (the ones after it move up), and **Add a skill…** fills the first empty slot.
You choose from the skills the Nahobino can have: shared skills and the Nahobino's own.
Type part of a name to find one.

![Choosing a skill](images/guide/04-choose-a-skill.png)

Level and experience are best raised with the game's own Gospels and Grimoires, which you
can add on the Items tab.

## 4. Demons

The **Demons** tab lists the demons in your stock. Click one to see its stats and skills,
and change them the same way as the Nahobino's. A demon is only offered the skills it can
have: shared skills and its own.

![The Demons tab](images/guide/05-demons.png)

Below its skills is whether the demon is in the Compendium as it is now. One that has
levelled up or learned skills since it was registered is marked **Outdated in Compendium**
in the list; **Update the Compendium** registers it again, as the game does in the World of
Shadows. One that isn't registered at all has **Register in the Compendium**. Either way
the Compendium gets the demon as it is when you write to the slot.

## 5. Items

The **Items** tab lists your consumables and relics by name. Change how many of each you
have, up to the most the game lets you carry of that item. To add an item you don't have,
type part of its name under **Add items** and click **Add**.

![Adding an item](images/guide/06-items.png)

Key items are listed but can't be changed, since the story counts on them.

## 6. Essences

The **Essences** tab lists every essence, with whether you hold it, have used it, or have
never found it. **Add** gives you one you've never found; it arrives new, as from a chest.
**Take out** removes one you hold, as fusing with it would. **Put back** returns one you've
used. Use the buttons at the top to see only those held, used or not found, and the search
box to find one by name.

![The Essences tab](images/guide/07-essences.png)

## 7. The Demon Compendium

The **Compendium** tab lists the demons you've registered. A demon you summon from the
Compendium has what its entry has, so changing an entry's stats or skills changes the demon
you'll summon.

![The Compendium tab](images/guide/08-compendium.png)

**Register a demon…** adds a demon you've never had, as the game registers one just
recruited: at its base level, with its base skills. Search by name or race. A demon in your
stock is registered from the Demons tab instead, as it is. Once written, its stats and
skills can be changed like any other entry's.

## 8. Miracles

The **Miracles** tab lists every miracle with its Glory cost, the miracle it needs first,
and what it does. Set each to **Not available**, **Available** (offered for Glory) or
**Learned**. Learning a miracle learns the ones it needs first, and making one not learned
makes the ones that need it available again. No Glory is spent or given back.

![The Miracles tab](images/guide/09-miracles.png)

Miracles that raise your demon stock, such as Divine Garrison, take effect when the game
loads the slot.

## 9. Check and undo your changes

Every change is listed in the **Changes** panel on the right, with what it was and what it
will be. Click **⟲** beside one to put it back, or **Revert all**. **Undo** and **Redo**
(Ctrl+Z and Ctrl+Y) work as usual. Tabs with changes are marked **NEW**.

![The Changes panel](images/guide/10-changes.png)

## 10. Write to the slot and play

Close the game, then click **Write to Slot NN…** at the bottom of the Changes panel. Aogami
lists your changes once more; click **Write to Slot NN** to write them.

![Writing to the slot](images/guide/11-write.png)

Aogami backs up the slot, writes it, reads it back and checks it. If the game saved to the
slot while you were editing, it writes nothing and tells you, so that save isn't lost.

Start the game and load the slot.

## 11. Put a slot back

The **Backups** tab lists every copy of the slot Aogami has kept, newest first, with what
each held. **Restore…** puts one back; what the slot holds then is backed up first, so you
can undo that too. **Show folder** opens the backups folder.

![The Backups tab](images/guide/12-backups.png)

Backups are kept outside the game's save folder, so neither the game nor Steam Cloud sees
them, and Aogami never deletes them:

| System | Backups folder |
| --- | --- |
| Windows | `%APPDATA%\Aogami Save Editor\Backups` |
| Linux and Steam Deck | `~/.local/share/aogami-save-editor/backups` |

## 12. If something looks wrong

**Names are missing, or items and essences can't be added.** Aogami couldn't find the game.
On the Items tab, click **Choose the game's folder…** and choose the `SMT5V` folder in your
Steam library: in Steam, right-click the game, then **Manage**, then **Browse local files**.

![When the game isn't found](images/guide/13-game-not-found.png)

**No slots are listed.** Aogami couldn't find your saves. Click **Choose folder…** or **Type
a path…** and give the folder named after your Steam account:

| System | Saves folder |
| --- | --- |
| Windows | `%APPDATA%\SEGA\SMT5V\Steam\<your Steam account>` |
| Linux and Steam Deck | the same path inside the game's Proton prefix: `steamapps/compatdata/1875830/pfx/drive_c/users/steamuser/AppData/Roaming` |

![When the saves aren't found](images/guide/14-saves-not-found.png)

**The slot doesn't load, or something in it is wrong.** Put it back from the **Backups**
tab, and tell us what you changed.
