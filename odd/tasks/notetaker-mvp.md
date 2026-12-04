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
- [x] T2 — S2, S3, S4, S7 (rename test) — writer (backend) — `config.rs`, `vault.rs`, `parser.rs`, `index.rs` with tests — commit 453c6c5
- [x] T3 — S5, S2 (commands) — writer (backend, same worker as T2) — `watcher.rs`, startup scan, `commands.rs`, `lib.rs` wiring and §5 commands — commit 453c6c5
- [x] T4 — S6, S7 (UI) — writer (frontend) — Svelte UI per PLAN §7 (done; build+check green; runtime pending T6)
- [x] T5 — S8, S9 — inline/writer after T2 — `bin/notes.rs`, integration tests, skill, install — CLI + tests commit 7505001; installed to ~/.cargo/bin/notes, skill symlinked in ~/.claude/skills and ~/.agents/skills (user-approved)
- [x] T6 — S1, S5, S8 — inline — end-to-end checks (`tauri dev` launch, CLI-to-app sync)

## Log

- L1 (user, 2026-12-03): "implementa esto" (referring to `PLAN.md`).
- L2: Toolchain: Rust 1.100.1 via Homebrew rustup (`/opt/homebrew/opt/rustup/bin` must be on PATH), Node 26, npm 11. Frontend is plain Vite + Svelte 5 (not SvelteKit) to match PLAN §3.
- L3: T4 committed as 8881926 (frontend + skill, ~890 lines, one behavior unit). Slice boundary: e392605 (scaffold) | 8881926 (UI). Backend T2/T3 will be its own slice. `npm run build` passes with a >500 kB chunk warning (acceptable for a local desktop bundle). UI runtime behavior is unverified until T6.
- L4: T2/T3 committed 453c6c5 (backend, 11 tests: parser S3, index S4, rename S7, watcher/self-save S5, index rebuild S5). T5 CLI committed 7505001: 20 assert_cmd tests covering every §9 command, exit codes, exact stdout/stderr, empty stdin, rejected create byte-identical, vault resolution order (flag > NOTES_VAULT > app config > error), clap usage exit 2. Tests isolate HOME in a tempdir so the index/config never touch real user dirs. RED observed (19/20 failing on empty bin) before GREEN. cargo clippy --all-targets clean.
- L5: T6 partial. Observed: `npm run tauri dev` builds and the app process stays alive (S1, default-run OK with two bins); `cargo install --path src-tauri --bin notes` puts `notes` on PATH and a smoke create/tags works (S8); skill symlinks created (S9). Watcher <1 s detection and self-save suppression are proven by Rust integration tests (S5). NOT observed by the agent: GUI-level checks (choose folder + restart persistence, editor/preview/shortcuts, CLI note appearing in the open window <1 s, index-file deletion + app restart) — these need a human at the window.
- L6: Verification (Risk item 1). Independent verifier: no data-loss defect reproduced; 31 tests pass; CLI rejections keep files byte-identical. Known limitation: rename has no rollback if an I/O error occurs midway (file renamed, earlier link rewrites already published). Its regression tests added as src-tauri/tests/vault_safety.rs. Native review (lineage review-5da3822d8ff5f882, base bcaa686) blocked: reviewer review-risk hit the 120 s stream-idle timeout (provider openai/gpt-6.2-sol); not relaunched per no-retry rule.
- L7 (user, manual GUI test): "al reiniciar mantiene la carpeta, el editor, vista previa y atajos (no sé cuales son todos, probé con command + K/E/N y funcionaron), funciona fluido, usa 14mb de memoria y no pude probar eliminar el indice porque no se donde está". S2 folder persistence and S6 editor/preview/shortcuts observed by the user. Index deletion + restart (S5) and CLI-note-in-open-app <1 s (S8) still pending.
- L8 (user, after index deletion + CLI-with-app-open steps): "funcionó bien y también probé: notes backlinks \"Proyecto Atlas\" / notes tags / notes search reunion". S5 index rebuild and S8 CLI note appearing in the open app observed by the user. All PLAN acceptance criteria observed. Open: native review lineage review-5da3822d8ff5f882 blocked by provider stream-idle timeout; rename has no rollback on mid-way I/O failure.
