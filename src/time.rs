//! Dates, without a date library: for the time a save was made and the names of backups.

/// Ticks of 100 ns from 1 January 0001 to 1 January 1970, as Unreal's FDateTime counts them.
const UNIX_EPOCH_TICKS: i64 = 621_355_968_000_000_000;

/// The year, month and day `days` after 1 January 1970.
fn civil(days: i64) -> (i64, u32, u32) {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let month = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    let year = yoe + era * 400 + i64::from(month <= 2);
    (year, month, day)
}

/// Seconds since 1970 as `2026-11-30 16:05:09`.
pub fn format(secs: i64) -> String {
    let (y, mo, d) = civil(secs.div_euclid(86_400));
    let s = secs.rem_euclid(86_400);
    format!(
        "{y:04}-{mo:02}-{d:02} {:02}:{:02}:{:02}",
        s / 3600,
        s / 60 % 60,
        s % 60
    )
}

/// Seconds since 1970 as `20261130-160509`, for file names.
pub fn stamp(secs: i64) -> String {
    format(secs)
        .replace('-', "")
        .replace(' ', "-")
        .replace(':', "")
}

/// An Unreal FDateTime as seconds since 1970.
pub fn from_ticks(ticks: u64) -> i64 {
    (ticks as i64 - UNIX_EPOCH_TICKS).div_euclid(10_000_000)
}

pub fn to_ticks(secs: i64) -> u64 {
    (secs * 10_000_000 + UNIX_EPOCH_TICKS) as u64
}

/// The clock, as seconds since 1970.
pub fn now() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

/// Seconds of play as `41h 07m`.
pub fn play_time(secs: u64) -> String {
    format!("{}h {:02}m", secs / 3600, secs / 60 % 60)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dates() {
        assert_eq!(format(0), "1970-01-01 00:00:00");
        assert_eq!(format(1_796_054_709), "2026-11-30 16:05:09");
        assert_eq!(stamp(1_796_054_709), "20261130-160509");
        assert_eq!(format(951_782_400), "2000-02-29 00:00:00");
        assert_eq!(from_ticks(to_ticks(1_796_054_709)), 1_796_054_709);
        assert_eq!(play_time(148_020), "41h 07m");
    }
}
