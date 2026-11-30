//! The command-line tool: for looking inside saves, working the format out, and making the
//! edits the app will make. Run it without arguments for its commands.

use anyhow::{bail, Context, Result};
use aogami::game::{canon_name, difficulty_name, GameSave, Value};
use aogami::gvas::Header;
use aogami::slots::{self, Kind};
use aogami::{container, diff, layout, sample, time, write};
use std::path::{Path, PathBuf};

const USAGE: &str = "\
aogami-cli: look inside Shin Megami Tensei V: Vengeance saves

Any command that reads a save takes the game's encrypted .sav or a decrypted copy.

  list [folder]                  The save slots, with what the load screen would show.
                                 Without a folder, the game's own saves folders.
  info <save>                    The header, the hash, and a summary.
  check <save>                   Decrypts and re-encrypts, rewrites the header, and checks
                                 both come out byte for byte the same.
  fields <save>                  Every known value, with how sure the offset is.
  demons <save>                  The demon table.
  items <save>                   The items held, by ID.
  diff <before> <after>          Where two saves differ, named where known.
  decrypt <save> <out>           Writes the decrypted contents, for a hex editor.
  encrypt <decrypted> <out>      Brings the hash up to date and encrypts, for research.
  set <slot> key=value...        Changes values and writes the slot back over itself, after
                                 backing it up. Keys are field names from `fields` that are
                                 marked editable, or item:<id>.
      --backups <folder>         Where backups go (default: the app's own data folder).
  restore <backup> <slot>        Puts a backup back over a slot, backing up what's there.
  sample <out>                   Writes a made-up game save, for trying the tools.
  game [folder] [save]           Reads item and demon names from the game's own files, from
                                 its folder or else wherever Steam has it, and with a save,
                                 names what it holds.
";

fn main() {
    if let Err(e) = run(std::env::args().skip(1).collect()) {
        eprintln!("error: {e:#}");
        std::process::exit(1);
    }
}

fn read(path: &Path) -> Result<Vec<u8>> {
    std::fs::read(path).with_context(|| format!("reading {}", path.display()))
}

fn open_game(path: &Path) -> Result<GameSave> {
    let save = GameSave::from_file_bytes(&read(path)?)?;
    save.check_layout()?;
    Ok(save)
}

/// Writes a new file, refusing to replace one.
fn create(path: &Path, bytes: &[u8]) -> Result<()> {
    use std::io::Write;
    let mut file = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path)
        .with_context(|| format!("creating {} (it mustn't exist already)", path.display()))?;
    file.write_all(bytes)?;
    Ok(())
}

fn run(args: Vec<String>) -> Result<()> {
    let arg = |i: usize| -> Result<PathBuf> {
        args.get(i)
            .map(PathBuf::from)
            .with_context(|| format!("missing an argument\n\n{USAGE}"))
    };
    match args.first().map(String::as_str) {
        Some("list") => list(args.get(1).map(PathBuf::from)),
        Some("info") => info(&arg(1)?),
        Some("check") => check(&arg(1)?),
        Some("fields") => fields(&arg(1)?),
        Some("demons") => demons(&arg(1)?),
        Some("items") => items(&arg(1)?),
        Some("diff") => {
            let (a, _) = container::open(&read(&arg(1)?)?)?;
            let (b, _) = container::open(&read(&arg(2)?)?)?;
            let lines = diff::report(&a, &b);
            if lines.is_empty() {
                println!("No differences beyond the hash.");
            }
            for line in lines {
                println!("{line}");
            }
            Ok(())
        }
        Some("decrypt") => {
            let (plain, _) = container::open(&read(&arg(1)?)?)?;
            create(&arg(2)?, &plain)
        }
        Some("encrypt") => {
            let bytes = read(&arg(1)?)?;
            if !container::is_decrypted(&bytes) {
                bail!("{} is already encrypted", arg(1)?.display());
            }
            create(&arg(2)?, &container::seal(&bytes)?)
        }
        Some("set") => set(&args[1..]),
        Some("restore") => restore(&arg(1)?, &arg(2)?),
        Some("game") => game(
            args.get(1).map(PathBuf::from),
            args.get(2).map(PathBuf::from),
        ),
        Some("sample") => create(&arg(1)?, &sample::game_save(&sample::Spec::default())),
        _ => {
            print!("{USAGE}");
            Ok(())
        }
    }
}

fn list(folder: Option<PathBuf>) -> Result<()> {
    let roots = match folder {
        Some(f) => vec![f],
        None => slots::default_roots(),
    };
    if roots.is_empty() {
        bail!("the game's saves folder wasn't found; give the folder to list");
    }
    for root in roots {
        for folder in slots::save_folders(&root) {
            println!("{}", folder.display());
            for slot in slots::list(&folder) {
                let name = slot.path.file_name().unwrap_or_default().to_string_lossy();
                match slot.kind {
                    Kind::System => println!("  {name:<20} system save (settings)"),
                    Kind::Local => println!("  {name:<20} local system save"),
                    Kind::Game => match slot.summary() {
                        Ok(s) => println!("  {name:<20} {}", s.line()),
                        Err(e) => println!("  {name:<20} can't be read: {e:#}"),
                    },
                }
            }
        }
    }
    Ok(())
}

fn info(path: &Path) -> Result<()> {
    let bytes = read(path)?;
    let (plain, encrypted) = container::open(&bytes)?;
    let (header, len) = Header::read(&plain[container::HASHED_FROM..])?;
    println!(
        "File:          {} bytes, {}",
        bytes.len(),
        match encrypted {
            true => "encrypted",
            false => "decrypted",
        }
    );
    println!(
        "Hash:          {}",
        match container::hash_ok(&plain) {
            true => "matches",
            false => "DOES NOT MATCH",
        }
    );
    println!("Class:         {}", header.class.text);
    println!("Engine:        {}", header.engine());
    println!(
        "Versions:      save game {}, package {}{}, {} custom",
        header.save_game_version,
        header.ue4_version,
        header
            .ue5_version
            .map(|v| format!(" / UE5 {v}"))
            .unwrap_or_default(),
        header.custom_versions.len()
    );
    println!("Data starts:   {:#x}", container::HASHED_FROM + len);
    if header.class.text == layout::GAME_CLASS {
        let save = GameSave::from_plain(plain)?;
        match slots::Summary::of(&save) {
            Ok(s) => println!("Save:          {}", s.line()),
            Err(e) => println!("Layout:        not the known one: {e:#}"),
        }
    }
    Ok(())
}

fn check(path: &Path) -> Result<()> {
    let bytes = read(path)?;
    let (plain, encrypted) = container::open(&bytes)?;
    let mut ok = true;
    let mut report = |what: &str, pass: bool| {
        println!("{} {what}", if pass { "ok  " } else { "FAIL" });
        ok &= pass;
    };
    report(
        "the stored hash matches the contents",
        container::hash_ok(&plain),
    );
    if encrypted {
        report(
            "re-encrypting gives back the same file",
            container::encrypt(&plain)? == bytes,
        );
        report(
            "sealing (rehash and encrypt) gives back the same file",
            container::seal(&plain)? == bytes,
        );
    }
    let (header, len) = Header::read(&plain[container::HASHED_FROM..])?;
    report(
        "the header writes back the same",
        header.write() == plain[container::HASHED_FROM..container::HASHED_FROM + len],
    );
    if header.class.text == layout::GAME_CLASS {
        let save = GameSave::from_plain(plain)?;
        let layout = save.check_layout();
        if let Err(e) = &layout {
            println!("     {e:#}");
        }
        report("the known layout applies", layout.is_ok());
    }
    if !ok {
        bail!("some checks failed");
    }
    Ok(())
}

fn fields(path: &Path) -> Result<()> {
    let save = open_game(path)?;
    for f in layout::FIELDS {
        let value = save.get(f);
        let extra = match (f.key, &value) {
            ("difficulty", Value::Int(n)) => format!(" ({})", difficulty_name(*n)),
            ("canon", Value::Int(n)) => format!(" ({})", canon_name(*n)),
            ("save_time", Value::Int(n)) => format!(" ({})", time::format(time::from_ticks(*n))),
            ("play_time", Value::Int(n)) => format!(" ({})", time::play_time(*n)),
            _ => String::new(),
        };
        println!(
            "{:#08x}  {:<14} {:<9} {:<8} {value}{extra}",
            f.offset,
            f.key,
            format!("{:?}", f.confidence).to_lowercase(),
            if f.editable { "editable" } else { "" },
        );
    }
    Ok(())
}

fn demons(path: &Path) -> Result<()> {
    let save = open_game(path)?;
    println!("slot  id     level  exp         HP/MP/St/Vi/Ma/Ag/Lu            skills");
    for d in save.demons() {
        let stats: Vec<String> = d.stats.iter().map(u16::to_string).collect();
        let skills: Vec<String> = d.skills.iter().map(u32::to_string).collect();
        println!(
            "{:<5} {:<6} {:<6} {:<11} {:<31} {}",
            d.slot,
            d.id,
            d.level,
            d.exp,
            stats.join("/"),
            skills.join(" ")
        );
    }
    Ok(())
}

fn items(path: &Path) -> Result<()> {
    let save = open_game(path)?;
    for (id, n) in save.held_items() {
        println!("#{id:<4} × {n}");
    }
    Ok(())
}

fn set(args: &[String]) -> Result<()> {
    let mut backups = write::default_backups_dir();
    let mut slot = None;
    let mut edits = Vec::new();
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--backups" => {
                i += 1;
                backups = PathBuf::from(args.get(i).context("--backups needs a folder")?);
            }
            a if slot.is_none() => slot = Some(PathBuf::from(a)),
            a => edits.push(a.to_owned()),
        }
        i += 1;
    }
    let slot = slot.with_context(|| format!("which slot?\n\n{USAGE}"))?;
    if edits.is_empty() {
        bail!("nothing to change: give key=value");
    }
    let opened = read(&slot)?;
    if container::is_decrypted(&opened) {
        bail!(
            "{} is a decrypted copy, not a slot the game reads",
            slot.display()
        );
    }
    let mut save = GameSave::from_file_bytes(&opened)?;
    save.check_layout()?;
    if !save.hash_ok() {
        bail!("this slot's hash doesn't match its contents; it was left alone");
    }
    let mut untried = Vec::new();
    for edit in &edits {
        let (key, value) = edit
            .split_once('=')
            .with_context(|| format!("{edit:?} isn't key=value"))?;
        let value: u64 = value
            .trim()
            .parse()
            .with_context(|| format!("{value:?} isn't a whole number"))?;
        if let Some(id) = key.strip_prefix("item:") {
            let id = id
                .parse()
                .with_context(|| format!("{id:?} isn't an item ID"))?;
            let amount = u8::try_from(value).context("an item amount is at most 255")?;
            let before = save.item(id).unwrap_or(0);
            save.set_item(id, amount)?;
            println!("item #{id}: {before} -> {amount}");
            untried.push("item amounts".to_owned());
        } else {
            let f = layout::field_named(key).with_context(|| format!("no field {key:?}"))?;
            let before = save.get(f);
            save.set(f, value)?;
            println!("{key}: {before} -> {value}");
            if !layout::tried(key) {
                untried.push(key.to_owned());
            }
        }
    }
    let backup = write::overwrite_slot(&slot, &opened, &save.plain, &backups)?;
    println!("Written over {}.", slot.display());
    println!("The slot as it was is backed up at {}.", backup.display());
    untried.dedup();
    if !untried.is_empty() {
        println!(
            "Not yet tried in the game: {}. Load the slot to check, and restore the backup \
             if it doesn't load.",
            untried.join(", ")
        );
    }
    Ok(())
}

fn restore(backup: &Path, slot: &Path) -> Result<()> {
    let (plain, encrypted) = container::open(&read(backup)?)?;
    if !encrypted || !container::hash_ok(&plain) {
        bail!("{} isn't a save the game wrote", backup.display());
    }
    let opened = read(slot)?;
    let kept = write::overwrite_slot(slot, &opened, &plain, &write::default_backups_dir())?;
    println!("{} restored from {}.", slot.display(), backup.display());
    println!("What it held is backed up at {}.", kept.display());
    Ok(())
}

fn game(folder: Option<PathBuf>, save: Option<PathBuf>) -> Result<()> {
    let folder = match folder {
        Some(f) => f,
        None => aogami::gamedata::detect().context("the game wasn't found; give its folder")?,
    };
    let data = aogami::gamedata::GameData::load(&folder)?;
    println!("Read from {}", data.source.display());
    let items = (0..data.item_count())
        .filter(|&i| data.item_name(i).is_some())
        .count();
    println!("{items} items named of {}", data.item_count());
    let Some(save) = save else {
        return Ok(());
    };
    let save = open_game(&save)?;
    println!("\nDemons:");
    for d in save.demons() {
        println!(
            "  {:<20} Lv {}",
            data.demon_name(d.id as usize).unwrap_or("?"),
            d.level
        );
    }
    println!("\nItems:");
    for (id, n) in save.held_items() {
        let limit = data
            .item_limit(id)
            .map(|l| format!(" (of {l})"))
            .unwrap_or_default();
        println!(
            "  #{id:<4} {:<32} × {n}{limit}",
            data.item_name(id).unwrap_or("?")
        );
    }
    Ok(())
}
