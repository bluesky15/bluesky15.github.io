//! Pure epoch-millis -> UTC date/time conversion (no Workers/runtime APIs),
//! so it can be unit-tested with plain `rustc --test`.

use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DateTimeUtc {
    pub year: i64,
    pub month: u32,
    pub day: u32,
    pub hour: u32,
    pub minute: u32,
    pub second: u32,
}

impl DateTimeUtc {
    pub fn from_epoch_millis(millis: u64) -> Self {
        let millis_of_day = millis % 86_400_000;
        let days = (millis / 86_400_000) as i64;

        // Civil-from-days algorithm (Howard Hinnant), proleptic Gregorian.
        let z = days + 719_468;
        let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
        let doe = z - era * 146_097; // [0, 146096]
        let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365; // [0, 399]
        let y = yoe + era * 400;
        let doy = doe - (365 * yoe + yoe / 4 - yoe / 100); // [0, 365]
        let mp = (5 * doy + 2) / 153; // [0, 11]
        let day = (doy - (153 * mp + 2) / 5 + 1) as u32; // [1, 31]
        let month = if mp < 10 { mp + 3 } else { mp - 9 } as u32; // [1, 12]
        let year = if month <= 2 { y + 1 } else { y };

        Self {
            year,
            month,
            day,
            hour: (millis_of_day / 3_600_000) as u32,
            minute: ((millis_of_day % 3_600_000) / 60_000) as u32,
            second: ((millis_of_day % 60_000) / 1_000) as u32,
        }
    }
}

impl fmt::Display for DateTimeUtc {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{:04}-{:02}-{:02} {:02}:{:02}:{:02} UTC",
            self.year, self.month, self.day, self.hour, self.minute, self.second
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fmt(millis: u64) -> String {
        DateTimeUtc::from_epoch_millis(millis).to_string()
    }

    #[test]
    fn epoch() {
        assert_eq!(fmt(0), "1970-01-01 00:00:00 UTC");
    }

    #[test]
    fn known_dates() {
        assert_eq!(fmt(1_704_067_200_000), "2024-01-01 00:00:00 UTC");
        assert_eq!(fmt(951_782_400_000), "2000-02-29 00:00:00 UTC"); // leap day
        assert_eq!(fmt(4_102_444_800_000), "2100-01-01 00:00:00 UTC"); // 2100 not leap
    }

    #[test]
    fn time_of_day() {
        // 2025-12-19 08:00:00 UTC + 1h 2m 3s
        assert_eq!(
            fmt(1_766_131_200_000 + 3_723_000),
            "2025-12-19 09:02:03 UTC"
        );
    }
}
