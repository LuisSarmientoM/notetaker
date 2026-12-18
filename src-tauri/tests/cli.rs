//! Integration tests for the `sarmu-notes` agent CLI (PLAN section 9).
//!
//! Every test passes `--vault <tempdir>` and points `HOME` at a temporary
//! directory, so the index and config never touch the user's real data.

use assert_cmd::Command;
use predicates::prelude::*;
use std::fs;
use std::path::Path;
use tempfile::{TempDir, tempdir};

struct Env {
    home: TempDir,
    vault: TempDir,
}

impl Env {
    fn new() -> Self {
        Self { home: tempdir().unwrap(), vault: tempdir().unwrap() }
    }

    fn bare(&self) -> Command {
        let mut cmd = Command::cargo_bin("sarmu-notes").unwrap();
        cmd.env("HOME", self.home.path()).env_remove("NOTES_VAULT");
        cmd
    }

    fn cmd(&self, args: &[&str]) -> Command {
        let mut cmd = self.bare();
        cmd.arg("--vault").arg(self.vault.path()).args(args);
        cmd
    }

    fn file(&self, title: &str) -> std::path::PathBuf {
        self.vault.path().join(format!("{title}.md"))
    }

    fn files(&self) -> Vec<String> {
        let mut names: Vec<String> = fs::read_dir(self.vault.path())
            .unwrap()
            .map(|e| e.unwrap().file_name().into_string().unwrap())
            .collect();
        names.sort();
        names
    }
}

fn write(path: &Path, content: &str) {
    fs::write(path, content).unwrap();
}

/// Replaces RFC 3339 timestamps with `<ts>` so frontmatter can be compared exactly.
fn normalized(path: &Path) -> String {
    let stamp = regex::Regex::new(r"\d{4}-\d{2}-\d{2}T\d{2}:\d{2}:\d{2}(Z|[+-]\d{2}:\d{2})").unwrap();
    stamp.replace_all(&fs::read_to_string(path).unwrap(), "<ts>").into_owned()
}

const AGENT_NEW: &str = "---\nsource: agent\ncreated: <ts>\nupdated: <ts>\nupdated_by: agent\n---\n";

// --- create -----------------------------------------------------------------

#[test]
fn create_writes_stdin_and_reports() {
    let env = Env::new();
    env.cmd(&["create", "Ideas"]).write_stdin("hello #idea\n").assert()
        .code(0).stdout("created: Ideas\n").stderr("");
    assert_eq!(normalized(&env.file("Ideas")), format!("{AGENT_NEW}hello #idea\n"));
}

#[test]
fn create_rejects_existing_title_and_leaves_file_byte_identical() {
    let env = Env::new();
    write(&env.file("Ideas"), "original\r\nbytes");
    env.cmd(&["create", "ideas"]).write_stdin("new").assert()
        .code(1).stdout("").stderr("error: a note titled \"ideas\" already exists\n");
    assert_eq!(fs::read(env.file("Ideas")).unwrap(), b"original\r\nbytes");
    assert_eq!(env.files(), ["Ideas.md"]);
}

#[test]
fn create_rejects_invalid_title() {
    let env = Env::new();
    env.cmd(&["create", "a/b"]).write_stdin("x").assert()
        .code(1).stdout("")
        .stderr("error: invalid title \"a/b\": contains forbidden character '/'\n");
    assert!(env.files().is_empty());
}

#[test]
fn create_rejects_empty_content() {
    let env = Env::new();
    env.cmd(&["create", "Ideas"]).write_stdin("").assert()
        .code(1).stdout("").stderr("error: empty content\n");
    assert!(env.files().is_empty());
}

// --- append -----------------------------------------------------------------

#[test]
fn append_trims_trailing_newlines_and_joins_with_blank_line() {
    let env = Env::new();
    write(&env.file("Log"), "first\n\n\n");
    env.cmd(&["append", "log"]).write_stdin("second\n").assert()
        .code(0).stdout("appended: log\n").stderr("");
    // A note without frontmatter gets created (file birth time), updated and updated_by, never a source.
    assert_eq!(normalized(&env.file("Log")),
        "---\ncreated: <ts>\nupdated: <ts>\nupdated_by: agent\n---\nfirst\n\nsecond\n");
    assert_eq!(env.files(), ["Log.md"]);
}

#[test]
fn append_creates_missing_note() {
    let env = Env::new();
    env.cmd(&["append", "New"]).write_stdin("body").assert()
        .code(0).stdout("created: New\n").stderr("");
    assert_eq!(normalized(&env.file("New")), format!("{AGENT_NEW}body"));
}

#[test]
fn append_to_an_app_note_records_the_agent_as_last_editor() {
    let env = Env::new();
    write(&env.file("Mine"), "---\nsource: app\ncreated: 2026-01-01T10:00:00-05:00\nupdated: 2026-01-01T10:00:00-05:00\nupdated_by: app\nkeep: me\n---\nhuman text\n");
    env.cmd(&["append", "Mine"]).write_stdin("agent text\n").assert()
        .code(0).stdout("appended: Mine\n").stderr("");
    assert_eq!(normalized(&env.file("Mine")),
        "---\nsource: app\ncreated: <ts>\nupdated: <ts>\nupdated_by: agent\nkeep: me\n---\nhuman text\n\nagent text\n");
    assert!(fs::read_to_string(env.file("Mine")).unwrap().contains("created: 2026-01-01T10:00:00-05:00"));
}

#[test]
fn append_rejects_empty_content_without_writing() {
    let env = Env::new();
    write(&env.file("Log"), "first");
    env.cmd(&["append", "Log"]).write_stdin("").assert()
        .code(1).stdout("").stderr("error: empty content\n");
    assert_eq!(fs::read(env.file("Log")).unwrap(), b"first");
}

#[test]
fn append_rejects_invalid_title() {
    let env = Env::new();
    env.cmd(&["append", "a:b"]).write_stdin("x").assert()
        .code(1).stdout("")
        .stderr("error: invalid title \"a:b\": contains forbidden character ':'\n");
    assert!(env.files().is_empty());
}

// --- read -------------------------------------------------------------------

#[test]
fn read_prints_content_exactly() {
    let env = Env::new();
    write(&env.file("Note"), "line 1\n\tline 2 no newline");
    env.cmd(&["read", "NOTE"]).assert()
        .code(0).stdout("line 1\n\tline 2 no newline").stderr("");
}

#[test]
fn read_missing_note_fails() {
    let env = Env::new();
    env.cmd(&["read", "Ghost"]).assert()
        .code(1).stdout("").stderr("error: note \"Ghost\" not found\n");
}

// --- search -----------------------------------------------------------------

#[test]
fn search_sees_files_written_outside_and_flattens_snippets() {
    let env = Env::new();
    write(&env.file("Cooking"), "Recipe:\tjalapeño\nsalsa verde");
    write(&env.file("Other"), "nothing here");
    let out = env.cmd(&["search", "jalapeno"]).assert().code(0).stderr("").get_output().stdout.clone();
    let out = String::from_utf8(out).unwrap();
    let lines: Vec<&str> = out.lines().collect();
    assert_eq!(lines.len(), 1, "{out}");
    let (title, snippet) = lines[0].split_once('\t').unwrap();
    assert_eq!(title, "Cooking");
    assert!(snippet.contains("jalapeño"), "{snippet}");
    assert!(!snippet.contains('\t') && !snippet.contains('\n'));

    // A later external edit is picked up by the startup scan.
    fs::remove_file(env.file("Cooking")).unwrap();
    env.cmd(&["search", "jalapeno"]).assert().code(0).stdout("").stderr("");
}

#[test]
fn search_tolerates_fts_syntax_characters() {
    let env = Env::new();
    write(&env.file("A"), "text");
    env.cmd(&["search", "\"* ( -"]).assert().code(0).stdout("").stderr("");
}

// --- backlinks --------------------------------------------------------------

#[test]
fn backlinks_lists_referencing_notes() {
    let env = Env::new();
    write(&env.file("Target"), "t");
    write(&env.file("One"), "see [[target]]");
    write(&env.file("Two"), "see [[Target]] and [[Target]]");
    write(&env.file("Three"), "no link");
    let out = env.cmd(&["backlinks", "Target"]).assert().code(0).stderr("").get_output().stdout.clone();
    let mut titles: Vec<String> = String::from_utf8(out).unwrap().lines().map(str::to_owned).collect();
    titles.sort();
    assert_eq!(titles, ["One", "Two"]);
}

// --- tags -------------------------------------------------------------------

#[test]
fn tags_lists_counts_descending() {
    let env = Env::new();
    write(&env.file("A"), "#common #rare");
    write(&env.file("B"), "#common");
    env.cmd(&["tags"]).assert().code(0).stdout("common\t2\nrare\t1\n").stderr("");
}

// --- writes reindex ---------------------------------------------------------

#[test]
fn created_note_is_searchable_and_tagged() {
    let env = Env::new();
    env.cmd(&["create", "Fresh"]).write_stdin("unique word #fresh [[Other]]").assert().code(0);
    env.cmd(&["tags"]).assert().code(0).stdout("fresh\t1\n");
    env.cmd(&["backlinks", "Other"]).assert().code(0).stdout("Fresh\n");
}

// --- vault resolution -------------------------------------------------------

#[test]
fn vault_from_environment_variable() {
    let env = Env::new();
    write(&env.file("Env"), "from env");
    env.bare().env("NOTES_VAULT", env.vault.path()).args(["read", "Env"]).assert()
        .code(0).stdout("from env");
}

#[test]
fn flag_wins_over_environment_variable() {
    let env = Env::new();
    let other = tempdir().unwrap();
    write(&env.file("Flag"), "from flag");
    env.bare().env("NOTES_VAULT", other.path())
        .arg("--vault").arg(env.vault.path()).args(["read", "Flag"]).assert()
        .code(0).stdout("from flag");
}

#[test]
fn vault_from_app_config() {
    let env = Env::new();
    write(&env.file("Cfg"), "from config");
    let base = notetaker_lib::config::config_path(None).unwrap();
    // Reproduce the app's config path under the temporary HOME.
    let rel = base.strip_prefix(dirs::home_dir().unwrap()).unwrap().to_owned();
    let cfg = env.home.path().join(rel);
    fs::create_dir_all(cfg.parent().unwrap()).unwrap();
    fs::write(&cfg, serde_json::json!({ "vault": env.vault.path() }).to_string()).unwrap();
    env.bare().args(["read", "Cfg"]).assert().code(0).stdout("from config");
}

#[test]
fn missing_vault_is_an_error() {
    let env = Env::new();
    env.bare().args(["tags"]).assert().code(1).stdout("").stderr(
        "error: no vault configured (use --vault, NOTES_VAULT or choose a folder in the app)\n",
    );
}

// --- usage ------------------------------------------------------------------

#[test]
fn usage_errors_exit_2() {
    let env = Env::new();
    env.cmd(&["frobnicate"]).assert().code(2).stdout("").stderr(predicate::str::contains("frobnicate"));
    env.cmd(&["create"]).assert().code(2).stdout("");
}

// --- folders ----------------------------------------------------------------

#[test]
fn create_with_folder_writes_inside_it() {
    let env = Env::new();
    env.cmd(&["create", "Plan", "--folder", "Proyectos/Atlas"]).write_stdin("x").assert()
        .code(0).stdout("created: Proyectos/Atlas/Plan\n").stderr("");
    assert!(env.vault.path().join("Proyectos/Atlas/Plan.md").is_file());
    env.cmd(&["read", "plan"]).assert().code(0).stderr("");
}

#[test]
fn create_with_invalid_folder_writes_nothing() {
    let env = Env::new();
    env.cmd(&["create", "Plan", "--folder", "../x"]).write_stdin("x").assert()
        .code(1).stdout("")
        .stderr("error: invalid folder \"../x\": segment \"..\" cannot start with '.'\n");
    assert!(env.files().is_empty());
}

#[test]
fn append_finds_a_note_in_any_folder() {
    let env = Env::new();
    fs::create_dir_all(env.vault.path().join("Diario")).unwrap();
    write(&env.vault.path().join("Diario/Log.md"), "first");
    env.cmd(&["append", "log"]).write_stdin("second").assert()
        .code(0).stdout("appended: log\n").stderr("");
    assert!(fs::read_to_string(env.vault.path().join("Diario/Log.md")).unwrap().contains("second"));
    assert_eq!(env.files(), ["Diario"]);
}

#[test]
fn append_rejects_mismatched_folders_without_writing() {
    for (actual, requested, stderr) in [
        ("Diario", "/ Archivo /", "error: note \"Log\" is in folder \"Diario\", not \"Archivo\"\n"),
        ("Diario", "", "error: note \"Log\" is in folder \"Diario\", not the vault root\n"),
        ("", "Archivo", "error: note \"Log\" is in folder the vault root, not \"Archivo\"\n"),
    ] {
        let env = Env::new();
        let dir = env.vault.path().join(actual);
        fs::create_dir_all(&dir).unwrap();
        let note = dir.join("Log.md");
        write(&note, "original\r\nbytes");

        env.cmd(&["append", "Log", "--folder", requested]).write_stdin("must not be saved").assert()
            .code(1).stdout("").stderr(stderr);
        assert_eq!(fs::read(&note).unwrap(), b"original\r\nbytes");
        assert_eq!(fs::read_dir(&dir).unwrap().count(), 1);
        assert_eq!(env.files(), [if actual.is_empty() { "Log.md" } else { actual }]);
        assert_eq!(fs::read_dir(env.home.path()).unwrap().count(), 0);
    }
}

#[test]
fn append_uses_a_matching_or_new_normalized_folder() {
    let env = Env::new();
    for (text, output) in [("first", "created: Log\n"), ("second", "appended: Log\n")] {
        env.cmd(&["append", "Log", "--folder", "/Diario/ 2026 /"]).write_stdin(text).assert()
            .code(0).stdout(output).stderr("");
    }
    assert_eq!(normalized(&env.vault.path().join("Diario/2026/Log.md")),
        format!("{AGENT_NEW}first\n\nsecond"));
    assert_eq!(env.files(), ["Diario"]);
}

#[test]
fn move_changes_the_folder_and_keeps_links() {
    let env = Env::new();
    write(&env.file("Plan"), "plan body");
    write(&env.file("Index"), "see [[Plan]]");
    env.cmd(&["move", "plan", "Archivo"]).assert()
        .code(0).stdout("moved: Plan -> Archivo/Plan\n").stderr("");
    assert_eq!(fs::read_to_string(env.vault.path().join("Archivo/Plan.md")).unwrap(), "plan body");
    env.cmd(&["backlinks", "Plan"]).assert().code(0).stdout("Index\n");
    env.cmd(&["move", "Plan", ""]).assert().code(0).stdout("moved: Archivo/Plan -> Plan\n");
    assert!(env.file("Plan").is_file());
    env.cmd(&["move", "Ghost", "x"]).assert().code(1).stdout("").stderr("error: note \"Ghost\" not found\n");
}

#[test]
fn search_accepts_filters() {
    let env = Env::new();
    write(&env.file("A"), "palabra #proyecto");
    write(&env.file("B"), "palabra");
    env.cmd(&["search", "tag:proyecto palabra"]).assert().code(0).stdout("A\tpalabra #proyecto\n").stderr("");
    env.cmd(&["search", "tag:proyecto"]).assert().code(0).stdout("A\t\n").stderr("");
}

#[test]
fn search_accepts_a_short_tag_prefix() {
    let env = Env::new();
    write(&env.file("Database"), "databases #postgres");
    write(&env.file("Other"), "databases #composite");
    env.cmd(&["search", "t:pos"]).assert().code(0).stdout("Database\t\n").stderr("");
}

#[test]
fn search_help_describes_prefix_filters() {
    let env = Env::new();
    let help = env.cmd(&["search", "--help"]).assert().code(0).stderr("").get_output().stdout.clone();
    let help = String::from_utf8(help).unwrap();
    for term in ["t:", "f:", "s:", "case-insensitive prefixes"] {
        assert!(help.contains(term), "missing {term:?} in {help}");
    }
}

#[test]
fn tui_refuses_to_start_without_an_interactive_terminal() {
    let env = Env::new();
    write(&env.file("A"), "a");
    env.cmd(&["tui"]).assert()
        .code(1).stdout("").stderr("error: sarmu-notes tui needs an interactive terminal\n");
    assert_eq!(fs::read_to_string(env.file("A")).unwrap(), "a");
}

#[test]
fn help_lists_the_tui_command() {
    let env = Env::new();
    env.bare().arg("--help").assert().code(0)
        .stdout(predicate::str::contains("tui").and(predicate::str::contains("Browse, search and read notes")));
}

#[test]
fn help_names_the_sarmu_notes_command() {
    let env = Env::new();
    let output = env.bare().arg("--help").output().unwrap();
    assert_eq!(output.status.code(), Some(0));
    let help = String::from_utf8(output.stdout).unwrap();
    assert!(help.starts_with("Read and write the sarmu notes vault\n"), "{help}");
    assert!(help.contains("Usage: sarmu-notes "), "{help}");
}
