---
name: notes
description: Save and look up information in the user's local notes vault with the `notes` CLI. Trigger: the user asks to save, record, note down or remember something in their notes, or asks what their notes say about a topic.
---

# Notes vault

The user's notes are Markdown files managed by the `notes` CLI. Use only this CLI; never edit the vault files directly.

## Before writing

1. Run `notes search "<topic>"` to find an existing note on the same topic. Narrow it with filters: `tag:proyecto`, `folder:Diario`, `source:agent` (filters alone list matching notes).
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
- Put a new note in a folder with `--folder "Proyectos/Atlas"` (created if missing). `notes move "<title>" "<folder>"` moves an existing note (`""` is the vault root); links keep working.
- The CLI adds frontmatter on its own (`source: agent`, `created`, `updated`, `updated_by: agent`). Do not write those fields yourself.
- Link related notes with `[[Title]]` and add tags inline as `#tag`.
- Write concise Markdown: what happened, why it matters, and any command or path needed to reuse it.

## Reading

- `notes read "<title>"` prints a note.
- `notes backlinks "<title>"` lists notes that link to it.

## Errors

The CLI prints `error: ...` on stderr and exits 1. Report the error to the user; do not retry with a different title unless the error says the title is invalid.
