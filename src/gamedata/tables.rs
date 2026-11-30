//! The two kinds of table the editor reads from the game's assets.
//!
//! - A **message table** (`ScriptMessageAsset`) holds one localised text per row, in row
//!   order. Each is an Unreal FText: a key of 32 hexadecimal digits as an FString, then the
//!   text as an FString (one byte per character, or UTF-16 when its length is negative). The
//!   rest of each row is tagged properties the editor doesn't need, so the texts are found by
//!   their keys.
//! - A **TBCR container** (`MMIAsset`'s `MyFmtData`) holds tables of fixed-size rows: `TBCR`,
//!   u32 header size, u32 table count, a u32 offset per table from the end of the header;
//!   each table `TBL1`, u32 size in bytes, u32 row size, 4 bytes, then its rows.

use anyhow::{bail, Result};

/// The texts in a message table's `.uexp`, in row order.
pub fn texts(uexp: &[u8]) -> Vec<String> {
    let mut out = Vec::new();
    let mut at = 0;
    while at + 41 <= uexp.len() {
        let is_key = uexp[at..at + 4] == [0x21, 0, 0, 0]
            && uexp[at + 36] == 0
            && uexp[at + 4..at + 36]
                .iter()
                .all(|b| b.is_ascii_digit() || (b'A'..=b'F').contains(b));
        if !is_key {
            at += 1;
            continue;
        }
        at += 37;
        let Some(len) = uexp.get(at..at + 4) else {
            break;
        };
        let n = i32::from_le_bytes(len.try_into().expect("four bytes"));
        at += 4;
        let text = if n > 0 {
            let end = (at + n as usize - 1).min(uexp.len());
            let s = uexp[at..end].iter().map(|&b| b as char).collect();
            at = end + 1;
            s
        } else if n < 0 {
            let units = n.unsigned_abs() as usize;
            let end = (at + units * 2).min(uexp.len());
            let words: Vec<u16> = uexp[at..end]
                .chunks_exact(2)
                .map(|p| u16::from_le_bytes([p[0], p[1]]))
                .take_while(|&u| u != 0)
                .collect();
            at = end;
            String::from_utf16_lossy(&words)
        } else {
            String::new()
        };
        out.push(text);
    }
    out
}

/// A message table's text for a row, or `None` for a row the game marks unused.
pub fn used(text: &str) -> Option<&str> {
    (!text.is_empty() && !text.starts_with("NOT USED")).then_some(text)
}

/// One table of a TBCR container.
pub struct Table<'a> {
    pub row_size: usize,
    pub rows: Vec<&'a [u8]>,
}

/// The tables in a TBCR container, wherever it starts in `uexp`.
pub fn tbcr(uexp: &[u8]) -> Result<Vec<Table<'_>>> {
    let Some(start) = uexp.windows(4).position(|w| w == b"TBCR") else {
        bail!("no TBCR tables");
    };
    let u32_at = |at: usize| -> Result<usize> {
        let Some(b) = uexp.get(at..at + 4) else {
            bail!("the tables end early");
        };
        Ok(u32::from_le_bytes(b.try_into().expect("four bytes")) as usize)
    };
    let header = u32_at(start + 4)?;
    let count = u32_at(start + 8)?;
    if count > 4096 {
        bail!("{count} tables");
    }
    let mut tables = Vec::with_capacity(count);
    for i in 0..count {
        let at = start + header + u32_at(start + 12 + i * 4)?;
        if uexp.get(at..at + 4) != Some(b"TBL1".as_slice()) {
            bail!("table {i} isn't where the container says");
        }
        let size = u32_at(at + 4)?;
        let row_size = u32_at(at + 8)?;
        let data = uexp
            .get(at + 16..at + 16 + size)
            .ok_or_else(|| anyhow::anyhow!("table {i} runs past the end"))?;
        if row_size == 0 || size % row_size != 0 {
            bail!("table {i} has rows of {row_size} bytes in {size}");
        }
        tables.push(Table {
            row_size,
            rows: data.chunks_exact(row_size).collect(),
        });
    }
    Ok(tables)
}

/// A message table's `.uexp` holding `texts`, as the game lays one out: for tests.
pub fn build_texts(texts: &[&str]) -> Vec<u8> {
    let mut out = vec![0u8; 0xc3];
    for (i, text) in texts.iter().enumerate() {
        out.extend_from_slice(&0x21i32.to_le_bytes());
        out.extend_from_slice(format!("{:032X}", i as u128 * 0x9E37_79B9).as_bytes());
        out.push(0);
        if text.is_ascii() {
            out.extend_from_slice(&(text.len() as i32 + 1).to_le_bytes());
            out.extend_from_slice(text.as_bytes());
            out.push(0);
        } else {
            let units: Vec<u16> = text.encode_utf16().collect();
            out.extend_from_slice(&(-(units.len() as i32 + 1)).to_le_bytes());
            for u in units.iter().chain([&0]) {
                out.extend_from_slice(&u.to_le_bytes());
            }
        }
        // The rest of a row: tagged properties the reader skips.
        out.extend_from_slice(&[0xdau8; 40]);
    }
    out
}

/// A TBCR container holding `tables` (row size, rows), after `skip` bytes: for tests.
pub fn build_tbcr(skip: usize, tables: &[(usize, Vec<Vec<u8>>)]) -> Vec<u8> {
    let mut out = vec![0u8; skip];
    let header = 12 + 4 * tables.len();
    out.extend_from_slice(b"TBCR");
    out.extend_from_slice(&(header as u32).to_le_bytes());
    out.extend_from_slice(&(tables.len() as u32).to_le_bytes());
    let mut body = Vec::new();
    for (row_size, rows) in tables {
        out.extend_from_slice(&(body.len() as u32).to_le_bytes());
        body.extend_from_slice(b"TBL1");
        body.extend_from_slice(&((row_size * rows.len()) as u32).to_le_bytes());
        body.extend_from_slice(&(*row_size as u32).to_le_bytes());
        body.extend_from_slice(&[0u8; 4]);
        for row in rows {
            assert_eq!(row.len(), *row_size);
            body.extend_from_slice(row);
        }
    }
    out.extend_from_slice(&body);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn texts_round_trip() {
        let names = ["NOT USED:ITEM_USE_00", "Life Stone", "Qadištu Periapt", ""];
        assert_eq!(texts(&build_texts(&names)), names);
        assert_eq!(used("NOT USED:ITEM_USE_00"), None);
        assert_eq!(used("Life Stone"), Some("Life Stone"));
    }

    #[test]
    fn tables_round_trip() {
        let built = build_tbcr(
            0x25,
            &[
                (4, vec![vec![1, 2, 3, 4], vec![5, 6, 7, 8]]),
                (2, vec![vec![9, 9]]),
            ],
        );
        let tables = tbcr(&built).unwrap();
        assert_eq!(tables.len(), 2);
        assert_eq!(tables[0].rows, vec![&[1u8, 2, 3, 4][..], &[5, 6, 7, 8][..]]);
        assert_eq!(tables[1].row_size, 2);
    }
}
