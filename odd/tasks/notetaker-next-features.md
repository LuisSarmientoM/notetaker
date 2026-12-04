# Notetaker next features

Templates + `notes daily`, tasks view, live preview, and a shortcuts help panel, on branch `feat/next-features` (based on `feat/improvements`).
Plan source: Engram observation #6738 (`notetaker/plan-next-features`). User decisions are in L2.

## Specs

- S1 (templates): `Plantillas/` folder; `Plantillas/Diario.md` is used by Cmd+D when it exists; template picker in the new-note form; CLI `notes create --template X`; variables `{{date}}` `{{time}}` `{{title}}` `{{yesterday}}` (link to the previous daily note); template frontmatter is not copied (the new note gets its own `source`/`created`).
- S2 (daily CLI): `notes daily` prints today's daily-note title; `notes daily append` appends stdin and creates the note from the template when missing.
- S3 (template exclusion): decision "Sí, excluirla (recomendado)" — notes in `Plantillas/` are excluded from search, tags and tasks.
- S4 (tasks view): panel aggregating `- [ ]`/`- [x]` outside code and frontmatter, grouped by note, filters `t:`/`f:`/`s:` plus "hechas", pending-only by default; toggling rewrites only that line after checking the line text is unchanged (else error "la nota cambió"); click opens the note at the line; SQLite `tasks` table filled by the existing parser. Shortcut decision: "Cmd+T".
- S5 (tasks CLI): `notes tasks "<query>"` prints `title\tline\t[ ]\ttext`; `notes done "<title>" <line>`.
- S6 (live preview): CodeMirror decorations on the visible range; hide markup (`**`, `#`, `[[`) except on the cursor line; heading sizes, clickable checkboxes (reuse tasks logic), images below their line, tables/code rendered when the cursor is outside, Cmd+click on `[[Note]]`; Cmd+E becomes a raw-source toggle. Decision: "Activada por defecto". Keep an option to fall back to the current editor.
- S7 (shortcuts help): "agrega un botón abajo a la izquierda y que se abra con cmd + ? para listar todos los shortcuts"

## Tasks

- [ ] T1 — S1, S2, S3 — inline — backend: template.rs (pure substitution), create from template (app + CLI `--template`), daily uses `Plantillas/Diario.md`, CLI `notes daily` / `daily append`, Plantillas excluded from search/tags
- [ ] T2 — S1 — inline — UI: template picker in new-note form
- [ ] T3 — S4, S5 — inline — backend: tasks table, query with filters, toggle with line check, CLI `tasks`/`done` (test-first; Risk item 1, independent verify)
- [ ] T4 — S4 — inline — UI: tasks panel (Cmd+T), toggle, open at line
- [ ] T5 — S6 — inline — UI: live preview decorations, Cmd+E raw toggle, fallback setting
- [ ] T6 — S7 — inline — UI: shortcuts help button + Cmd+?
- [ ] T7 — all — inline — skill/docs update, full checks, verification

## Log

- L1 (user, 2026-12-04): "Inmplementemos engram #6738"
- L2 (user decisions): Plantillas → "Sí, excluirla (recomendado)"; tasks shortcut → "Cmd+T"; live preview → "Activada por defecto"; scope → "Las 3 en orden y adicional agrega un botón abajo a la izquierda y que se abra con cmd + ? para listar todos los shortcuts"
