# Notetaker improvements

Seven improvements over the MVP (`odd/tasks/notetaker-mvp.md`), on branch `feat/improvements` (based on `feat/mvp`).
Design decisions confirmed by the user are in L2.

## Specs

- S1 (autocomplete): "Autocompletar al escribir [[ (sugiere títulos de notas) y # (sugiere etiquetas que ya usas)"
- S2 (paste images): "Pegar imágenes: se guardan en attachments/ y se inserta el enlace en la nota."
- S3 (daily notes): "Sistema de notas diarias con comando cmd + D con nombre día-més-año o organizadas en carpetas año/mes/dia". Decision: `Diario/2026/12/03-12-2026.md` (folders year/month, unique title day-month-year).
- S4 (search): "Filtros en la búsqueda, por ejemplo tag:proyecto palabra y que la búsqueda sea un popup con flechas para moverse entre los resultados y enter para abrir la nota"
- S5 (metadata): "Metadatos en la cabecera de cada nota (frontmatter, por ejemplo source: agent y created) para saber qué notas escribió un agente." Decision: "Todas, y no solo frontmatter" → all notes get frontmatter (app: `source: app`, CLI: `source: agent`) plus "Verlo en la UI", "Campo updated", "Registrar quién editó" (`updated_by`).
- S6 (folders): "Orden por carpetas, el root de las notas va a crecer muy fácil y rápido". Decision: "Nombre único en todo el vault" — `[[Título]]` resolves regardless of folder; titles are unique vault-wide.
- S7 (sidebar): "minimizar el sidebar"
- S8 (search, from L9): "Funciona pero necesito poner todo el nombre, por ejemplo Tag:pos debería encontrar el tag de postgres y ayudarme a completar, lo mismo para folders y source, además prefiro que sean cortos t/f/s/"
- S9 (metadata, from L9): "si bien me interesan, no quiero verlos siempre." Decision: "Botón \"detalles\" pero que sea solo un ícono".
- S10 (sidebar, from L9): "mover el botón de cerrar más arriba, puede ser al nivel del titulo". Decision: the « button.

## Tasks

- [x] T1 — S6 — inline — backend: recursive vault (folders, hidden dirs skipped), unique titles vault-wide, create in folder, move, index `path`/`folder`, recursive watcher, CLI `--folder` and `move` — commit ab623cd
- [x] T2 — S5 — inline — backend: frontmatter parse/merge; app create/save and CLI create/append write `source`, `created`, `updated`, `updated_by`; index `source`; read API returns body + meta — commit fe042c1
- [x] T3 — S4 — inline — backend: search filters `tag:`, `folder:`, `source:` (app and CLI) — commit 5901a0b
- [x] T4 — S2, S3 — inline — backend: daily note command, attachment save command, asset protocol scoped to the vault — commit 5ffb06e
- [x] T5 — S6, S7, S5 — inline — UI: folder tree, collapsible sidebar (Cmd+B), meta line and agent badge, create/move with `carpeta/Título` — commit d57fcd2 (GUI check pending)
- [x] T6 — S4 — inline — UI: Cmd+K search popup with arrows/Enter/Escape and filters — commit 4cffda9 (GUI check pending)
- [x] T7 — S1 — inline — UI: `[[` and `#` autocomplete (vitest for the pure trigger logic) — commit 37b242f (GUI check pending)
- [x] T8 — S2, S3 — inline — UI: paste images, preview resolves attachments, Cmd+D — commit 93854e9 (GUI check pending)
- [x] T9 — all — inline — skill/docs update, full checks, verification — commits f289ef7, 18a5e3b, 8f07e19
- [x] T10 — S8 — writer — search: `t:`/`f:`/`s:` aliases, prefix matching of filter values (backend + CLI), value completion in the Cmd+K popup — commit dde6675 (GUI check pending)
- [x] T11 — S9, S10 — writer — metadata line hidden behind an icon toggle (persisted); « on the sidebar title row — commit 1a579ce (GUI check pending)

## Log

- L1 (user, 2026-12-03): "Mejoras:\n1. Autocompletar al escribir [[ (sugiere títulos de notas) y # (sugiere etiquetas que ya usas)\n2. Pegar imágenes: se guardan en attachments/ y se inserta el enlace en la nota.\n3. Sistema de notas diarias con comando cmd + D con nombre día-més-año o organizadas en carpetas año/mes/dia\n4. Filtros en la búsqueda, por ejemplo tag:proyecto palabra y que la búsqueda sea un popup con flechas para moverse entre los resultados y enter para abrir la nota\n5.  Metadatos en la cabecera de cada nota (frontmatter, por ejemplo source: agent y created) para saber qué notas escribió un agente.\n6. Orden por carpetas, el root de las notas va a crecer muy fácil y rápido\n7. minimizar el sidebar"
- L2 (user decisions): links → "Nombre único en todo el vault (Recomendado)"; daily → "Diario/2026/12/03-12-2026.md (Recomendado)"; frontmatter → "Todas, y no solo frontmatter", then selected "Verlo en la UI, Campo updated, Registrar quién editó".
- L3: Preview table fix committed on feat/mvp as 52f0805 before branching.
- L4: T1 ab623cd (folders; 43 Rust tests green). T2 fe042c1 (frontmatter; app commands return body+meta, editor edits body only; CLI tests updated to the new contract: agent notes start with source/created/updated/updated_by frontmatter). T3 RED tests written (tests/search_filters.rs, cli search_accepts_filters); context backstop reached, so T3, T4 and T5 delegated to three workers with disjoint edit surfaces (index.rs | vault/commands/lib/daily/Cargo/tauri.conf | frontend).
- L5: T3/T4/T5 workers done. Full suite 63 Rust tests green, clippy clean, svelte-check clean. Known: asset scope is not revoked for a previous vault when switching vaults in one process (Tauri forbid is permanent; restart clears it).
- L6: T6 4cffda9, T7 37b242f (vitest added, 30 tests), T8 93854e9 (66 vitest tests), skill docs f289ef7. npm run build OK (bundle >500 kB warning), svelte-check 0/0, 63 Rust tests. Independent verification launched for Risk items 1, 2, 3.
- L7: Independent verify (Risk 1-3) FAIL: (a) create_in/move_to follow symlinked folders and write outside the vault; (b) frontmatter stamping rewrites mixed LF/CRLF unknown lines; (c) `notes append --folder` silently ignored when the note exists elsewhere; (d) static: rename_note renames before moving (partial on move failure). Also: asset scope not revoked on vault switch; preview keeps unresolved relative img src. S1-S4, S7 unverifiable without GUI. Fix worker launched for (a)-(d) + skill wording.
- L8: Verifier findings fixed in 18a5e3b (symlink folder refusal, byte-preserving frontmatter, append --folder mismatch error, relocate preflight). Native review lineage review-d4e201aa2760db0a (base 458a2d4, tier high, lenses risk+reliability) required a correction: R1-001/R1-002 intermediate old-name path in relocate; fixed in 8f07e19 (single rename to the final path, 34 diff lines of a 40-line plan); targeted validator approved; acknowledgement burned. Advisory R3-001 describes the pre-correction code and is covered by relocate_moves_straight_to_the_final_name. Final: 75 Rust tests, 66 vitest, clippy/svelte-check clean, build OK. Pending: human GUI checks for S1-S4, S7; reinstall of the `notes` CLI binary (installed copy predates these changes); asset scope not revoked on in-process vault switch.
- L9 (user, after GUI testing): "1. funciona\n2. No se si sea buena idea tener todos los attachments en el root, aunque no me incomoda\n3. Funciona\n4. Funciona pero necesito poner todo el nombre, por ejemplo Tag:pos debería encontrar el tag de postgres y ayudarme a completar, lo mismo para folders y source, además prefiro que sean cortos t/f/s/\n5. si bien me interesan, no quiero verlos siempre.\n6. está bien, me gustaría saber si hay un limite en la cantidad de notas que se listan a la vez\n7. mover el botón de cerrar más arriba, puede ser al nivel del titulo". Decisions: 7 → "«"; 5 → "Botón \"detalles\" pero que sea solo un ícono"; 2 → "Dejar attachments/ en la raíz". S1, S3, S4 (base), S6, S7 confirmed working by the user. Q6 answered: no list limit (tree renders all notes, collapsed folders render no children; search unbounded; empty popup shows 20 recent).
- L10: T10 dde6675, T11 1a579ce. 79 Rust + 79 vitest tests, clippy/svelte-check clean, build OK. Native assess: medium, reviewDue false (under budget). Pending: GUI check of Tab completion, Detalles icon, « row; `notes` CLI reinstall.
