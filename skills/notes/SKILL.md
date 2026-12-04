---
name: notes
description: Save and look up information in the user's local notes vault with the `notes` CLI. Trigger: the user asks to save, record, note down or remember something in their notes, or asks what their notes say about a topic.
---

# Notes vault

The user's notes are Markdown files managed by the `notes` CLI. Use only this CLI; never edit the vault files directly.

## Before writing

1. Run `notes search "<topic>"` to find an existing note on the same topic. Narrow it with case-insensitive prefix filters: `t:proy` (also `tag:proy` or `#proy`), `f:Diario/20` (also `folder:`), or `s:ag` (also `source:`). For folder names with spaces, use double quotes inside the query, e.g. `notes search 'f:"Diario personal"'`. Filters alone list matching notes.
2. Run `notes tags` and reuse existing tags instead of inventing new ones.

## Writing

- Existing note on the topic → `notes append "<title>"`.
- No existing note → `notes create "<title>"`.
- Always pass the content through stdin with a quoted heredoc:

  ```bash
  notes append "Title" <<'EOF'
  content
  EOF
  ```

- Titles cannot contain `/ \ : * ? " < > |` and are unique across the whole vault, whatever the folder.
- Put a new note in a folder with `--folder "Proyectos/Atlas"` (created if missing). If the note already exists, `append --folder` must match its current folder. `notes move "<title>" "<folder>"` moves an existing note (`""` is the vault root); links keep working.
- New notes get `source: agent`, `created`, `updated`, and `updated_by: agent`. Appends update `updated` and `updated_by: agent` and never add a `source` to an existing note. Do not write those fields yourself.
- Link related notes with `[[Title]]` and add tags inline as `#tag`.
- Write concise Markdown: what happened, why it matters, and any command or path needed to reuse it.

## Reading

- `notes read "<title>"` prints a note.
- `notes backlinks "<title>"` lists notes that link to it.

## Errors

The CLI prints `error: ...` on stderr and exits 1. Report the error to the user; do not retry with a different title unless the error says the title is invalid.
