//! Note templates stored in the vault's `Plantillas/` folder.
//!
//! A template is an ordinary Markdown note. Rendering drops its frontmatter
//! (the new note is stamped with its own metadata) and substitutes
//! `{{date}}`, `{{time}}`, `{{title}}` and `{{yesterday}}`. Unknown
//! placeholders are left as written.

use crate::daily::daily_location;
use crate::vault::{Error, Vault};
use chrono::{NaiveDate, NaiveDateTime};

/// Vault-relative folder that holds templates. Notes here are excluded from
/// search, tags and tasks.
pub const FOLDER: &str = "Plantillas";

/// Template used for daily notes, when present.
pub const DAILY: &str = "Diario";

/// Whether a vault-relative folder is the templates folder or inside it.
pub fn is_template_folder(folder: &str) -> bool {
    let key = folder.to_lowercase();
    let base = FOLDER.to_lowercase();
    key == base || key.starts_with(&format!("{base}/"))
}

pub struct Vars<'a> {
    pub now: NaiveDateTime,
    pub title: &'a str,
    /// Title of the most recent daily note before today, if any.
    pub yesterday: Option<&'a str>,
}

pub fn render(template: &str, vars: &Vars<'_>) -> String {
    let body = crate::meta::split(template).1;
    let yesterday = vars.yesterday.map(|title| format!("[[{title}]]")).unwrap_or_default();
    body.replace("{{date}}", &vars.now.format("%d-%m-%Y").to_string())
        .replace("{{time}}", &vars.now.format("%H:%M").to_string())
        .replace("{{title}}", vars.title)
        .replace("{{yesterday}}", &yesterday)
}

/// Parses a daily-note title (`dd-mm-yyyy`).
pub fn daily_date(title: &str) -> Option<NaiveDate> {
    NaiveDate::parse_from_str(title, "%d-%m-%Y").ok().filter(|date| date.format("%d-%m-%Y").to_string() == title)
}

/// Template names (titles of notes in `Plantillas/`), sorted.
pub fn list(vault: &Vault) -> Result<Vec<String>, Error> {
    let mut names: Vec<String> = vault.list()?.into_iter()
        .filter(|note| is_template_folder(&note.folder()))
        .map(|note| note.title)
        .collect();
    names.sort_unstable_by_key(|name| name.to_lowercase());
    Ok(names)
}

fn find(vault: &Vault, name: &str) -> Result<Option<String>, Error> {
    let key = name.trim().to_lowercase();
    vault.list()?.into_iter()
        .find(|note| is_template_folder(&note.folder()) && note.title.to_lowercase() == key)
        .map(|note| vault.read(&note.title))
        .transpose()
}

/// Renders template `name` for a new note titled `title`.
pub fn note_body(vault: &Vault, name: &str, title: &str, now: NaiveDateTime) -> Result<String, Error> {
    let source = find(vault, name)?.ok_or_else(|| Error::TemplateNotFound(name.trim().to_owned()))?;
    let yesterday = previous_daily(vault, now.date())?;
    Ok(render(&source, &Vars { now, title, yesterday: yesterday.as_deref() }))
}

/// Body for today's daily note: the rendered `Diario` template, or empty.
pub fn daily_body(vault: &Vault, now: NaiveDateTime) -> Result<String, Error> {
    let Some(source) = find(vault, DAILY)? else { return Ok(String::new()) };
    let (_, title) = daily_location(now.date());
    let yesterday = previous_daily(vault, now.date())?;
    Ok(render(&source, &Vars { now, title: &title, yesterday: yesterday.as_deref() }))
}

/// Title of the most recent daily note dated before `date`.
pub fn previous_daily(vault: &Vault, date: NaiveDate) -> Result<Option<String>, Error> {
    Ok(vault.list()?.into_iter()
        .filter_map(|note| daily_date(&note.title).map(|day| (day, note.title)))
        .filter(|(day, _)| *day < date)
        .max_by_key(|(day, _)| *day)
        .map(|(_, title)| title))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(y: i32, m: u32, d: u32, h: u32, min: u32) -> NaiveDateTime {
        NaiveDate::from_ymd_opt(y, m, d).unwrap().and_hms_opt(h, min, 0).unwrap()
    }

    #[test]
    fn substitutes_every_variable() {
        let vars = Vars { now: at(2026, 12, 4, 9, 5), title: "Reunión", yesterday: Some("03-12-2026") };
        let out = render("# {{title}}\n{{date}} {{time}}\nAyer: {{yesterday}}\n", &vars);
        assert_eq!(out, "# Reunión\n04-12-2026 09:05\nAyer: [[03-12-2026]]\n");
    }

    #[test]
    fn drops_template_frontmatter_and_keeps_unknown_placeholders() {
        let vars = Vars { now: at(2026, 1, 2, 23, 59), title: "X", yesterday: None };
        let out = render("---\nsource: app\ncreated: 2020\n---\n{{foo}} {{yesterday}}|", &vars);
        assert_eq!(out, "{{foo}} |");
    }

    #[test]
    fn repeated_placeholders_are_all_replaced() {
        let vars = Vars { now: at(2026, 1, 2, 0, 0), title: "T", yesterday: None };
        assert_eq!(render("{{title}}{{title}}", &vars), "TT");
    }

    #[test]
    fn template_folder_matches_case_insensitively_and_nested() {
        assert!(is_template_folder("Plantillas"));
        assert!(is_template_folder("plantillas/Trabajo"));
        assert!(!is_template_folder("PlantillasViejas"));
        assert!(!is_template_folder(""));
    }

    #[test]
    fn daily_date_accepts_only_canonical_titles() {
        assert_eq!(daily_date("03-12-2026"), NaiveDate::from_ymd_opt(2026, 12, 3));
        assert_eq!(daily_date("3-12-2026"), None);
        assert_eq!(daily_date("Reunión"), None);
    }
}
