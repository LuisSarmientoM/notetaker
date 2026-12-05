# Notetaker note tabs
Objective: keep more than one note open in a single workspace. Branch: `feat/next-features`. Delivery: `ask-on-risk`; one focused work unit, about 300 authored lines. Runners: Vitest, Svelte check, browser on fixture data.

## Specs

- S1 — "tabs, poder abrir más de 1 nota a la vez, implementalo"
- S2 — "Por defecto siempre se abre en la misma pantalla"
- S3 — "si se le da a un + o shortcut se abre una nueva pestaña"
- S4 — "cmd +w debe cerrar la pestaña o el tab pero nunca la app, si no hay más nada que cerrar no se debe cerrar nada"
- S5 — "No puedo brit una nueva pestaña y [Image#1] el + sale demasiado separado"

## Tasks

- [x] T1 — S1 — parent — Trace the editor, note operations, and existing save lock. Evidence: `App.svelte` action and editor lifecycle inspected; no commit needed.
- [x] T2 — S1 — parent — Implement open, switch, and close for multiple note tabs, with tests and docs. Commit `38487fb`; frontend and Chromium checks pass.
- [ ] T3 — S1 — independent verifier — Check the shared save and note navigation behavior on `38487fb`. Blocked: scratch preparation rejected both attempts; needs a corrected environment and a fresh authorized verifier run.
- [ ] T4 — S1 — parent — Resolve native review for `38487fb`. Blocked: lineage `review-bc6acf469f05f876` returned terminal `native_stop_required` with no continuation; wait for authority resolution.
- [ ] T5 — S1 — parent — Resolve the original rename-collision finding on its stopped candidate. Pending T4; no replay or correction authority.
- [x] T6 — S1–S4 — parent — Make tabs explicit and ensure macOS tab shortcuts never invoke window close. Commit `e068d8c`, separate from the stopped candidate.
- [x] T7 — S1–S4 — parent and independent verifier — Verify and assess `e068d8c`. Functional and independent checks passed. Native review was declined for this candidate; no review approval or delivery.
- [x] T8 — S5 — parent — Reproduce and fix tab creation and the gap before `+`. Commit `76ba02a`.
- [x] T9 — S5 — parent — Check the reproduction and preserve save and existing tab interactions. Browser and suite pass. Native assessment for `e068d8c` → `76ba02a` was medium / `under_budget`; no review or independent verifier was due.

## Log

- L1: tabs, poder abrir más de 1 nota a la vez, implementalo
- L2: Existing action serialization can preserve the single active editor and save timer. Inactive tabs remember note identity, not a stale body. Preserve the unrelated existing modification at `skills/notes/SKILL.md`.
- L3: The tab tests first failed on the absent module. After implementing the model, all five passed. The full suite initially rejected the additive help group; its exact inventory now covers the new group without changing the previous ones. Type checks, 159 tests and the production build passed.
- L4: Initial independent setup executed zero tests because verification requires a candidate commit. Early source read identified that closing an inactive tab can invalidate an active watcher read and that a deleted neighboring tab can prevent activating a live one. Reopened T2 for both cases.
- L5: Both external-change cases reproduced in Chromium on the initial implementation and passed after the fix. Fixture-backed Chromium also passed tab deduplication, keyboard focus, closing, save ordering and failure recovery. Differential against `6ff102d`: sidebar, search, daily, task focus, rename and inactive delete had the same active note, alerts, text and IPC effects. `npm run check`, 159 Vitest tests, production build and whitespace check passed. Candidate `38487fb`, 253 authored changed lines.
- L6: Commit-pinned independent verifier found no source blocker but executed zero tests. Its scratch guard rejected both attempts with `scratch must be an empty real directory under system temp, outside source`. The verifier's setup limit is exhausted. Candidate diff check passed independently; this does not replace the verifier's missing functional proof.
- L7: Native review assessed high and stopped the lineage `review-bc6acf469f05f876` (`native_stop_required`, unknown causality `R3-001`), with no continuation offered. It independently corroborated `R4-rename-stale-tab-collision`. In a disposable snapshot of `38487fb`, focused Vitest reproduced it: `renameNoteTab(['Ideas', 'Diario'], 'Ideas', 'Diario')` produced `['Diario', 'Diario']` instead of `['Diario']`. The candidate was not edited after the stop. No push or PR.
- L8: Por defecto siempre se abre en la misma pantalla y si se le da a un + o shortcut se abre una nueva pestaña, cmd +w debe cerrar la pestaña o el tab pero nunca la app, si no hay más nada que cerrar no se debe cerrar nada
- L9: For this new work unit, `+` and `Cmd+T` explicitly create a blank tab. Opens navigate the selected tab; `Cmd+W` closes the selected tab, not the window. The original stopped lineage is untouched.
- L10: `Cmd+Shift+T` keeps the existing `Cmd+T` Tasks shortcut. Vitest first failed on unimplemented behavior, then all 163 tests passed. Svelte check, production build, 130 Rust tests, and scoped `rustfmt`/diff checks passed. Repository-wide `cargo fmt --check` also fails on the base; no newly affected formatting paths. Chromium fixture tests passed for reuse, explicit empty tabs, closing with no tabs, native event handling, save failure, and distinct IDs after a rename. Differential against `38487fb` preserved search, daily, Tasks, rename and delete. Physical macOS key delivery was not exercised by Chromium.
- L11: `e068d8c` is a separate risk-bearing work unit covering the new request. Review boundaries: `6ff102d` → `38487fb` (terminal native stop) and `38487fb` → `e068d8c`. The accumulated branch exceeds about 400 authored changed lines; defer delivery-shape selection until publishing is requested.
- L12: Independent commit-pinned verification passed S1–S4: 163 Vitest tests, `npm run check`, isolated browser probes and diff whitespace check. It verified that a rejected close/save leaves fixture bytes unchanged and an empty close makes no IPC calls. It did not send physical macOS keys. Native assessment was `high` / `high_risk`, and INSPECT identified `e068d8c` as a separate, unreviewed target. The original stopped lineage remains unchanged.
- L13: The host returned `consent-declined-this-candidate` for `e068d8c` (10 files, 441 authored changed lines). No lineage was created and no reviewer ran. Did not retry, disable review mode, or publish.
- L14: No puedo brit una nueva pestaña y [Image#1] el + sale demasiado separado
- L15: On a fixture for `e068d8c`, a long title pushed the `+` 371.40625 CSS px beyond the visible tab. An ordinary click opened a blank tab, but when saving failed, the same click left only one tab and retained the draft. Both assertions failed in the baseline browser probe.
- L16: On `76ba02a` the same browser probe measured 4 CSS px, confirmed that `+` now creates a blank tab even when saving fails, and that the active draft is preserved. Retrying successfully switched to the blank tab, where search opened the note in place. At 390 CSS px and six tabs, the `+` stayed clickable. `npm run check`, all 163 Vitest tests, production build and the existing browser shortcut/save differential passed. No push or PR.
