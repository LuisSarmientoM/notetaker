<p align="center"><img src="design/logo/icon.svg" width="128" alt="sarmu notes icon"></p>

# sarmu notes

A minimal desktop app for Markdown notes, plus a `sarmu-notes` CLI so local AI agents can read and write the same notes.

Notes are plain `.md` files in a folder you choose (the vault). The files are the source of truth; a SQLite index is only a cache and is rebuilt when needed. The interface is in Spanish.

Built with Tauri 2 (Rust), Svelte 5, TypeScript, CodeMirror 6 and SQLite FTS5.

## Features

- **Live preview editor**: Markdown markup is hidden except on the line you are editing. Headings, checkboxes, images, tables, code blocks and horizontal rules render inline. `Cmd/Ctrl+E` (or the icon in the top-right corner: a sheet while editing, a pencil while reading) toggles between live editing and a read-only reading view.
- **Outline** (`Cmd/Ctrl+Shift+O`, or **Mostrar esquema** in the note's `…` menu): keep the current note's headings visible beside the editor. Click a heading or press Enter on it to jump there, centered, in the current mode (live or reading).
- **Folding**: hover the left margin and click `▾` next to a heading to fold its section (up to the next heading of the same or higher level), or next to a list item to fold its nested items. Click `▸` or the `…` placeholder to unfold. Keyboard: `Cmd+Alt+[` / `Cmd+Alt+]` on macOS, `Ctrl+Shift+[` / `Ctrl+Shift+]` elsewhere; `Ctrl+Alt+[` / `Ctrl+Alt+]` fold or unfold everything. In the reading view, click a heading or a list item with nested items to fold or unfold it.
- **Table editor**: in live mode, Markdown tables are editable grids. Edit a cell and press Enter (next row), Tab/Shift+Tab (next/previous cell) or Escape (cancel); add or remove rows and columns, cycle a column's alignment, or use "Markdown" to edit the source. Columns are re-aligned on save.
- **Code highlighting**: fenced code blocks with a language (```` ```ts ````, `python`, `rust`, `sql`, `json`, `bash`…; names, aliases and file extensions work) are syntax-highlighted while editing, in rendered blocks and in the reading view. Grammars load on first use; blocks without a known language stay plain.
- **Nested lists**: Enter continues the current list, task or numbering (Enter on an empty item ends it). In a list, `Tab` nests the item, with its children, under the previous item and aligns it to that item's text; `Shift+Tab` moves it back up one level. Numbered items are renumbered at their new level. Outside lists, Tab keeps its usual behavior.
- **Note tabs**: opening a note reuses the active tab. To keep it open, first use `+` or `Cmd/Ctrl+Shift+T` to open an empty tab. If saving the current note fails, the new tab stays open in the bar and the draft stays in the active tab. Use `×` or `Cmd/Ctrl+W` to close a tab without deleting the note or closing the app. With no tabs open, the close shortcut does nothing. From the tab bar, use the arrow keys to move focus, Enter to switch, or Delete to close.
- **Split view** (`Cmd/Ctrl+\`, or **Dividir la vista** in the note's `…` menu): edit or read two notes independently. The right pane starts in reading mode with the current note (or reopens the last right-hand note); if both panes show the same note, the right one is a read-only mirror. `Cmd/Ctrl`+click a wiki link, embed header, or backlink to open it on the right, including its target section. Each pane scrolls independently; they stack below 900 px. Click or focus a pane to make `Cmd/Ctrl+E` toggle its mode. Search, daily notes, and the sidebar still open on the left; the outline and `Cmd/Ctrl+W` still follow the main tab. Close the right pane with its `×`; the app remembers whether the split was open and which note was on the right.
- **Links and tags**: `[[Note title]]` links (click in reading mode to open in the main pane; `Cmd/Ctrl`+click also works in the live editor and opens on the right; broken links create the note) and inline `#tags`, both autocompleted while typing. Use `[[Note title#Heading]]` or `[[#Heading]]` to jump to a heading; type `#` inside the link for heading suggestions. Use `![[Note title]]` or `![[Note title#Heading]]` to embed a read-only note or section. Backlinks are listed under each note.
- **Pinned notes**: right-click a note (in the sidebar or the note's ⋮ menu) and choose **Fijar** to keep it in the **Fijadas** section at the bottom of the sidebar; **Desfijar** removes it. Pins are stored in `.notetaker/fijadas.md` as `- [[Title]]` lines, so they travel with the vault and can be edited by hand; renamed notes stay pinned and deleted ones are dropped.
- **Folders**: notes can live in nested folders. Titles are unique across the vault, so links keep working when a note moves.
- **Search** (`Cmd/Ctrl+K`): full-text search with `t:` (tag), `f:` (folder) and `s:` (source) prefix filters and keyboard completion.
- **Daily notes** (`Cmd/Ctrl+D`): `Diario/<year>/<month>/<dd-mm-yyyy>.md`.
- **Templates**: notes in `Plantillas/` with `{{date}}`, `{{time}}`, `{{title}}` and `{{yesterday}}` variables. `Plantillas/Diario` is used for daily notes.
- **Tasks** (`Cmd/Ctrl+T`): every `- [ ]` across the vault, grouped by note, with filters. Checking a task in this panel edits its note line. End a task with `@YYYY-MM-DD` to give it a due date, or add a recurring rule: `@cada miércoles`, `@cada lunes y jueves` (commas also work), `@cada día`, or `@cada mes 15` (short months use the last day if needed).
- **Calendar** (`Cmd/Ctrl+Shift+C`, or the calendar button next to `?`): a month view that marks days with dated tasks and recurring occurrences. Completing a recurring occurrence marks only that date in `.notetaker/recurrentes.md` and leaves the note unchanged. Click a day to see its tasks; double-click it, press Enter, or use "Abrir nota del día" to open or create that day's daily note. Arrows move by day/week, Home/End to the week edges, PageUp/PageDown by month. Colombian public holidays are marked and computed locally, including Ley Emiliani. The selected day's tasks and reminders share a fixed-height "Pendientes" list: completed items are struck through and moved to the end, and an empty day shows a hint. The dot between the month arrows jumps to today; the document icon opens the day's note.
- **Reminders**: add one from the calendar's bottom bar (time + text, Enter). They are stored in `.notetaker/recordatorios.md` as `- YYYY-MM-DD HH:MM text` (`- [x] …` once done) and show a system notification at their time while the app runs; done reminders never notify. "Recordatorios" in the ⋮ menu lists upcoming reminders plus earlier ones not done yet, where you can mark them done or delete them.
- **Pasted images** are saved to `attachments/`.
- **Metadata**: each note records `source` (`app` or `agent`), `created`, `updated` and `updated_by` in its frontmatter, so you can tell what an agent wrote.
- **Trash**: deleted notes move to `.papelera/<YYYY-MM>/`. Months before the current one are emptied automatically.
- **Backups**: on startup, the app creates a `tar.gz` if there is no backup or the newest is at least 24 hours old. The ⋮ menu’s **Backup ahora** action creates one immediately. Archives include notes, attachments, and `.notetaker/`, but exclude `.papelera/` (the SQLite index lives outside the vault). Symbolic links are stored as links. If a file is added, moved, resized or touched while the archive is written, it is rebuilt (up to three tries); for a fully consistent copy, back up while nothing else is editing the vault. The newest seven archives per vault are kept in the app data directory, outside the vault.
- **Right-click menus** for formatting text and for note actions (open, rename, move, delete). `Cmd/Ctrl+?` lists every shortcut.

## Requirements

- Node.js 20.19+ or 22.12+
- Rust (stable) and the [Tauri 2 prerequisites](https://tauri.app/start/prerequisites/) for your platform

## Run the app

```bash
npm install
npm run tauri dev
```

On first launch, choose the folder to use as your vault.

To build an installable app:

```bash
npm run tauri build
```

## The `sarmu-notes` CLI

The CLI picks the vault from `--vault <path>`, then the `NOTES_VAULT` environment variable, then the folder you chose in the app. Install it with:

```bash
cargo install --path src-tauri --bin sarmu-notes
```

| Command | What it does |
|---|---|
| `sarmu-notes create "<title>" [--folder F] [--template T]` | Create a note with stdin as content |
| `sarmu-notes append "<title>" [--folder F]` | Append stdin to a note, creating it if missing |
| `sarmu-notes read "<title>"` | Print a note |
| `sarmu-notes search "<query>"` | Search; prints `<title>\t<snippet>` per result |
| `sarmu-notes backlinks "<title>"` | Notes that link to it |
| `sarmu-notes tags` | Tags with their counts |
| `sarmu-notes move "<title>" "<folder>"` | Move a note (`""` is the vault root) |
| `sarmu-notes delete "<title>"` | Move a note to the trash |
| `sarmu-notes backup` | Create a compressed vault backup immediately and print its absolute path |
| `sarmu-notes daily` / `sarmu-notes daily append` | Print today's daily-note title / append stdin to it |
| `sarmu-notes tasks "<query>"` / `sarmu-notes done "<title>" <line>` | List tasks / check one |
| `sarmu-notes pin "<title>"` / `sarmu-notes unpin "<title>"` / `sarmu-notes pins` | Pin or unpin a note in the app sidebar / list pinned notes |
| `sarmu-notes tui` | Browse, search and read notes in the terminal (read-only) |

Content is always read from stdin:

```bash
sarmu-notes append "Ideas" <<'EOF'
- Try the new search filters #notetaker
EOF
```

`sarmu-notes backup` uses the same app data `backups/` directory and retention as the desktop app. The filename is `<vault-name>-<path-hash>-<YYYY-MM-DD_HHMMSS.mmm>.tar.gz` (UTC); an existing archive is never overwritten; the 8-digit hash of the vault's full path keeps vaults with the same folder name apart.

Errors are printed as `error: ...` on stderr with exit code 1. Notes written by the CLI are marked `source: agent`.

### Terminal UI

`sarmu-notes tui` opens a read-only browser: the note list on the left and the selected note on the right, with Markdown styled (headings, lists, tasks, quotes, code, links, `[[wikilinks]]` and `#tags`) and frontmatter hidden. It needs an interactive terminal.

| Key | Action |
|---|---|
| `j` / `k`, arrows | Move in the list, or scroll the note |
| `g` / `G` | First / last note, or top / bottom of the note |
| `Enter`, `l` | Focus the note to scroll it; `Esc` or `h` goes back |
| `Space` / `b` | Page down / up in the note |
| `/` | Search with the same filters as `sarmu-notes search`; `Enter` applies, `Esc` cancels |
| `Esc` | Clear the search and list every note again |
| `d` | Jump to today's daily note |
| `q`, `Ctrl+C` | Quit |

`skills/notes/SKILL.md` is a ready-made skill that teaches a local agent to use the CLI.

## Development

```bash
npm run check                    # svelte-check + TypeScript
npm test                         # Vitest
cd src-tauri && cargo test       # Rust unit, integration and CLI tests
cd src-tauri && cargo clippy --all-targets
```

`PLAN.md` describes the design. `odd/tasks/` holds the specs and work logs for each feature.

## License

[MIT](LICENSE)
