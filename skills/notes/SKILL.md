---
name: notes
description: Save and look up information in the user's local notes vault with the `sarmu-notes` CLI. the Trigger is when the user asks to save, record, note down or remember something in their notes, or asks what their notes say about a topic.
---

# Notes vault

The user's notes are Markdown files managed by the `sarmu-notes` CLI. Use only this CLI; never edit the vault files directly.

## Before writing

1. Run `sarmu-notes search "<topic>"` to find an existing note on the same topic. Narrow it with case-insensitive prefix filters: `t:proy` (also `tag:proy` or `#proy`), `f:Diario/20` (also `folder:`), or `s:ag` (also `source:`). For folder names with spaces, use double quotes inside the query, e.g. `sarmu-notes search 'f:"Diario personal"'`. Filters alone list matching notes.
2. Run `sarmu-notes tags` and reuse existing tags instead of inventing new ones.

## Writing

- Existing note on the topic → `sarmu-notes append "<title>"`.
- No existing note → `sarmu-notes create "<title>"`.
- Always pass the content through stdin with a quoted heredoc:

  ```bash
  sarmu-notes append "Title" <<'EOF'
  content
  EOF
  ```

- Titles cannot contain `/ \ : * ? " < > |` and are unique across the whole vault, whatever the folder.
- Put a new note in a folder with `--folder "Proyectos/Atlas"` (created if missing). If the note already exists, `append --folder` must match its current folder. `sarmu-notes move "<title>" "<folder>"` moves an existing note (`""` is the vault root); links keep working.
- New notes get `source: agent`, `created`, `updated`, and `updated_by: agent`. Appends update `updated` and `updated_by: agent` and never add a `source` to an existing note. Do not write those fields yourself.
- Start from a template with `sarmu-notes create "<title>" --template "<name>"`; templates are notes in `Plantillas/` (stdin is optional and is appended after the template). Templates are excluded from search, tags and tasks.
- Daily note: `sarmu-notes daily` prints today's title (`dd-mm-yyyy`, in `Diario/<year>/<month>/`) without creating it; `sarmu-notes daily append` appends stdin, creating the note from `Plantillas/Diario` when missing.
- Write tasks as `- [ ] text`. To date a task, end it with `@YYYY-MM-DD` (`- [ ] Llamar a Ana @2026-12-05`) or make it recurring with `@cada miércoles`, `@cada lunes y jueves` (commas also work), `@cada día`, or `@cada mes 15` (short months use the last day if needed). Completing a recurring occurrence in the calendar only marks that date in `.notetaker/recurrentes.md`; it does not edit the note. `sarmu-notes tasks "<query>"` lists pending tasks as `<title>\t<line>\t[ ]\t<text>` (add the word `hechas` to include done ones; same `t:`/`f:`/`s:` filters as search; other words filter the task text). `sarmu-notes done "<title>" <line>` checks the task on that file line (the line number printed by `tasks`, counted like `sarmu-notes read`).
- `sarmu-notes delete "<title>"` moves a note to the trash (`.papelera/<YYYY-MM>/<path>`); trashed notes leave search, tags, tasks and backlinks, and the trash is emptied of earlier months automatically. Only delete when the user asks.
- Link related notes with `[[Title]]` and add tags inline as `#tag`. Link to a heading with `[[Title#Heading]]` (or `[[#Heading]]` within the same note); embed a note or one of its sections read-only with `![[Title]]` or `![[Title#Heading]]`.
- Reminders with a time cannot be created from the CLI: they are added in the app's calendar. When asked for one, tell the user so, or offer a dated task (`- [ ] text @YYYY-MM-DD`) instead.
- Write concise Markdown: what happened, why it matters, and any command or path needed to reuse it.

## Reading

- `sarmu-notes read "<title>"` prints a note.
- `sarmu-notes backlinks "<title>"` lists notes that link to it.
- `sarmu-notes pins` lists pinned notes, the user's most important ones; `sarmu-notes pin "<title>"` / `sarmu-notes unpin "<title>"` change the list only when asked.

## Backups

When asked to back up the vault, run `sarmu-notes backup`. It creates a `tar.gz` outside the vault, keeps the seven newest backups for that vault, and prints the archive path. Report the path to the user.

## Errors

The CLI prints `error: ...` on stderr and exits 1. Report the error to the user; do not retry with a different title unless the error says the title is invalid.
