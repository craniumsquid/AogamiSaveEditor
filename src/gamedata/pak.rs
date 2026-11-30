//! The game's packages (`.pak`, Unreal Engine 4.27, version 11): reading the index and the
//! files inside, read only.
//!
//! A package is the files' data, then an index, then a 221-byte footer at the very end:
//!
//! | Footer field | Type |
//! | --- | --- |
//! | encryption key GUID | 16 bytes (all zero: no key) |
//! | index encrypted | u8 |
//! | magic | u32 `0x5A6F12E1` |
//! | version | u32 (11) |
//! | index offset, size | i64, i64 |
//! | index hash | 20 bytes |
//! | compression method names | 5 × 32 bytes, NUL-padded (`Oodle`, `Zlib`) |
//!
//! The primary index holds the mount point, the entries encoded compactly, and where the full
//! directory index is: for each directory, each file's name and where its encoded entry is.
//! Each file's data is preceded by a copy of its entry, with its compression blocks' offsets
//! from the start of that entry.
//!
//! Shin Megami Tensei V: Vengeance compresses its files with Oodle, decoded by `oozextract`.

use anyhow::{bail, Context, Result};
use std::collections::HashMap;
use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};

pub const MAGIC: u32 = 0x5A6F_12E1;
pub const VERSION: u32 = 11;
pub const FOOTER: usize = 221;
const METHOD_NAMES: usize = 5;
/// The most bytes of index the reader will take, as a check against garbage.
const MAX_INDEX: u64 = 256 * 1024 * 1024;
/// The most bytes a file it reads may decompress to.
const MAX_FILE: u64 = 256 * 1024 * 1024;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entry {
    /// Where the entry's own header is, from the start of the package.
    pub offset: u64,
    /// Bytes of data in the package.
    pub size: u64,
    pub uncompressed: u64,
    /// 0 for none, else one more than the index into the footer's method names.
    pub method: u32,
    pub encrypted: bool,
}

pub struct Pak {
    pub path: PathBuf,
    methods: Vec<String>,
    /// Each file, by its path from the game's folder, such as
    /// `Project/Content/Blueprints/Gamedata/BinTable/Item/ItemTable.uexp`.
    entries: HashMap<String, Entry>,
}

struct Reader<'a> {
    b: &'a [u8],
    at: usize,
}

impl Reader<'_> {
    fn take(&mut self, n: usize) -> Result<&[u8]> {
        let end = self.at.checked_add(n).filter(|&e| e <= self.b.len());
        let Some(end) = end else {
            bail!("the index ends early");
        };
        let out = &self.b[self.at..end];
        self.at = end;
        Ok(out)
    }
    fn u8(&mut self) -> Result<u8> {
        Ok(self.take(1)?[0])
    }
    fn u32(&mut self) -> Result<u32> {
        Ok(u32::from_le_bytes(self.take(4)?.try_into()?))
    }
    fn i32(&mut self) -> Result<i32> {
        Ok(i32::from_le_bytes(self.take(4)?.try_into()?))
    }
    fn u64(&mut self) -> Result<u64> {
        Ok(u64::from_le_bytes(self.take(8)?.try_into()?))
    }
    fn i64(&mut self) -> Result<i64> {
        Ok(i64::from_le_bytes(self.take(8)?.try_into()?))
    }
    fn fstring(&mut self) -> Result<String> {
        let n = self.i32()?;
        if n == 0 {
            return Ok(String::new());
        }
        if n.unsigned_abs() > 4096 {
            bail!("a name in the index claims {n} characters");
        }
        if n > 0 {
            let bytes = self.take(n as usize)?;
            Ok(bytes[..bytes.len() - 1]
                .iter()
                .map(|&b| b as char)
                .collect())
        } else {
            let bytes = self.take(n.unsigned_abs() as usize * 2)?;
            let units: Vec<u16> = bytes
                .chunks_exact(2)
                .map(|p| u16::from_le_bytes([p[0], p[1]]))
                .collect();
            Ok(String::from_utf16_lossy(&units[..units.len() - 1]))
        }
    }
}

/// One entry from the encoded entries, at `at`.
fn decode_entry(encoded: &[u8], at: usize) -> Result<Entry> {
    let mut r = Reader { b: encoded, at };
    let flags = r.u32()?;
    if flags & 0x3f == 0x3f {
        r.u32()?; // A block size too big for the flags; not needed to read the file.
    }
    let blocks = (flags >> 6) & 0xffff;
    let encrypted = (flags >> 22) & 1 == 1;
    let method = (flags >> 23) & 0x3f;
    let offset = match flags & (1 << 31) != 0 {
        true => r.u32()? as u64,
        false => r.u64()?,
    };
    let uncompressed = match flags & (1 << 30) != 0 {
        true => r.u32()? as u64,
        false => r.u64()?,
    };
    let size = match method {
        0 => uncompressed,
        _ => match flags & (1 << 29) != 0 {
            true => r.u32()? as u64,
            false => r.u64()?,
        },
    };
    let _ = blocks;
    Ok(Entry {
        offset,
        size,
        uncompressed,
        method,
        encrypted,
    })
}

fn read_at(file: &mut File, at: u64, len: u64) -> Result<Vec<u8>> {
    file.seek(SeekFrom::Start(at))?;
    let mut buf = vec![0u8; len as usize];
    file.read_exact(&mut buf)?;
    Ok(buf)
}

impl Pak {
    pub fn open(path: &Path) -> Result<Pak> {
        Pak::open_inner(path).with_context(|| format!("reading {}", path.display()))
    }

    fn open_inner(path: &Path) -> Result<Pak> {
        let mut file = File::open(path)?;
        let len = file.metadata()?.len();
        if len < FOOTER as u64 {
            bail!("too short to be a package");
        }
        let footer = read_at(&mut file, len - FOOTER as u64, FOOTER as u64)?;
        let mut r = Reader { b: &footer, at: 0 };
        let key = r.take(16)?.to_vec();
        let index_encrypted = r.u8()?;
        if r.u32()? != MAGIC {
            bail!("not an Unreal Engine package, or not a version this reader knows");
        }
        let version = r.u32()?;
        if version != VERSION {
            bail!("package version {version}; this reader knows version {VERSION}");
        }
        if index_encrypted != 0 || key.iter().any(|&b| b != 0) {
            bail!("the package is encrypted, so it can't be read");
        }
        let index_offset = r.i64()? as u64;
        let index_size = r.i64()? as u64;
        r.take(20)?;
        let methods = (0..METHOD_NAMES)
            .map(|_| {
                let name = r.take(32)?;
                let end = name.iter().position(|&b| b == 0).unwrap_or(32);
                Ok(String::from_utf8_lossy(&name[..end]).into_owned())
            })
            .collect::<Result<Vec<_>>>()?;
        if index_size > MAX_INDEX || index_offset + index_size > len {
            bail!("the index isn't where the footer says");
        }

        let index = read_at(&mut file, index_offset, index_size)?;
        let mut r = Reader { b: &index, at: 0 };
        let mount = r.fstring()?;
        let _count = r.i32()?;
        let _seed = r.u64()?;
        if r.u32()? != 0 {
            r.take(8 + 8 + 20)?; // The path hash index: not needed.
        }
        if r.u32()? == 0 {
            bail!("the package has no directory index");
        }
        let dirs_offset = r.i64()? as u64;
        let dirs_size = r.i64()? as u64;
        r.take(20)?;
        let encoded_len = r.i32()?;
        if encoded_len < 0 {
            bail!("the index's entries have a negative size");
        }
        let encoded = r.take(encoded_len as usize)?.to_vec();
        if r.i32()? != 0 {
            bail!("the package has entries in an older form this reader doesn't know");
        }
        if dirs_size > MAX_INDEX || dirs_offset + dirs_size > len {
            bail!("the directory index isn't where the index says");
        }

        // The mount point is relative to the game's folder, such as `../../../Project/Content/`.
        let mount = mount.trim_start_matches("../").to_owned();
        let dirs = read_at(&mut file, dirs_offset, dirs_size)?;
        let mut r = Reader { b: &dirs, at: 0 };
        let mut entries = HashMap::new();
        for _ in 0..r.i32()? {
            let dir = r.fstring()?;
            for _ in 0..r.i32()? {
                let name = r.fstring()?;
                let at = r.i32()?;
                if at < 0 {
                    continue;
                }
                let entry = decode_entry(&encoded, at as usize)?;
                let dir = dir.trim_start_matches('/');
                entries.insert(format!("{mount}{dir}{name}"), entry);
            }
        }
        Ok(Pak {
            path: path.to_owned(),
            methods,
            entries,
        })
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    pub fn entry(&self, name: &str) -> Option<&Entry> {
        self.entries.get(name)
    }

    pub fn names(&self) -> impl Iterator<Item = &str> {
        self.entries.keys().map(String::as_str)
    }

    /// A file's contents, decompressed.
    pub fn read(&self, name: &str) -> Result<Vec<u8>> {
        let entry = self
            .entries
            .get(name)
            .with_context(|| format!("{name} isn't in {}", self.path.display()))?;
        self.read_entry(entry)
            .with_context(|| format!("reading {name} from {}", self.path.display()))
    }

    fn read_entry(&self, entry: &Entry) -> Result<Vec<u8>> {
        if entry.encrypted {
            bail!("it is encrypted");
        }
        if entry.uncompressed > MAX_FILE {
            bail!("it is too big");
        }
        let mut file = File::open(&self.path)?;
        // The entry's own header: offset, size, uncompressed size, method, hash, then for a
        // compressed file its blocks, then whether encrypted, then the block size.
        let blocks_count = if entry.method == 0 {
            0
        } else {
            let head = read_at(&mut file, entry.offset + 48, 4)?;
            u32::from_le_bytes(head.try_into().expect("four bytes")) as u64
        };
        let header =
            48 + if entry.method == 0 {
                0
            } else {
                4 + 16 * blocks_count
            } + 1
                + 4;
        let data = read_at(&mut file, entry.offset, header + entry.size)?;
        if entry.method == 0 {
            return Ok(data[header as usize..].to_vec());
        }
        let method = self
            .methods
            .get(entry.method as usize - 1)
            .map(String::as_str)
            .unwrap_or("");
        if method != "Oodle" {
            bail!("it is compressed with {method:?}, which this reader doesn't decode");
        }
        let mut r = Reader { b: &data, at: 52 };
        let blocks = (0..blocks_count)
            .map(|_| Ok((r.u64()?, r.u64()?)))
            .collect::<Result<Vec<_>>>()?;
        r.u8()?;
        let block_size = r.u32()? as u64;
        let mut out = Vec::with_capacity(entry.uncompressed as usize);
        for (start, end) in blocks {
            let want = block_size.min(entry.uncompressed - out.len() as u64) as usize;
            let input = data
                .get(start as usize..end as usize)
                .context("a compression block is outside the file's data")?;
            let mut buf = vec![0u8; want];
            let got = oozextract::Extractor::new()
                .read_from_slice(input, &mut buf)
                .map_err(|e| anyhow::anyhow!("decoding Oodle: {e}"))?;
            if got != want {
                bail!("a compression block decoded to {got} bytes, not {want}");
            }
            out.extend_from_slice(&buf);
        }
        if out.len() as u64 != entry.uncompressed {
            bail!(
                "it decoded to {} bytes, not {}",
                out.len(),
                entry.uncompressed
            );
        }
        Ok(out)
    }
}

/// A package holding `files`, uncompressed, as the game's are laid out: for tests, and for
/// trying the tools without the game.
pub fn build(mount: &str, files: &[(&str, Vec<u8>)]) -> Vec<u8> {
    fn fstring(out: &mut Vec<u8>, s: &str) {
        if s.is_empty() {
            out.extend_from_slice(&0i32.to_le_bytes());
        } else {
            out.extend_from_slice(&(s.len() as i32 + 1).to_le_bytes());
            out.extend_from_slice(s.as_bytes());
            out.push(0);
        }
    }
    let mut out = Vec::new();
    let mut encoded = Vec::new();
    let mut dirs: std::collections::BTreeMap<String, Vec<(String, i32)>> = Default::default();
    for (path, data) in files {
        let offset = out.len() as u64;
        // The entry's header, as before each file's data.
        out.extend_from_slice(&0i64.to_le_bytes());
        out.extend_from_slice(&(data.len() as i64).to_le_bytes());
        out.extend_from_slice(&(data.len() as i64).to_le_bytes());
        out.extend_from_slice(&0u32.to_le_bytes());
        out.extend_from_slice(&[0u8; 20]);
        out.push(0);
        out.extend_from_slice(&0u32.to_le_bytes());
        out.extend_from_slice(data);
        // Its encoded entry: 64 KiB blocks (32 << 11), no blocks, method 0, 32-bit sizes.
        let at = encoded.len() as i32;
        let flags: u32 = 32 | (1 << 30) | (1 << 29);
        encoded.extend_from_slice(&flags.to_le_bytes());
        encoded.extend_from_slice(&offset.to_le_bytes());
        encoded.extend_from_slice(&(data.len() as u32).to_le_bytes());
        let (dir, name) = match path.rfind('/') {
            Some(i) => (format!("/{}", &path[..=i]), path[i + 1..].to_owned()),
            None => ("/".to_owned(), path.to_string()),
        };
        dirs.entry(dir).or_default().push((name, at));
    }
    let mut dir_index = Vec::new();
    dir_index.extend_from_slice(&(dirs.len() as i32).to_le_bytes());
    for (dir, names) in &dirs {
        fstring(&mut dir_index, dir);
        dir_index.extend_from_slice(&(names.len() as i32).to_le_bytes());
        for (name, at) in names {
            fstring(&mut dir_index, name);
            dir_index.extend_from_slice(&at.to_le_bytes());
        }
    }
    let index_offset = out.len() as u64;
    let mut index = Vec::new();
    fstring(&mut index, mount);
    index.extend_from_slice(&(files.len() as i32).to_le_bytes());
    index.extend_from_slice(&0u64.to_le_bytes());
    index.extend_from_slice(&0u32.to_le_bytes()); // No path hash index.
    index.extend_from_slice(&1u32.to_le_bytes());
    // The directory index goes right after the primary index; its offset is known once the
    // primary index's length is: 8 + 8 + 20 for the fields still to come, the entries, and
    // the count of older-form entries.
    let dirs_offset = index_offset + index.len() as u64 + 36 + 4 + encoded.len() as u64 + 4;
    index.extend_from_slice(&(dirs_offset as i64).to_le_bytes());
    index.extend_from_slice(&(dir_index.len() as i64).to_le_bytes());
    index.extend_from_slice(&[0u8; 20]);
    index.extend_from_slice(&(encoded.len() as i32).to_le_bytes());
    index.extend_from_slice(&encoded);
    index.extend_from_slice(&0i32.to_le_bytes());
    out.extend_from_slice(&index);
    debug_assert_eq!(out.len() as u64, dirs_offset);
    out.extend_from_slice(&dir_index);
    // The footer.
    out.extend_from_slice(&[0u8; 16]);
    out.push(0);
    out.extend_from_slice(&MAGIC.to_le_bytes());
    out.extend_from_slice(&VERSION.to_le_bytes());
    out.extend_from_slice(&(index_offset as i64).to_le_bytes());
    out.extend_from_slice(&(index.len() as i64).to_le_bytes());
    out.extend_from_slice(&[0u8; 20]);
    let mut names = [0u8; 32 * METHOD_NAMES];
    names[..5].copy_from_slice(b"Oodle");
    out.extend_from_slice(&names);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_a_built_package() {
        let dir = std::env::temp_dir().join(format!("aogami-pak-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("test.pak");
        let files = [
            ("Blueprints/A.uexp", b"first".to_vec()),
            ("Blueprints/Item/B.uasset", vec![7u8; 1000]),
            ("C.txt", Vec::new()),
        ];
        std::fs::write(&path, build("../../../Project/Content/", &files)).unwrap();
        let pak = Pak::open(&path).unwrap();
        assert_eq!(pak.len(), 3);
        assert_eq!(
            pak.read("Project/Content/Blueprints/A.uexp").unwrap(),
            b"first"
        );
        assert_eq!(
            pak.read("Project/Content/Blueprints/Item/B.uasset")
                .unwrap(),
            vec![7u8; 1000]
        );
        assert_eq!(pak.read("Project/Content/C.txt").unwrap(), b"");
        assert!(pak.read("Project/Content/missing").is_err());
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn refuses_what_isnt_a_package() {
        let dir = std::env::temp_dir().join(format!("aogami-notpak-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("x.pak");
        std::fs::write(&path, vec![0u8; 4096]).unwrap();
        assert!(Pak::open(&path).is_err());
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
