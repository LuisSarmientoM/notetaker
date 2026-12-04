# Notetaker MVP

Implements `PLAN.md` (Tauri 2 + Svelte 5 notes app with a Markdown vault, SQLite FTS index, and a `notes` CLI for agents).
`PLAN.md` is the full specification; the specs below quote its acceptance criteria verbatim and point to the sections that define them.

## Specs

- S1 (F0, PLAN §1, §3): "`npm run tauri dev` opens an empty window and `cargo test` passes."
- S2 (F1, PLAN §2, §5, §9 config): "The folder can be chosen and the choice persists across restarts." / "Create, read, save and delete work; saving is atomic." / "An invalid or duplicate title returns a clear error."
- S3 (F2, PLAN §2): "Unit tests cover: tags at start of line and after whitespace; no tags inside fenced code or inline code; headings are not tags; several `[[links]]` on one line; duplicate links counted once."
- S4 (F3, PLAN §4): "Tests on a `tempdir` verify: index then search; search ignores accents and case; input containing `\"`, `*`, `(` and `-` produces no error; backlinks and tag counts are correct."
- S5 (F4, PLAN §6): "An edit made outside the app shows up in it in under 1 s." / "Deleting the index file and restarting rebuilds it in full." / "Saving from the app does not trigger a reload loop."
- S6 (F5, PLAN §7): "Sidebar, editor with autosave, sanitized preview and shortcuts all work." / "Colors come only from the palette variables in section 7; `grep -rE '#[0-9a-fA-F]{6}' src/components` finds nothing."
- S7 (F6, PLAN §2, §7): "`[[ ]]` navigation works; a broken link creates the note." / "The backlinks panel and tag filter work." / "Renaming updates references across the vault, covered by a Rust test."
- S8 (F7, PLAN §9): "Integration tests (`assert_cmd` + `tempfile`, always with `--vault <tempdir>`) cover every command, its exit code and its stdout/stderr, as listed in section 9." / "A rejected `create` leaves the existing file byte-identical." / "A note created with the CLI while the app is open appears in the app in under 1 s." / "`cargo install --path src-tauri --bin notes` puts `notes` on the `PATH`, and `npm run tauri dev` still launches the app."
- S9 (PLAN §9 Skill): `skills/notes/SKILL.md` with exactly the content in PLAN §9 "Skill", plus symlinks into `~/.claude/skills/notes` and `~/.agents/skills/notes`.

## Tasks

- [x] T1 — S1 — inline — scaffold Vite + Svelte 5 + Tauri 2, deps, two bins — commit: scaffold
- [ ] T2 — S2, S3, S4, S7 (rename test) — writer (backend) — `config.rs`, `vault.rs`, `parser.rs`, `index.rs` with tests
- [ ] T3 — S5, S2 (commands) — writer (backend, same worker as T2) — `watcher.rs`, startup scan, `commands.rs`, `lib.rs` wiring and §5 commands
- [x] T4 — S6, S7 (UI) — writer (frontend) — Svelte UI per PLAN §7 (done; build+check green; runtime pending T6)
- [ ] T5 — S8, S9 — inline/writer after T2 — `bin/notes.rs`, integration tests, skill, install
- [ ] T6 — S1, S5, S8 — inline — end-to-end checks (`tauri dev` launch, CLI-to-app sync)

## Log

- L1 (user, 2026-12-03): "implementa esto" (referring to `PLAN.md`).
- L2: Toolchain: Rust 1.100.1 via Homebrew rustup (`/opt/homebrew/opt/rustup/bin` must be on PATH), Node 26, npm 11. Frontend is plain Vite + Svelte 5 (not SvelteKit) to match PLAN §3.
- L3: T4 committed as 8881926 (frontend + skill, ~890 lines, one behavior unit). Slice boundary: e392605 (scaffold) | 8881926 (UI). Backend T2/T3 will be its own slice. `npm run build` passes with a >500 kB chunk warning (acceptable for a local desktop bundle). UI runtime behavior is unverified until T6.
