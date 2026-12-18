# Implementation Plan — Minimal Notes App

## 1. Fixed decisions

| Area | Decision |
|---|---|
| App name / identifier | `sarmu notes` / `dev.luis.notetaker` (`productName` and `identifier` in `tauri.conf.json`; config and index live under `~/Library/Application Support/dev.luis.notetaker/` on macOS) |
| App shell | Tauri 2 (Rust backend + web frontend) |
| Frontend | Svelte 5 + TypeScript + Vite |
| Editor | CodeMirror 6 (markdown mode) |
| Preview | `markdown-it` + `DOMPurify` |
| Storage | `.md` files in a folder (the vault) — **source of truth** |
| Index | SQLite + FTS5 (`rusqlite` with feature `bundled`), derived and rebuildable |
| External changes | `notify` crate (debounced) |
| Folder picker | `tauri-plugin-dialog` |
| Agent access | `sarmu-notes` CLI (`clap` derive), second binary in `src-tauri`, reusing the same modules |
| Agent instructions | A skill file (`skills/notes/SKILL.md`) that tells local agents how to use the CLI |

## 2. Domain rules

- **Note** = file `<title>.md` at the vault root. The title is the filename without extension.
- **Titles are unique, case-insensitive**. Forbidden characters: `/ \ : * ? " < > |`.
- **Reference** = `[[Title]]`, resolved by title, case-insensitive. If the target does not exist, the link renders as broken; clicking it creates that note.
- **Tag** = inline `#tag`, characters `[\p{L}\p{N}_/-]+`, preceded by start of line or whitespace. Ignored inside fenced code blocks and inline code. Headings (`# Title`) are not tags.
- **Save** = autosave with 500 ms debounce, atomic write (write temp file in the same folder + rename over the original).
- **Renaming a note** rewrites every `[[Old title]]` in the vault to `[[New title]]`.

## 3. Project structure

```
notetaker/
├── src-tauri/
│   ├── Cargo.toml
│   ├── tauri.conf.json
│   └── src/
│       ├── main.rs
│       ├── lib.rs          # command registration, shared state
│       ├── config.rs       # vault path, persisted in app_config_dir/config.json
│       ├── vault.rs        # read / atomic write / create / rename / delete
│       ├── parser.rs       # extract tags and [[links]]
│       ├── index.rs        # SQLite schema, indexing, queries, FTS
│       ├── watcher.rs      # notify → reindex → emit "vault-changed"
│       ├── commands.rs     # #[tauri::command] functions
│       └── bin/
│           └── notes.rs    # agent CLI
├── skills/
│   └── notes/
│       └── SKILL.md        # agent instructions for the CLI
└── src/
    ├── main.ts
    ├── App.svelte
    ├── lib/
    │   ├── api.ts          # typed invoke() wrappers
    │   ├── markdown.ts     # markdown-it + wikilink/tag plugins + DOMPurify
    │   └── stores.ts       # active note, note list, tags
    └── components/
        ├── Sidebar.svelte  # search, note list, tag list
        ├── Editor.svelte   # CodeMirror
        ├── Preview.svelte
        └── Backlinks.svelte
```

## 4. SQLite schema

Location: `app_data_dir/index-<hash of vault path>.sqlite`.

```sql
CREATE TABLE notes (
  id     INTEGER PRIMARY KEY,
  title  TEXT NOT NULL UNIQUE COLLATE NOCASE,
  mtime  INTEGER NOT NULL,
  size   INTEGER NOT NULL
);
CREATE TABLE tags (
  note_id INTEGER NOT NULL REFERENCES notes(id) ON DELETE CASCADE,
  tag     TEXT NOT NULL COLLATE NOCASE,
  PRIMARY KEY (note_id, tag)
);
CREATE TABLE links (
  source_id    INTEGER NOT NULL REFERENCES notes(id) ON DELETE CASCADE,
  target_title TEXT NOT NULL COLLATE NOCASE,
  PRIMARY KEY (source_id, target_title)
);
CREATE INDEX links_target ON links(target_title);
CREATE VIRTUAL TABLE notes_fts USING fts5(title, body, tokenize = 'unicode61 remove_diacritics 2');
-- notes_fts.rowid = notes.id
```

- Run `PRAGMA foreign_keys = ON`, `PRAGMA journal_mode = WAL` and `PRAGMA busy_timeout = 5000` (the app and the CLI may open the index at the same time).
- Indexing a note = delete and reinsert its rows in `tags`, `links` and `notes_fts`, inside a single transaction.
- Sanitize search input before it reaches FTS5: wrap each word in double quotes (escape inner quotes by doubling them) and append `*` for prefix matching. No user input may produce an FTS5 syntax error.
- Order results by `bm25(notes_fts)`; build the context snippet with `snippet()`.

## 5. Tauri commands

| Command | Input | Output |
|---|---|---|
| `get_vault` | — | `Option<String>` |
| `set_vault` | `path` | `()` (rebuilds the index) |
| `list_notes` | — | `[{title, mtime}]` ordered by `mtime` desc |
| `read_note` | `title` | `String` |
| `save_note` | `title, content` | `()` atomic write + reindex of that note |
| `create_note` | `title` | `()` error if the title exists or is invalid |
| `rename_note` | `old, new` | `()` renames the file + rewrites references |
| `delete_note` | `title` | `()` |
| `search` | `query` | `[{title, snippet}]` |
| `list_tags` | — | `[{tag, count}]` |
| `notes_by_tag` | `tag` | `[title]` |
| `backlinks` | `title` | `[title]` |

Backend → frontend event: `vault-changed` with payload `{changed: [title], removed: [title]}`.

## 6. File ↔ index synchronization

1. **Startup:** scan the vault and compare `mtime` and `size` against `notes`. Reindex new or modified notes; remove deleted ones from the index.
2. **Watcher:** `notify` with a 300 ms debounce on `*.md` files at the vault root; reindex whatever changed. Ignore events caused by the app itself: after `save_note`, record the written `mtime` and `size`, and discard an event that matches them.
3. If the index file is missing or corrupt, delete it and rebuild it in full.

## 7. UI

- **First launch:** if no vault is configured, show a screen with a "Choose folder" button.
- **Layout:** sidebar (actions menu, recent notes, folder tree, tags) + main panel (live-preview editor or read-only reading view). Backlinks below the main panel.
- **Visual references** (guidance, not a spec): `docs/ui-references/idea-1.png`, `docs/ui-references/idea-2.png`. Elements taken from them:
  - Sidebar, top to bottom: app name with a kebab (⋮ "Acciones") menu on the right holding Buscar, Tareas, Nueva nota, Nota de hoy, the templates in `Plantillas/` (click edits one) and "Nueva plantilla"; "Recientes" with the five latest edited notes; "Carpetas" with the folder tree (folders collapsed by default, with icons and recursive counts; `Plantillas/` hidden); "Etiquetas" with the tag list. The collapse toggle (« / ») sits at the top-left of the main panel; a `?` button at the bottom-left opens the shortcuts help. Section headings use `--text-muted`.
  - Right-click replaces the webview menu (text fields keep the native one): in the editor, cut/copy/paste and formatting toggles (bold, italic, strikethrough, code, H1-H3, list, task, `[[link]]`); on a note, open, rename, move, new note here and delete; on a folder, new note here. Delete asks for confirmation and moves the note to `.papelera/<YYYY-MM>/`, which is emptied of earlier months when the app or CLI starts.
  - The sidebar background (`--bg-sidebar`) is slightly lighter than the main panel (`--bg`), separated by a 1 px `--border` line.
  - Main panel has no toolbar: in the top-right corner, only icons: the save status (check = "Guardado", dot = "Sin guardar", arrows = "Guardando…"; the text shows on hover), a details icon whose tooltip (hover or focus) shows the folder and created/edited dates, and one mode icon showing the mode it switches to: a sheet while in live preview (default), a pencil while in the read-only reading view.
  - The note title is a large sans-serif heading at the top of a centered content column (max width ~720 px); it is the editable title used for rename.
  - The editor body uses a monospace font. CodeMirror decorates `[[links]]` with `--link` (and `--link-broken` when the target does not exist) and `#tags` with `--text-muted`, so the raw Markdown already reads like the preview.
  - Backlinks sit right under the note content as a collapsible line, "▸ N referencias a esta nota" (singular for 1), collapsed by default; expanding it lists the linking notes.
- **Shortcuts:**

  | Shortcut | Action |
  |---|---|
  | `Cmd/Ctrl+N` | New note |
  | `Cmd/Ctrl+K` | Focus search |
  | `Cmd/Ctrl+E` | Toggle live preview / reading view |
  | `Cmd/Ctrl+B` | Show / hide sidebar |
  | `Cmd/Ctrl+D` | Daily note (from `Plantillas/Diario` when present) |
  | `Cmd/Ctrl+T` | Tasks panel |
  | `Cmd/Ctrl+?` | Keyboard shortcuts help (also the bottom-left `?` button) |

- **Preview:**
  - `[[Title]]` navigates to that note.
  - `#tag` filters the note list by that tag.
  - External links open in the system browser.
- **Rename:** edit the title in the note header and confirm with Enter.
- On `vault-changed`, reload the list and the active note, unless the active note has unsaved changes.

### Palette

Define these as CSS custom properties on `:root` in `src/app.css`; components use only the variables, never raw hex values.

| Token | Value | Use |
|---|---|---|
| `--bg` | `#08161c` | Main panel background (editor, preview). Provisional, to be adjusted. |
| `--bg-sidebar` | `#0e1f26` | Sidebar background. Provisional, to be adjusted. |
| `--bg-input` | `#12262e` | Search field |
| `--border` | `#1c3640` | Separators |
| `--text` | `#e8f1f2` | Main text |
| `--text-muted` | `#8fa5aa` | Tags, counts and save status |
| `--bg-active` | `#163a31` | Active note background |
| `--accent` | `#35c98b` | `>` indicator and "New note" button |
| `--link` | `#4b9cf5` | Links and focus ring |
| `--link-broken` | `#e6ae55` | `[[references]]` without a target in the preview |
| `--error` | `#f0706a` | Error messages (invalid or duplicate title, save failure) |
| `--note-text` | `#d3e0e2` | Note body text (live editor and reading view) |
| `--note-h1` | `#35c98b` | H1 in notes |
| `--note-h2` | `#5fd4a3` | H2 in notes |
| `--note-h3` | `#8fdcbc` | H3–H6 in notes |
| `--note-strong` | `#ffffff` | Bold |
| `--note-em` | `#a9c1c6` | Italic |
| `--note-code` | `#e6ae55` | Inline and block code |
| `--note-quote` | `#8fa5aa` | Quotes |

Contrast rules (WCAG AA, 4.5:1 for text):

- Text on the "New note" button (`--accent` background) uses `--bg-input` (7.4:1). `--text` on `--accent` is only 1.85:1 and is not allowed.
- `--link` and `--error` must not be drawn on `--bg-active` or `--border` (4.4:1 and 4.3:1, below AA). On `--bg`, `--bg-sidebar` and `--bg-input` they pass (≥ 5.4:1).
- Every other text token passes AA on `--bg`, `--bg-sidebar`, `--bg-input`, `--bg-active` and `--border`.

## 8. Phases and acceptance criteria

**F0 — Scaffold**
- `npm create tauri-app` (Svelte + TS); add the dependencies.
- ✅ `npm run tauri dev` opens an empty window and `cargo test` passes.

**F1 — Vault and files** (`config.rs`, `vault.rs`)
- ✅ The folder can be chosen and the choice persists across restarts.
- ✅ Create, read, save and delete work; saving is atomic.
- ✅ An invalid or duplicate title returns a clear error.

**F2 — Parser** (`parser.rs`)
- ✅ Unit tests cover: tags at start of line and after whitespace; no tags inside fenced code or inline code; headings are not tags; several `[[links]]` on one line; duplicate links counted once.

**F3 — Index and search** (`index.rs`)
- ✅ Tests on a `tempdir` verify: index then search; search ignores accents and case; input containing `"`, `*`, `(` and `-` produces no error; backlinks and tag counts are correct.

**F4 — Synchronization** (`watcher.rs` + startup scan)
- ✅ An edit made outside the app shows up in it in under 1 s.
- ✅ Deleting the index file and restarting rebuilds it in full.
- ✅ Saving from the app does not trigger a reload loop.

**F5 — Base UI**
- ✅ Sidebar, editor with autosave, sanitized preview and shortcuts all work.
- ✅ Colors come only from the palette variables in section 7; `grep -rE '#[0-9a-fA-F]{6}' src/components` finds nothing.

**F6 — References and tags in the UI**
- ✅ `[[ ]]` navigation works; a broken link creates the note.
- ✅ The backlinks panel and tag filter work.
- ✅ Renaming updates references across the vault, covered by a Rust test.

**F7 — Agent CLI and skill** (`bin/notes.rs`, `skills/notes/SKILL.md`)
- ✅ Integration tests (`assert_cmd` + `tempfile`, always with `--vault <tempdir>`) cover every command, its exit code and its stdout/stderr, as listed in section 9.
- ✅ A rejected `create` leaves the existing file byte-identical.
- ✅ A note created with the CLI while the app is open appears in the app in under 1 s.
- ✅ `cargo install --path src-tauri --bin sarmu-notes` puts `sarmu-notes` on the `PATH`, and `npm run tauri dev` still launches the app.

## 9. Agent CLI (`sarmu-notes`)

### Build

- Binary target `src-tauri/src/bin/notes.rs`. It imports the library crate (`config`, `vault`, `parser`, `index` must be `pub mod` in `lib.rs`) and never starts Tauri.
- In `src-tauri/Cargo.toml`, set `default-run` to the app binary name so `tauri dev` keeps working with two binaries.
- `config.rs` resolves the config file as `dirs::config_dir()/dev.luis.notetaker/config.json` (define the identifier once as a `pub const` in `config.rs`), the same path Tauri's `app_config_dir` uses, so the CLI and the app read the same vault setting. The index location uses `dirs::data_dir()/dev.luis.notetaker` the same way. A test asserts the const equals `identifier` in `tauri.conf.json`.

### Vault resolution (first match wins)

1. `--vault <path>` global flag.
2. `NOTES_VAULT` environment variable.
3. The vault saved by the app in `config.json`.
4. None → stderr `error: no vault configured (use --vault, NOTES_VAULT or choose a folder in the app)`, exit 1.

### Commands

Note content is always read from **stdin** (UTF-8), never from arguments, so agents avoid shell quoting problems. Every write uses `vault.rs` (title validation + atomic write) and then reindexes that note.

| Command | Behavior | stdout |
|---|---|---|
| `sarmu-notes create <title>` | Creates the note with stdin as content. Error if the title exists or is invalid. | `created: <title>` |
| `sarmu-notes append <title>` | Appends stdin to the note, separated by one blank line (`\n\n`) from the existing content (trailing newlines of the existing content are trimmed first). Creates the note if it does not exist. | `appended: <title>` or `created: <title>` |
| `sarmu-notes read <title>` | Prints the note content exactly. Error if it does not exist. | the content |
| `sarmu-notes search <query>` | Runs the startup scan (section 6, step 1) first so the index is current even if the app is closed, then searches. | one line per result: `<title>\t<snippet>` |
| `sarmu-notes backlinks <title>` | Notes that reference `[[title]]`. | one title per line |
| `sarmu-notes tags` | All tags with their count, ordered by count desc. | one line per tag: `<tag>\t<count>` |

- Empty stdin for `create` or `append` → stderr `error: empty content`, exit 1, nothing written.
- Title errors reuse the messages from `vault.rs` (F1), printed as `error: <message>` on stderr, exit 1.
- Snippets have newlines and tabs replaced by spaces.
- Usage errors are handled by `clap` (exit 2).

### Skill (`skills/notes/SKILL.md`)

Create the file with exactly this content:

````markdown
---
name: notes
description: Save and look up information in the user's local notes vault with the `sarmu-notes` CLI. Trigger: the user asks to save, record, note down or remember something in their notes, or asks what their notes say about a topic.
---

# Notes vault

The user's notes are Markdown files managed by the `sarmu-notes` CLI. Use only this CLI; never edit the vault files directly.

## Before writing

1. Run `sarmu-notes search "<topic>"` to find an existing note on the same topic.
2. Run `sarmu-notes tags` and reuse existing tags instead of inventing new ones.

## Writing

- Existing note on the topic → `sarmu-notes append "<title>"`.
- No existing note → `sarmu-notes create "<title>"`.
- Always pass the content through stdin with a quoted heredoc:

  ```bash
  sarmu-notes append "Title" <<'EOF'
  content
  EOF
  ```

- Titles cannot contain `/ \ : * ? " < > |`.
- Link related notes with `[[Title]]` and add tags inline as `#tag`.
- Write concise Markdown: what happened, why it matters, and any command or path needed to reuse it.

## Reading

- `sarmu-notes read "<title>"` prints a note.
- `sarmu-notes backlinks "<title>"` lists notes that link to it.

## Errors

The CLI prints `error: ...` on stderr and exits 1. Report the error to the user; do not retry with a different title unless the error says the title is invalid.
````

### Installing the skill

Symlink the folder into each agent's skills directory:

```bash
ln -s "$PWD/skills/notes" ~/.claude/skills/notes
ln -s "$PWD/skills/notes" ~/.agents/skills/notes
```
