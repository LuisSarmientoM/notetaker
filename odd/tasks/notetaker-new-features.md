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

- [ ] T1 — S7 — parent — Fold Markdown sections and nested lists (gutter + keyboard). Commit: —
- [ ] T2 — S8 — parent — Continue lists on Enter and indent/outdent list items with Tab/Shift+Tab. Commit: —
- [ ] T3 — S9 — parent — Highlight fenced code by language in the live editor, its rendered blocks and reading mode. Commit: —
- [ ] T4 — S3 — parent — Outline panel with the current note's headings; click jumps to the heading. Commit: —
- [ ] T5 — S6 — parent — Visual table editor for Markdown tables in live mode. Commit: —
- [ ] T6 — S4, S5 — parent — Tranche 2: section links and embeds (own branch).
- [ ] T7 — S1, S2 — parent — Tranche 3: pinned notes and split view (own branch).
- [ ] T8 — S10 — parent — Tranche 4: automatic backups (own branch).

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
