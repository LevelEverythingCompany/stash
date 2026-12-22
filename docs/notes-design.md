# Markdown Notes, Projects & Library Index Design (Round 5)

## 1. Guiding Principle: One App, Two Depths

Stash serves two kinds of people in one calm desktop app:
1. **First-time AI users (default view):** See today's simple, jargon-free app (`Today`, `Notebook`, `Bring your memories`, `Crew`, `Connect`, `Settings`, `Help`). Short facts (**memories**) continue to live in SQLite exactly as they do today.
2. **People growing a full personal library ("More" switched on in Settings):** Unlock a **More** section in the sidebar (`Notes`, `Projects`, and `Bring a notes folder`) backed by real, portable `.md` files on disk that open cleanly in Notepad, Obsidian, or any text editor — while **Pip** searches both short memories and long sectioned notes together in one small, honest answer.

---

## 2. File Layout on Disk

Inside the active notebook folder (`<notebook_data_dir>`):

```text
<notebook_data_dir>/
├── stash-notebook.db               # Short memories + rebuildable SQLite index for Notes
├── backups/                        # 14-day rolling SQLite snapshots
└── Notes/                          # Plain UTF-8 Markdown (.md) files
    ├── Home Boiler Manual.md       # Top-level note
    ├── Recipes/                    # Plain folder of notes
    │   └── Sourdough Country Loaf.md
    ├── Projects/                   # Each project is a folder + Project.md overview
    │   └── Kitchen Remodel/
    │       ├── Project.md          # Project page (goal, status, next step)
    │       ├── Cabinet Quotes.md
    │       └── Tile Samples.md
    └── .forgotten/                 # 30-day Undo bin for forgotten notes (never outside Notes/)
        ├── <trash-id>.md
        └── <trash-id>.json
```

### Filesystem Safety Rules
- **Strict containment:** Every relative note path is validated against parent traversal (`..`), drive prefixes, leading slashes, null bytes, Windows reserved device names (`CON`, `PRN`, `AUX`, `NUL`, `COM1`–`COM9`, `LPT1`–`LPT9`), and hidden dot-segments.
- **Zero symlink or shortcut traversal:** The scanner checks `fs::symlink_metadata` (and Windows `FILE_ATTRIBUTE_REPARSE_POINT` / `.lnk` extensions) on every folder and file, skipping symlinks, NTFS junctions, and shortcuts so nothing can ever read, write, or delete outside `Notes/`.
- **Binary & size guards:** Only UTF-8 `.md` files up to **500,000 characters** (`MAX_NOTE_CHARS`) with zero `\0` bytes are indexed or written. Binary, hidden, and OS metadata files (`Thumbs.db`, `desktop.ini`, `.DS_Store`) are skipped.
- **Atomic writes:** Saving a note writes to a sibling `.tmp-<uuid>.md.part` file inside the target folder, calls `sync_all()` to flush bytes to disk, and atomically renames over the target `.md` file — never leaving a half-written note.
- **30-day Undo bin inside `Notes/`:** Forgetting a note moves its `.md` file into `Notes/.forgotten/<id>.md` alongside a tiny `<id>.json` metadata sidecar (`originalPath`, `title`, `deletedAt`). **Undo** moves it straight back (appending ` (restored)` only if a new note now occupies the old path). Automatic 30-day cleanup only ever removes expired files inside `Notes/.forgotten/` — **nothing is ever deleted outside `Notes/`**.

---

## 3. Frontmatter Format

Notes work both **with** and **without** YAML frontmatter. When frontmatter is present (or written by the app), it uses a flat, editor-friendly YAML block at the top of the `.md` file:

```yaml
---
title: Cabinet Quotes
project: Kitchen Remodel
tags: [kitchen, joinery, budget]
created: 2026-12-10T09:30:00Z
updated: 2026-12-16T14:05:00Z
source: you
trust: verified
verified_at: 2026-12-16
replaced_by: ""
---
```

| Field | Values | Meaning & Trust Behaviour |
| --- | --- | --- |
| `title` | Plain text | Defaults to first `# Heading` or filename stem if omitted. |
| `project` | Plain text (optional) | Links the note to a project (also inferred for notes under `Projects/<Name>/`). |
| `tags` | `[tag1, tag2]` | Searchable topic tags. |
| `created` | ISO-8601 timestamp | When the note was created (falls back to file creation/modification time). |
| `updated` | ISO-8601 timestamp | Last edit time; outside edits compare file `mtime` so newer external saves win. |
| `source` | `you` \| `your AI` \| `imported` | Shown in plain words (*Written by you*, *Written by your AI*, *Imported*). |
| `trust` | `verified` \| `unconfirmed` \| `draft` | `verified` (with `verified_at`) maps to Green (*"I know this"*) and ages to Yellow after `ageing_days` unless re-verified. `unconfirmed` and `draft` map to Yellow (*"I think this"* / *"I think this — draft"*). |
| `replaced_by` | Relative note path (optional) | Marks the note as set aside in favour of a newer note; hidden from default answers unless historical notes are requested. |

Project overview files (`Projects/<Name>/Project.md`) also allow optional `goal`, `status` (`active`, `paused`, `done`), and `next_step` frontmatter keys.

---

## 4. Rebuildable SQLite Index & Sectioning

SQLite (`stash-notebook.db`) remains the **index** for notes — never the sole copy of note text. Deleting all note index tables and running `rebuild_notes_index()` reconstructs the entire index from `Notes/*.md` and `Notes/.forgotten/*`:

1. **`notes_index`:** One row per `.md` file (`rel_path`, `folder`, `title`, `project`, `tags_json`, `source`, `trust`, `verified_at`, `created_at`, `updated_at`, `replaced_by`, `word_count`, `char_count`, `file_len`, `file_mtime_ms`, `open_tasks_json`, `ai_pending_proposal_json`).
2. **`note_sections` & `note_sections_fts`:**
   - Every note is split by Markdown headings (`#` through `####`), keeping full heading breadcrumbs (for example `"Heating > Annual Service"`).
   - Long sections (> 260 words) are divided into paragraph-aligned passages (~160–240 words) under the same section heading so `ask()` always quotes concise, self-contained passages word for word within the caller's word budget (default ~800 words).
   - Each passage stores its 256-dim L2-normalized local feature-hash vector (`embedding`) and is indexed in FTS5 (`note_sections_fts`) across title, section heading, project, tags, and passage text.
3. **`note_links`:** Tracks `[[Wiki Links]]` and relative `[Markdown](links.md)` between notes.
4. **`notes_forgotten`:** Mirrors `Notes/.forgotten/*.json` for fast listing and 30-day retention checks.

---

## 5. What Happens on Outside Edits

Users are encouraged to edit their `.md` files directly in Obsidian, VS Code, or Notepad whenever they like:

1. **Fast change detection (`sync_notes_index_incremental`):** Before listing notes, opening a project, or answering `ask()` (throttled with a lightweight directory/mtime check), the engine compares each `.md` file's `(file_len, file_mtime_ms)` against `notes_index`:
   - **Unchanged files** are not reopened or re-parsed (checking 5,000 files takes milliseconds).
   - **New or externally edited files** are re-read, re-sectioned, and re-indexed in place **without rewriting the user's file on disk**. If an externally edited file had `trust: verified` in frontmatter, its effective `updated_at` becomes the newer file modification time; a brand-new file dropped into `Notes/` without `trust` frontmatter defaults to `source: you` and `trust: verified` (or `imported` / `unconfirmed` when brought in via *Bring a notes folder*).
   - **Files removed externally from `Notes/`** (outside the app's own *Forget* button) have their stale index rows cleaned up automatically so `ask()` never quotes a file the user deleted in File Explorer.
2. **Full rebuild anytime:** Calling `rebuild_notes_index()` clears `notes_index`, `note_sections`, `note_sections_fts`, `note_links`, and `notes_forgotten` inside a single SQLite transaction and rebuilds everything cleanly from `Notes/`, reporting `(processed, total)` progress.
