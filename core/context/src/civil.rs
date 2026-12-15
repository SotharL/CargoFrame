//! Dates from a count of days since 1970-01-01 and back, in the proleptic Gregorian calendar
//! (Howard Hinnant's algorithms), for the few places that write a date without a time-zone
//! database: a capture's time in UTC, a share's folder by day, a post's time.

/// The date `days` after 1970-01-01: (year, month 1–12, day 1–31).
pub fn date_of_days(days: i64) -> (i64, u32, u32) {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    (
        yoe + era * 400 + i64::from(month <= 2),
        month as u32,
        day as u32,
    )
}

/// The days from 1970-01-01 to a date (month 1–12).
pub fn days_of_date(year: i64, month: u32, day: u32) -> i64 {
    let (m, d) = (i64::from(month), i64::from(day));
    let y = if m <= 2 { year - 1 } else { year };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let doy = (153 * ((m + 9) % 12) + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

/// Seconds since 1970 (UTC) as `2026-11-08T10:30:00Z`.
pub fn iso_utc(secs: u64) -> String {
    let (y, m, d) = date_of_days((secs / 86_400) as i64);
    let rest = secs % 86_400;
    format!(
        "{y:04}-{m:02}-{d:02}T{:02}:{:02}:{:02}Z",
        rest / 3600,
        rest % 3600 / 60,
        rest % 60
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn days_and_dates_go_both_ways_across_leap_years_and_eras() {
        assert_eq!(date_of_days(0), (1970, 1, 1));
        assert_eq!(days_of_date(1970, 1, 1), 0);
        for (y, m, d) in [
            (2024, 2, 29),
            (2000, 3, 1),
            (1969, 12, 31),
            (2026, 12, 31),
            (2100, 3, 1),
        ] {
            assert_eq!(date_of_days(days_of_date(y, m, d)), (y, m, d));
        }
        assert_eq!(iso_utc(1_778_236_200), "2026-05-08T10:30:00Z");
    }
}
