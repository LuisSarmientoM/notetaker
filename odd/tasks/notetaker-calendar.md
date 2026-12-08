# Notetaker calendar

Objective: a month calendar to open any day's daily note and see tasks dated that day. Branch: `feat/calendar` (from main 703c733).
Own Svelte component (not Cally) so it can grow; the user plans more additions later.

## Specs

- S1 — Calendar panel opened with ⌘⇧C (Ctrl+Shift+C elsewhere) and from a button at the bottom of the sidebar, at the level of the "?" help button. Listed in the shortcuts help. ⌘C (copy) stays untouched.
- S2 — Month grid in the style of Cally ("https://wicky.nillia.ms/cally/"): previous/next month, today highlighted, keyboard navigation between days.
- S3 — Picking a day: "Abrir o crear la nota diaria de ese día" — opens Diario/YYYY/MM/DD-MM-YYYY, creating it from the Diario template when missing (same as ⌘D does for today).
- S4 — "Mostrar tareas con fecha de ese día": a task is dated by "@2026-12-05 al final" of its text (`- [ ] Llamar a Ana @2026-12-05`). Tasks without an explicit date do not count, even inside a daily note ("No, solo con fecha explícita"). The selected day lists its dated tasks and they can be checked/unchecked.
- S5 — Days that have dated tasks are marked in the grid.
- S6 — "festivos colombia": Colombian public holidays are marked in the grid and named for the selected day. Computed locally (Easter-based dates and Ley Emiliani moves to Monday), no network.
- S7 — "recordatorios sin nota": reminders that are not notes, stored in "un archivo pero que no esté visible en la app, pero que si pueda acceder a ella" — a file inside a hidden vault folder (dot-folder, like `.papelera`), readable and editable outside the app. A reminder has a date and time and fires a "Notificación del sistema" at that time (only while the app is running). Reminders show on their day in the calendar.
- S8 — "tareas recurrentes (tipo hacear la casa todos los miercoles)": written as "@cada miércoles" at the end of a task (`- [ ] Hacer aseo @cada miércoles`; also `@cada día`, `@cada mes 15`, `@cada lunes y jueves`). They appear on every matching day of the calendar.
- S9 — Completing a recurring task: "Solo se marca esa fecha" — the task line does not change; the completed dates are stored outside the note (hidden vault folder, as S7) and only that occurrence shows as done.
- S10 — "No tengo una manera de ver los recordatorios (solo me interezan los futuros o sin terminar)": reminders can be marked done "Igual que tareas"; a reminders list reachable "desde kebab menu" shows reminders that are in the future or not done.
- S11 — "implementar la UI [Image #1]": calendar restyled after the mockup (one column; month name bold + year muted; weekday initials L M X J V S D; weekends muted, holidays red; selected day filled accent circle; dots for days with items; "Pendientes · N" list with round checkboxes and `Carpeta › Nota` under each item; note-open icon; bottom bar with time chip and "Nuevo recordatorio ↵").
- S12 — "el punto arriba a la derecha lleva a el día de hoy".
- S13 — "la lista de pendientes tiene siempre el mismo alto haya o no pendientes".
- S14 — "Si no hay pendientes mostrar un hint".
- S15 — "tareas completadas se tachan y llevan al final de la lista".

## Tasks

- T1 — S3, S4 backend: `open_daily` for an arbitrary date, `@date` parsing in task index, query of dated tasks by month. Route: inline. Commit: d078251 (done; 6 new Rust tests, full suite green).
- T2 — S1, S2, S4, S5 frontend: Calendar component, shortcut, bottom-bar button next to "?", help entry. Route: inline. Commit: a5f09b8 (done). Slice 1 = d078251..a5f09b8 (~630 lines).
- T3 — S6 Colombian holidays (pure function + tests, shown in grid). Route: gentle-ai-worker (context backstop). Commit: 1d36613 (done). Slice 2 starts here.
- T4 — S8, S9 recurring tasks: `@cada …` parsing, occurrence expansion per month, per-date completion store. Route: gentle-ai-worker (context backstop). Commit: e5b6ce7 (done).
- T5 — S7 reminders: hidden file format, CRUD from calendar, system notifications (new Tauri notification plugin — Risk item 5). Route: inline. Commit: see git log (feat(calendar): add reminders). Done.
- T6 — S10 backend + panel: reminder done state in the hidden ledger (`- [x] fecha hora texto`; legacy `- fecha hora texto` stays pending), set_reminder_done, open-reminders query, done reminders never notify; RemindersPanel from the kebab menu. Route: inline. Risk item 1 (ledger format). Commit: b48002d (backend) + dc82eb7 (panel). Done.
- T7 — S11-S15 calendar UI after the mockup; the day's reminders share the Pendientes list. Route: inline. Commit: dc82eb7. Done. Slice 3 = 434dd12..dc82eb7 (~745 lines).

## Log

- L1 — User (2026-12-05): "ahora quiero un calendario, hace un tiempo usé https://wicky.nillia.ms/cally/ y me gustó"
- L2 — Placement: "atajo de teclado, acceso abajo al nivel de ?". Behavior: "Abrir o crear la nota diaria de ese día", "Mostrar tareas con fecha de ese día".
- L3 — Implementation: "si lo hacemos con svelte será tan optimizado como cally? tengo otras cosas que quiero agregarle" → own Svelte component (reuses the Svelte runtime already shipped; easier to extend).
- L4 — Task date: "@2026-12-05 al final"; daily-note tasks: "No, solo con fecha explícita".
- L5 — Shortcut: user asked "cmd + c"; it collides with copy, so the user chose ⌘⇧C.
- L6 — User: "festivos colombia, recordatorios sin nota, tareas recurrentes (tipo hacear la casa todos los miercoles)".
- L8 — T1/T2 evidence: Rust suite green (6 new calendar tests), 184 Vitest, svelte-check clean. Chromium probe with mocked IPC (fixed clock 2026-12-05): ⌘⇧C opens with today focused, dots on 5 and 20, arrows/PageDown move, checkbox calls set_task, ⌘C does nothing, double-click and Enter call open_daily with the ISO date, ⌘D still sends date null. livePreview.test.ts failed intermittently once under load (different test each run), passed 4/4 on branch and base — pre-existing flake.
- L9 — T3 evidence: RED holidays.test.ts (module missing) → GREEN 6/6 (2026 full list, 2025 double Monday 06-30, Easter 2024-2027); parent rerun: 190 Vitest, svelte-check clean, diff --check clean.
- L10 — T4 evidence: worker RED (Rust 101 / Vitest missing module) → GREEN; parent rerun: 140 Rust, 210 Vitest, svelte-check clean. Chromium probe: `@cada miércoles` dots on every Wednesday, checking 2026-12-09 sends set_recurring_done for that date only, 16 stays pending, clicking the label opens the note. Parent fixed selected-day hover losing the accent (from T2). Assess 1d36613..e5b6ce7: medium, under_budget, no review due.
- L7 — Reminder storage: "un archivo pero que no esté visible en la app, pero que si pueda acceder a ella"; on time: "Notificación del sistema". Recurrence: "@cada miércoles"; completing: "Solo se marca esa fecha".
- L11 — User: "Tengo el error cuando lanzo pnpm tauri dev, error[E0432]: unresolved import `crate::hidden`" → `mod hidden;` was missing in lib.rs; also fixed E0502 in reminders::remove. Then "Si falta algo, puedes continuar": added list/add/remove_reminder commands, notification plugin init, 15 s reminder loop (fires only reminders due after app start), calendar UI (bell marker, list, add form, remove). Evidence: 145 Rust (5 reminders), 212 Vitest, svelte-check clean. Native notification not yet observed manually.
- L12 — User (2026-12-07): "Mejroas para la app: - No tengo una manera de ver los recordatiorios (solo me interezan los futuros o sin terminar) - implementar la UI [Image #1] - el punto arriba a la derecha lleva a el día de hoy - la lista de pendientes tiene siempre el mismo alto haya o no pendientes - Si no hay pendientes mostrar un hint - tareas completadas se tachan y llevan al final de la lista". Answers: reminders "Igual que tareas, poder acceder a la lista desde kebab menu"; Pendientes = "Las tareas del día seleccionado".
- L13 — T6/T7 evidence: RED reminders tests (set_done/open missing) → GREEN; 148 Rust, 217 Vitest, svelte-check clean. gentle-ai-verify stalled (timed out, not relaunched). Parent Vite probe with mocked IPC: Pendientes list 15rem with items and on an empty day (hint shown), today dot returns Enero 2027 → Diciembre 2026 sel 7, checking a task moves it struck to the end, Enter in "Nuevo recordatorio" calls add_reminder(2026-12-07, 20:00), wikilink rendered as link; ⋮ → Recordatorios groups Vencido/Hoy/Mañana and toggling calls set_reminder_done(done: true). Assess 434dd12..dc82eb7 with escalate item 1: high, review due.
- L14 — Native review review-bf27f421e5680545 (434dd12..299658b, high): R1-001/R3-001 identical duplicate reminders resolved by date/time/text only. Correction 299658b (state-preferred matching, remove_in_state) rejected by targeted validator: the selected occurrence is still not identified, and REG-001 a repeated completion can now complete another identical copy. Review stopped (native_stop_required, escalated). Non-blocking R1-002: partial reminder load failure hidden when the day has tasks. Pending: user decision on occurrence-indexed fix.
- L15 — User chose "Corregirlo bien e iniciar una revisión nueva". Reminders now carry `copy` (index among identical date/time/text lines in file order); set_done/remove_copy address that exact line, repeating is a no-op, a missing copy is NotFound (set_done) or no change (remove); identical copies notify once. RED (missing copy field/remove_copy) → GREEN; 150 Rust, 217 Vitest, svelte-check clean.
- L16 — Native review review-21a712252c784a6b (db2d1fe..c64c78d, high) stopped (escalated, unknown_causality on R3-001). Refuter corroborated R1-001/R1-002: copy numbers are positional, so if recordatorios.md is edited outside the app between listing and clicking, delete can hit a different identical line (e.g. the done copy instead of the pending one); remove ignores the listed done state. Open follow-ups: guard set_done/remove with the listed done state (fail with "recordatorio no encontrado" on mismatch); first review's non-blocking R1-002 (calendar hides a reminder load failure when the day has tasks).
