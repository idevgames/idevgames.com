//! Civil-date conversion at the HTML boundary.
//!
//! The admin form edits a date-only string (`2024-01-23`). Stored timestamps
//! are defined as *midnight UTC* on that civil date, so neither the browser's
//! timezone nor the server's can shift the calendar day.

use jiff::{Timestamp, civil::Date, tz::TimeZone};

/// Parses the form's `YYYY-MM-DD` value.
pub fn parse_date(value: &str) -> Option<Date> {
    value.trim().parse::<Date>().ok()
}

/// Midnight UTC on `date`.
pub fn to_timestamp(date: Date) -> Timestamp {
    date.to_zoned_datetime(TimeZone::UTC)
        .expect("a civil date maps to a UTC instant")
        .timestamp()
}

/// The civil date a stored timestamp falls on, read in UTC.
pub fn to_date(timestamp: Timestamp) -> Date {
    timestamp.to_zoned_datetime(TimeZone::UTC).date()
}

/// Today's civil date, used as the default for a new form.
pub fn today() -> String {
    jiff::Timestamp::now()
        .to_zoned_datetime(TimeZone::UTC)
        .date()
        .to_string()
}

/// The value an `<input type="date">` expects for a stored timestamp.
pub fn form_value(timestamp: Timestamp) -> String {
    to_date(timestamp).to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn form_dates_round_trip_at_midnight_utc() {
        let date = parse_date("2024-01-23").unwrap();
        let timestamp = to_timestamp(date);
        assert_eq!(timestamp.to_string(), "2024-01-23T00:00:00Z");
        assert_eq!(to_date(timestamp), date);
        assert_eq!(form_value(timestamp), "2024-01-23");
    }

    #[test]
    fn timestamps_with_time_of_day_keep_their_utc_civil_date() {
        let timestamp: Timestamp = "2021-01-23T23:59:59Z".parse().unwrap();
        assert_eq!(form_value(timestamp), "2021-01-23");
    }

    #[test]
    fn malformed_input_is_rejected() {
        assert!(parse_date("2024-13-01").is_none());
        assert!(parse_date("not a date").is_none());
        assert!(parse_date("").is_none());
    }
}
