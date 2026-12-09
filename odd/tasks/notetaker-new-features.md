# Notetaker new features
Objective: ten new features, delivered in four tranches, each on its own branch/PR. Tranche 1 (editor tools) on `feat/editor-tools` from `main` 1b79eec.
Runners: Vitest, `npm run check`, production build, Rust tests (`cargo test` in `src-tauri`), browser on fixture data.

## Specs

- S1 — "Notas fijadas,	Mantener notas importantes accesibles." Placement: "footer" (user's answer; storage still to confirm in tranche 3).
- S2 — "Vista dividida,	Editar o consultar dos notas simultáneamente." Opening: "Cmd/Ctrl+\ divide; Cmd+clic en enlace abre a la derecha".
- S3 — "Outline,	Navegación por los encabezados del documento actual."
- S4 — "Embebidos	Incluir el contenido de otra nota mediante ![[Nota]]."
- S5 — "Enlaces a secciones	Referenciar encabezados mediante [[Nota#Sección]]."
- S6 — "Editor visual de tablas Markdown"
- S7 — "Plegado de secciones y listas"
- S8 — "Listas anidadas con indentación inteligente"
- S9 — "Resaltado de sintaxis en bloques de código"
- S10 — "Backups automáticos (un gzip puede bastar)". Chosen: "tar.gz diario del vault, conservar 7" — on app open if the last backup is older than 24 h, stored outside the vault (app data), plus a "Backup ahora" action.

Delivery: "Por tandas, una rama/PR cada una". Tranche 1 editor (S3, S6–S9), tranche 2 links (S4, S5), tranche 3 UI (S1, S2), tranche 4 backups (S10).

## Tasks

- [x] T1 — S7 — parent — Fold Markdown sections and nested lists (gutter + keyboard). Commit: `8f78839`.
- [x] T2 — S8 — parent — Continue lists on Enter and indent/outdent list items with Tab/Shift+Tab. Commit: `069cb80`.
- [x] T3 — S9 — parent — Highlight fenced code by language in the live editor, its rendered blocks and reading mode. Commit: `0e67dfc`. Risk: item 5 (new dependency `@codemirror/language-data`).
- [x] T4 — S3 — worker — Outline panel with the current note's headings; click jumps to the heading. Commit: `219bc6d`.
- [x] T5 — S6 — worker — Visual table editor for Markdown tables in live mode. Commit: `14473a2`.
- [x] T6 — S4, S5 — worker — Tranche 2: section links and embeds on `feat/links`. Commit: `653368b`.
- [x] T7 — S1, S2 — worker — Tranche 3 on `feat/pinned-split`: pinned notes `1489aa1`, split view `71e82e0`.
- [x] T8 — S10 — worker + parent — Tranche 4 on `feat/backups` (from `main`). Commit: `572ffc3`.
- [x] T9 — S7 — parent — Fold sections and nested lists in reading mode (L10). Commit: see L11.
- [x] T10 — S2, S3 — parent — Reduce the note toolbar: move outline and split view into the note's actions menu (L10). Commit: see L11.
- [x] T11 — S3, S5 — parent — Outline and section links keep the current mode and center the heading (L12). Commit: see L13.

## Log

- L1: Nuevas features:
- Notas fijadas,	Mantener notas importantes accesibles.
- Vista dividida,	Editar o consultar dos notas simultáneamente.	
- Outline,	Navegación por los encabezados del documento actual.
- Embebidos	Incluir el contenido de otra nota mediante ![[Nota]].
- Enlaces a secciones	Referenciar encabezados mediante [[Nota#Sección]].
- Editor visual de tablas Markdown
- Plegado de secciones y listas
- Listas anidadas con indentación inteligente
- Resaltado de sintaxis en bloques de código
- Backups automáticos (un gzip puede bastar)
- L2: Answers: delivery "Por tandas, una rama/PR cada una (Recomendado)"; pinned "footer"; backups "tar.gz diario del vault, conservar 7 (Recomendado)"; split "Cmd/Ctrl+\ divide; Cmd+clic en enlace abre a la derecha".
- L3: No preguntes nada, termina todo lo que puedas
- L4: Decisions taken without asking (per L3): tranches are stacked branches (each from the previous) because they share Editor.svelte, shortcuts and README; pinned notes go in a "Fijadas" section at the bottom (footer) of the sidebar, stored in `.notetaker/fijadas.md` like reminders, so the files stay untouched and the list travels with the vault.
- L5: T1–T3 evidence: Vitest RED (missing modules) then GREEN; 238 tests, `npm run check`, build pass. Browser harness (`.scratch/`, untracked) on the user's running Vite at :1420: fold marker folds `- dos` with its sublist; Tab/Shift+Tab nest and unnest with children; Enter continues `2. y` with `3. `; `ts` block highlighted in reading view, rendered block and raw editor lines (`tok-keyword`, `tok-typeName`…). Lock files: both `package-lock.json` and `pnpm-lock.yaml` are maintained. Slice boundary: 511 authored lines after T3 — publish tranche 1 as two review slices (T1–T2, T3–T5) if needed.
- L6: T4–T8 evidence. Outline: 249 Vitest, check. Tables: 250 Vitest, browser grid edit/add/remove/align/locked. Links+embeds: 262 Vitest, 172 Rust, five mocked-Chrome scenarios; index schema 9 rebuilds the cache once. Backups: parent fixed same-folder-name vaults sharing retention (prefix now `<name>-<8hex path hash>-`, pinned by a test); 149 Rust tests, 217 Vitest. Pinned: 244 Vitest + Rust pins suite; rebased onto `feat/links` resolving README/App import conflicts; Rust green after rebase. Split view: 272 Vitest (3 consecutive runs), check, production build; same note in both panes → right pane mirrors read-only.
- L7: Disk filled (ENOSPC) during parallel Rust builds; removed session-created duplicate `target/` dirs and built all worktrees with `CARGO_TARGET_DIR` = main worktree target.
- L8: Not verified: physical keys in the desktop app, Backup ahora UI, split view at narrow widths and end-to-end save/watcher in Tauri, pinned refresh after hand edits in a running app. Branch stack: feat/editor-tools → feat/links → feat/pinned-split; feat/backups from main. No push or PR.
- L9: Native review of the backups commit (lineage `review-565d32c31276e797`, base `a8847e9`, escalated item 5): five blocking findings, corrected in `b99f723` (160 diff lines). Targeted validator accepted R1-001, R1-003, R3-001 and R3-002 and rejected R1-002 (the metadata manifest cannot detect a same-size edit whose mtime is restored); lineage ended in terminal `native_stop_required` with no continuation — no approval. README wording softened in `0f502d2`. Independent verifier (Risk: item 5): no blocker; S9 and S10 functional checks passed, desktop UI not exercised. Merged into local `main` as `34fde2a`.
- L10: todo funciona excepto el plegado de secciones y lista en modo lector. [Image #1] Ahora hay demasiadas opciones acá (note toolbar: save state ✓, info, reading/live toggle, actions …, outline, split).
- L11: T9: reading view wraps top-level sections and list items with nested items in `<details open>` (markdown-it core rule, reading view only, not embeds); jumping to a heading unfolds its ancestors. RED 3 failing tests → GREEN; browser harness folded `uno` and `Código`, markers visible. T10: outline and split toggles moved to the note `…` menu with their shortcuts; toolbar keeps save state, info, mode and `…`. 275 Vitest, check, build pass.
- L12: navegar desde el schema siempre cambia a moto interactivo y no me deja el contenido clicleado en el centro
- L13: Outline and `[[Nota#Sección]]` jumps no longer switch reading → live (tasks still do, their line may not be a heading). Editor centers the line (`EditorView.scrollIntoView(..., { y: 'center' })`); reading view marks every host heading with `data-note-heading=<line>` so it jumps without re-rendering (folds and focus survive) and centers it. RED 4 → GREEN; 275 Vitest, check; browser: heading centered (167/167 px), focused, same DOM node, fold kept, focus request cleared.
