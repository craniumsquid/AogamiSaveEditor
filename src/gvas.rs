//! The Unreal Engine save header (`GVAS`) at `0x40` in a decrypted save.
//!
//! The game is built on Unreal Engine 4.27. Its saves start with the engine's standard
//! header, then the save class's name, then the game's own data. That data is **not** the
//! engine's tagged properties: the game writes its structures itself, so everything after
//! the class name is read by offset (see [`crate::layout`]).
//!
//! | Field | Type |
//! | --- | --- |
//! | magic | `GVAS` |
//! | save game version | i32 (2 in 4.27; 3 adds the UE5 package version below) |
//! | package version (UE4) | i32 |
//! | package version (UE5) | i32, only from save game version 3 |
//! | engine version | u16 major, u16 minor, u16 patch, u32 changelist, FString branch |
//! | custom version format | i32 (3: a GUID and an i32 each) |
//! | custom versions | i32 count, then count × (16-byte GUID, i32) |
//! | save class | FString |
//!
//! An FString is an i32 length counting the terminating NUL: positive for one byte per
//! character, negative for UTF-16, 0 for empty.

use anyhow::{bail, Context, Result};

/// The longest string the reader accepts, as a check against reading garbage.
const MAX_STRING: usize = 4096;
/// The most custom versions the reader accepts, as the same check.
const MAX_CUSTOM_VERSIONS: usize = 1024;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Encoding {
    /// Length 0: no characters and no terminator.
    Empty,
    /// One byte per character.
    Narrow,
    /// UTF-16.
    Wide,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FString {
    pub text: String,
    pub encoding: Encoding,
}

impl FString {
    pub fn narrow(text: &str) -> FString {
        FString {
            text: text.to_owned(),
            encoding: Encoding::Narrow,
        }
    }

    fn write(&self, out: &mut Vec<u8>) {
        match self.encoding {
            Encoding::Empty => out.extend_from_slice(&0i32.to_le_bytes()),
            Encoding::Narrow => {
                let chars: Vec<u8> = self.text.chars().map(|c| c as u32 as u8).collect();
                out.extend_from_slice(&(chars.len() as i32 + 1).to_le_bytes());
                out.extend_from_slice(&chars);
                out.push(0);
            }
            Encoding::Wide => {
                let units: Vec<u16> = self.text.encode_utf16().collect();
                out.extend_from_slice(&(-(units.len() as i32 + 1)).to_le_bytes());
                for unit in units.iter().chain([&0]) {
                    out.extend_from_slice(&unit.to_le_bytes());
                }
            }
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CustomVersion {
    pub guid: [u8; 16],
    pub version: i32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Header {
    pub save_game_version: i32,
    pub ue4_version: i32,
    pub ue5_version: Option<i32>,
    pub engine_major: u16,
    pub engine_minor: u16,
    pub engine_patch: u16,
    pub engine_changelist: u32,
    pub branch: FString,
    pub custom_format: i32,
    pub custom_versions: Vec<CustomVersion>,
    pub class: FString,
}

struct Reader<'a> {
    data: &'a [u8],
    pos: usize,
}

impl Reader<'_> {
    fn bytes(&mut self, n: usize) -> Result<&[u8]> {
        let end = self
            .pos
            .checked_add(n)
            .filter(|&end| end <= self.data.len());
        let Some(end) = end else {
            bail!("the header ends early, at byte {:#x}", self.pos);
        };
        let out = &self.data[self.pos..end];
        self.pos = end;
        Ok(out)
    }
    fn u16(&mut self) -> Result<u16> {
        Ok(u16::from_le_bytes(self.bytes(2)?.try_into()?))
    }
    fn u32(&mut self) -> Result<u32> {
        Ok(u32::from_le_bytes(self.bytes(4)?.try_into()?))
    }
    fn i32(&mut self) -> Result<i32> {
        Ok(i32::from_le_bytes(self.bytes(4)?.try_into()?))
    }
    fn fstring(&mut self) -> Result<FString> {
        let at = self.pos;
        let len = self.i32()?;
        if len == 0 {
            return Ok(FString {
                text: String::new(),
                encoding: Encoding::Empty,
            });
        }
        let count = len.unsigned_abs() as usize;
        if count > MAX_STRING {
            bail!("a string at {at:#x} claims {count} characters");
        }
        if len > 0 {
            let bytes = self.bytes(count)?;
            let Some((&0, chars)) = bytes.split_last() else {
                bail!("the string at {at:#x} has no terminator");
            };
            Ok(FString {
                text: chars.iter().map(|&b| b as char).collect(),
                encoding: Encoding::Narrow,
            })
        } else {
            let bytes = self.bytes(count * 2)?;
            let units: Vec<u16> = bytes
                .chunks_exact(2)
                .map(|p| u16::from_le_bytes([p[0], p[1]]))
                .collect();
            let Some((&0, chars)) = units.split_last() else {
                bail!("the string at {at:#x} has no terminator");
            };
            Ok(FString {
                text: String::from_utf16(chars)
                    .with_context(|| format!("the string at {at:#x} isn't valid UTF-16"))?,
                encoding: Encoding::Wide,
            })
        }
    }
}

impl Header {
    /// Reads the header from `data`, which starts at the `GVAS` signature. Returns it and its
    /// length in bytes: the game's own data starts there.
    pub fn read(data: &[u8]) -> Result<(Header, usize)> {
        let mut r = Reader { data, pos: 0 };
        if r.bytes(4)? != b"GVAS" {
            bail!("no GVAS signature");
        }
        let save_game_version = r.i32()?;
        if !(1..=3).contains(&save_game_version) {
            bail!("unknown save game version {save_game_version}");
        }
        let ue4_version = r.i32()?;
        let ue5_version = match save_game_version >= 3 {
            true => Some(r.i32()?),
            false => None,
        };
        let engine_major = r.u16()?;
        let engine_minor = r.u16()?;
        let engine_patch = r.u16()?;
        let engine_changelist = r.u32()?;
        let branch = r.fstring()?;
        let custom_format = r.i32()?;
        if custom_format != 3 {
            bail!("custom versions in format {custom_format}, which this reader doesn't know");
        }
        let count = r.i32()?;
        if count < 0 || count as usize > MAX_CUSTOM_VERSIONS {
            bail!("{count} custom versions");
        }
        let mut custom_versions = Vec::with_capacity(count as usize);
        for _ in 0..count {
            let guid = r.bytes(16)?.try_into()?;
            let version = r.i32()?;
            custom_versions.push(CustomVersion { guid, version });
        }
        let class = r.fstring()?;
        let header = Header {
            save_game_version,
            ue4_version,
            ue5_version,
            engine_major,
            engine_minor,
            engine_patch,
            engine_changelist,
            branch,
            custom_format,
            custom_versions,
            class,
        };
        Ok((header, r.pos))
    }

    /// The header as bytes, the signature included.
    pub fn write(&self) -> Vec<u8> {
        let mut out = b"GVAS".to_vec();
        out.extend_from_slice(&self.save_game_version.to_le_bytes());
        out.extend_from_slice(&self.ue4_version.to_le_bytes());
        if let Some(v) = self.ue5_version {
            out.extend_from_slice(&v.to_le_bytes());
        }
        out.extend_from_slice(&self.engine_major.to_le_bytes());
        out.extend_from_slice(&self.engine_minor.to_le_bytes());
        out.extend_from_slice(&self.engine_patch.to_le_bytes());
        out.extend_from_slice(&self.engine_changelist.to_le_bytes());
        self.branch.write(&mut out);
        out.extend_from_slice(&self.custom_format.to_le_bytes());
        out.extend_from_slice(&(self.custom_versions.len() as i32).to_le_bytes());
        for v in &self.custom_versions {
            out.extend_from_slice(&v.guid);
            out.extend_from_slice(&v.version.to_le_bytes());
        }
        self.class.write(&mut out);
        out
    }

    /// The engine version as Unreal writes it, such as `4.27.2-0+++UE4+Release-4.27`.
    pub fn engine(&self) -> String {
        format!(
            "{}.{}.{}-{}+{}",
            self.engine_major,
            self.engine_minor,
            self.engine_patch,
            self.engine_changelist,
            self.branch.text
        )
    }
}
