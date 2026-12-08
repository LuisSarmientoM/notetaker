use chrono::NaiveDate;

/// A strict `YYYY-MM-DD` calendar date (zero-padded, real day).
pub fn parse_iso_date(value: &str) -> Option<NaiveDate> {
    let bytes = value.as_bytes();
    if bytes.len() != 10 || bytes[4] != b'-' || bytes[7] != b'-' {
        return None;
    }
    NaiveDate::parse_from_str(value, "%Y-%m-%d").ok()
}

/// The vault-relative folder and unique title for a daily note.
pub fn daily_location(date: NaiveDate) -> (String, String) {
    (
        format!("Diario/{}", date.format("%Y/%m")),
        date.format("%d-%m-%Y").to_string(),
    )
}
