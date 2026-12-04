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
- S8 (CLI sync): "Al mover una nota con el CLI no se actualiza la app"
- S9 (search keyboard): "Moverme entre recomendaciones no funciona, pus t:  y me salen los tags pero no me deja moverme con el teclado, solo se mueve entre los resultados de notas"
- S10 (modes): "Deja la vista en vivo por defecto y quita la vista lectura" (supersedes the "Lectura" fallback of S6; "Fuente" via Cmd+E stays).
- S11 (actions menu): "deja todas las acciones en un kebab menu, búscar/tareas/nueva/hoy en la posición de « y « dejalo fuera del sidebar"
- S12 (horizontal rule): "\"En vivo\" no renderiza \"---\" como salto de linea"
- S13 (delete): "No hay opción para eliminar notas". Decision: "Peperela recuperable y confirmar antes de borrar, la papelera se debe borrar el primero de cada mes automáticamente".
- S14 (context menu): "clic derecho muestra \"reload\" y \"inspect element\" usemos clic derecho para personalizar texto y para acciones en las notas"
- S15 (note list): "La ui de lista de notas no me gusta, no se entiende". Decision: "Carpetas + recientes" (Recientes section with the last 5, then folders collapsed by default with icons and counts).
- S16 (templates menu): "\"plantillas\" sacalo de la lista, pueden estar en el nuevo menú de acciones con la lista de plantillas creadas y la opción de crear una nueva". Decision: clicking a template "Editar la plantilla".

## Tasks

- [x] T1 — S1, S2, S3 — inline — backend: template.rs (pure substitution), create from template (app + CLI `--template`), daily uses `Plantillas/Diario.md`, CLI `notes daily` / `daily append`, Plantillas excluded from search/tags — commit 9934ce4
- [x] T2 — S1 — inline — UI: template picker in new-note form — commit 5d0d4c7 (GUI check pending)
- [x] T3 — S4, S5 — inline — backend: tasks table, query with filters, toggle with line check, CLI `tasks`/`done` (test-first; Risk item 1, independent verify) — commits 4c44db8, 3198da8
- [x] T4 — S4 — writer — UI: tasks panel (Cmd+T), toggle, open at line — commit 289aef7 (GUI check pending)
- [x] T5 — S6 — writer — UI: live preview decorations, Cmd+E raw toggle, fallback setting — commit 75e9c46 (GUI check pending)
- [x] T6 — S7 — writer — UI: shortcuts help button + Cmd+? — commit 289aef7 (GUI check pending)
- [ ] T8 — S8 — inline — reproduce and fix CLI move not reflected in the app
- [ ] T9 — S9 — inline — search palette: arrows/Enter move through filter suggestions while they are shown
- [ ] T10 — S12 — inline — live preview renders `---` as a horizontal rule
- [ ] T11 — S13 — writer — backend: trash `.papelera/` (move on delete, keep original path), monthly purge on app/CLI start, delete command (test-first; Risk item 1, independent verify)
- [ ] T12 — S10, S11, S15, S16 — writer — UI: remove Lectura; kebab actions menu at the « position (Buscar, Tareas, Nueva, Hoy, Plantillas list + Nueva plantilla); « outside the sidebar; Recientes + folder tree with icons/counts, Plantillas hidden from the tree
- [ ] T13 — S13, S14 — writer — UI: custom right-click menus (editor formatting; note actions incl. delete with confirmation)
- [ ] T14 — all — inline — docs, checks, verification
- [x] T7 — all — inline — skill/docs update, full checks, verification — commits e92f96c and this docs commit

## Log

- L1 (user, 2026-12-04): "Inmplementemos engram #6738"
- L2 (user decisions): Plantillas → "Sí, excluirla (recomendado)"; tasks shortcut → "Cmd+T"; live preview → "Activada por defecto"; scope → "Las 3 en orden y adicional agrega un botón abajo a la izquierda y que se abra con cmd + ? para listar todos los shortcuts"
- L3: Design choices (agent-owned): `{{date}}` renders `dd-mm-yyyy` like daily titles, `{{time}}` `HH:MM`, `{{yesterday}}` links the latest daily note before today; `notes daily` prints the title without creating the note; `create --template` makes stdin optional. Task `line` is the file line (as `notes read` prints); the app also gets `body_line`. Query word `hechas` includes completed tasks. Toggling stamps `updated`/`updated_by` like any edit. Index schema 5→6; found and fixed a pre-existing bug where SCHEMA hard-coded `user_version = 4`, so a version bump would rebuild the index on every open (pinned by tests/tasks.rs reopening test).
- L4: T1 9934ce4, T2 5d0d4c7, T3 4c44db8. Rust suite green (new: templates 7, cli_templates 8, tasks 10, cli_tasks 4), clippy clean, svelte-check 0/0.
- L5: Independent verify of T3: S3 met, S5 met, S4 unmet — a task line whose trailing whitespace changed after indexing was still toggled instead of failing with "la nota cambió" (text was trimmed). Fixed in 3198da8: task text is now the exact rest of the line after one separator; regression test added. Not verified: migration from a real pre-existing schema-4/5 index (only synthetic version bumps were probed).
- L6: Context backstop reached; T4+T6 delegated to one worker (disjoint from src-tauri). Worker used `npm test -- --no-cache` and a temp `--outDir` build to keep outputs out of the tree. svelte-check 0/0, vitest 100 passed (parent re-ran). Commit 289aef7. Slice note: branch is past the ~400-line review slice; T1-T4/T6 are separate commits (9934ce4, 5d0d4c7, 4c44db8, 3198da8, 289aef7) so they can be reviewed or split into chained PRs when publishing.
- L7: T5 by worker: modes En vivo (default) / Fuente / Lectura persisted in localStorage; Cmd+E toggles source ↔ last non-source mode. Parent re-ran final checks: svelte-check 0/0, vitest 117 passed, vite build OK, cargo test 114 passed 0 failed, clippy 0 warnings. PLAN.md shortcuts/controls updated. Pending: manual GUI check of T2, T4, T5, T6; migration from a real pre-existing schema-4/5 index unverified.
- L8 (user, 2026-12-04, GUI feedback): "- Al mover una nota con el CLI no se actualiza la app\n- Moverme entre recomendaciones no funciona, pus t:  y me salen los tags pero no me deja moverme con el teclado, solo se mueve entre los resultados de notas\n- Deja la vista en vivo por defecto y quita la vista lectura\n- deja todas las acciones en un kebab menu, búscar/tareas/nueva/hoy en la posición de « y « dejalo fuera del sidebar\n- \"En vivo\" no renderiza \"---\" como salto de linea\n- No hay opción para eliminar notas\n- clic derecho muestra \"reload\" y \"inspect element\" usemos clic derecho para personalizar texto y para acciones en las notas\n- La ui de lista de notas no me gusta, no se entiende [screenshot of the sidebar tree]\n- \"plantillas\" sacalo de la lista, pueden estar en el nuevo menú de acciones con la lista de plantillas creadas y la opción de crear una nueva"
- L9 (user decisions): note list → "Carpetas + recientes"; delete → "Peperela recuperable y confirmar antes de borrar, la papelera se debe borrar el primero de cada mes automáticamente"; template click → "Editar la plantilla".
- L10 (agent-owned design): trash purge runs at app/CLI start and permanently deletes entries trashed in an earlier calendar month (so the trash empties on the 1st even if the app was closed that day). Editor context menu: cut/copy/paste, bold, italic, strikethrough, inline code, H1-H3, list, task, [[link]]. Note context menu: open, rename, move, new note here, delete. The unrelated pending edit to skills/notes/SKILL.md description is not ours and stays untouched.
