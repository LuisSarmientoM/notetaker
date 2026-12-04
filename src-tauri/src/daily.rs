use chrono::NaiveDate;

/// The vault-relative folder and unique title for a daily note.
pub fn daily_location(date: NaiveDate) -> (String, String) {
    (
        format!("Diario/{}", date.format("%Y/%m")),
        date.format("%d-%m-%Y").to_string(),
    )
}
