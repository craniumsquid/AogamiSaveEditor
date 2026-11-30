//! Comparing two decrypted saves, to find where a value is kept: save, change one thing in
//! the game, save again, and compare.

use crate::layout;

/// A run of bytes that differ, `start..end`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Run {
    pub start: usize,
    pub end: usize,
}

/// Runs closer than this are joined, so that a number whose middle byte is unchanged shows as
/// one change.
const JOIN: usize = 3;

/// Where `a` and `b` differ. Bytes past the end of the shorter are left out.
pub fn runs(a: &[u8], b: &[u8]) -> Vec<Run> {
    let mut out: Vec<Run> = Vec::new();
    for i in (0..a.len().min(b.len())).filter(|&i| a[i] != b[i]) {
        match out.last_mut() {
            Some(run) if i - run.end <= JOIN => run.end = i + 1,
            _ => out.push(Run {
                start: i,
                end: i + 1,
            }),
        }
    }
    out
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

/// A line per run: where, what it is if known, and the bytes before and after. The hash is
/// left out, since it changes whenever anything does.
pub fn report(a: &[u8], b: &[u8]) -> Vec<String> {
    let mut lines: Vec<String> = runs(a, b)
        .into_iter()
        .filter(|r| r.start >= crate::container::HASH_LEN)
        .map(|r| {
            let mut line = format!(
                "{:#08x}..{:#08x}  {:<28} {} -> {}",
                r.start,
                r.end,
                layout::describe(r.start),
                hex(&a[r.start..r.end]),
                hex(&b[r.start..r.end])
            );
            // A number field that changed: its values too.
            if let Some(f) = layout::FIELDS
                .iter()
                .find(|f| f.offset <= r.start && r.end <= f.end() && f.ty.max().is_some())
            {
                let value = |s: &[u8]| {
                    let mut buf = [0u8; 8];
                    buf[..f.ty.size()].copy_from_slice(&s[f.offset..f.end()]);
                    u64::from_le_bytes(buf)
                };
                line += &format!("  ({} -> {})", value(a), value(b));
            }
            line
        })
        .collect();
    if a.len() != b.len() {
        lines.push(format!("sizes differ: {} and {} bytes", a.len(), b.len()));
    }
    lines
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn near_changes_join() {
        let a = [0u8; 32];
        let mut b = a;
        b[4] = 1;
        b[6] = 1;
        b[20] = 1;
        assert_eq!(
            runs(&a, &b),
            vec![Run { start: 4, end: 7 }, Run { start: 20, end: 21 }]
        );
    }
}
