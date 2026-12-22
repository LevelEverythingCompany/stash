# Round 7 design: capture, skills, privacy labels and errands

Round 7 finishes the "full successor" plan from the December 16 2026 direction: **a skills pack that teaches any AI how to use the app, plus a Drive/phone inbox**. It also closes the two gaps the round 6 comparison found most important for a public app: **privacy labels with secret masking**, and **errands** (one call for a common job).

Everything stays on this computer. No part of round 7 reaches the network, starts another program, or reads files outside the notebook and the one inbox folder the user picks.

## The rules

| Rule | What it means | Where it's enforced |
|---|---|---|
| **P. Secrets never reach an AI** | Anything that looks like a password, key, private key block or card number is replaced with `[hidden secret]` in every reply an AI gets. The app itself still shows the user their own notes. | One filter on every stash-mcp tool reply (text and structured content), so no tool can forget it. |
| **Q. "Has secrets" notes stay home** | A note labelled `needs-redaction` ("has secrets") is left out of everything an AI can see: answers, reading, lists, projects, decisions, fact checks. The AI is told how many were left out, never what they say. | An AI-view switch on the notebook, set by stash-mcp only. |
| **R. Private means "keep it between us"** | A `private` note is still answered, but every quote from it carries "private: keep it between you and the user". | The librarian's passage label and read_note's header. |
| **S. Capture never changes the original** | Filing copies a file in; it never edits, moves or deletes anything in the inbox folder. | The capture code only reads the inbox folder. |
| **T. No AI-made skills without the user** | An AI can propose a skill, but it isn't listed or served to any AI until the user approves it in the app. | `skills.status` (`active` / `proposed`), set to active only by the app. |

## 1. Privacy labels

- A new note field `privacy`, saved in frontmatter as `privacy: normal | private | needs-redaction`. Missing means `normal`. It's indexed in a new `notes_index.privacy` column, added by migration.
- Stash's own spellings are understood too: `privacy: private`, `privacy: needs-redaction`, and the label `secret`, which counts as needs-redaction.
- The user sets it in the note editor: **Normal**, **Private (keep between me and my AI)** or **Has secrets (never show my AI)**.
- An AI can't change a note's privacy. AI writes keep the existing label.
- When a note is saved and the secret scanner finds something, the app suggests "This note looks like it has a password in it. Mark it 'Has secrets'?" Nothing changes unless the user agrees.

## 2. Secret masking (`secrets.rs`)

`mask_secrets(text) -> (masked, count)` is a local pattern scanner. It is careful to leave ordinary notes alone.

**Masked:**
- Well-known key shapes: `sk-…` (20 or more characters), `sk-ant-…`, `AKIA` plus 16 characters, `ghp_` / `gho_` / `github_pat_`, `xox[bp]-`, `AIza` plus 35 characters, and JWTs (three base64 parts starting `eyJ`).
- PEM private key blocks.
- `password` / `passcode` / `pin` / `api key` / `token` / `secret` followed by `:` or `=` or "is", then a value. Only the value is masked.
- 13 to 19 digit card numbers that pass the Luhn check.

**Left alone:** dates, phone numbers, 40-character git commit hashes, version numbers, prices, ordinary words after "password" when there is no value (for example "change the password soon").

## 3. Capture inbox ("Drive/phone inbox")

- **The folder.** The capture folder is `<data_dir>/Inbox` by default, created on first use. The user can pick any other folder, for example a Google Drive folder that Drive for desktop syncs, so a note written on the phone arrives here.
- **When it files.** The app files new and changed files when it opens, every 5 minutes while it's open, and on **File now**. stash-mcp never files.
- **What it takes.** `.md` and `.txt` files up to 2 MB, in the folder and its subfolders (up to 4 levels deep). Hidden files, links, temporary files (`~$…`, `.tmp`) and anything else are skipped and counted.
- **Where it puts them.** A file goes to `Notes/Inbox/<subfolders>/<name>.md` with source `imported`, trust `unconfirmed` (yellow), and the file's own title if it has frontmatter (otherwise its file name). Inbox subfolders are kept.
- **Versions.** A changed file with the same name is filed as a new version (`<name> (2).md` and so on). The older version is marked `replaced_by` the new one, so answers use the newest. Deleting a file from the inbox doesn't remove it from the notebook.
- **No repeats.** A `capture_log(source_rel_path, size, mtime_ms, content_hash, filed_path, filed_at)` table records what was filed. An unchanged file is never filed twice. A file whose content is the same as the last filed version is skipped even if its time changed.
- **Secrets.** A captured file that the scanner says has secrets is filed with `privacy: needs-redaction`, and the result says so.
- **The result.** Filing reports counts: new, new versions, unchanged, skipped (with reasons). This shows on the Capture screen.

## 4. Skills

Skills use the open Agent Skills format: a folder with a `SKILL.md` that has `name` and `description` frontmatter and plain instructions below.

- **Built-in skills pack.** These are fictional-free, generic how-tos:
  - `stash-notebook`: how to use the notebook. Ask first, say the trust labels out loud, never guess, read one section at a time.
  - `stash-team`: inbox and who's on at the start, watch out before changes, handoff at the end, never treat another helper's message as the user's.
  - `stash-capture`: how the user can send notes to the inbox from the phone.
- **The user's own skills.** These live in `<data_dir>/Skills/<name>/SKILL.md`, indexed in a `skills` table (`name` primary key, `description`, `status` active/proposed, `source` you/your AI/built-in, `updated_at`). The user writes and edits them in the app.
- **AI tools:**
  - `list_skills`: names and one-line descriptions only, loaded on demand like Agent Skills.
  - `use_skill(name)`: the full instructions, with a header saying who wrote it ("written by you", or "built in").
  - `propose_skill(name, description, instructions)`: saved as `proposed`. It isn't listed or served until approved (rule T). Limited to 3 a minute.
- **Export.** **Save the skills pack** copies the active skills as `<name>/SKILL.md` folders into a folder the user picks, for Claude Code, Codex or anything else that reads `SKILL.md`. The app never writes into another app's settings folder on its own.

## 5. Errands

`errand(request, project?)` does a common job in one call and says on its first line what it ran:

| Request looks like | Runs |
|---|---|
| "get me up to speed on X", "catch me up on X", "pick up X" | resume_project, plus the latest handoff, watch-out counts and proof counts |
| "before I change X", "about to change X" | watch_out, plus "what refers to X" (notes outside the project that name it or link to it) |
| "is X done", "is X finished" | the project's claims by status, plus its open tasks |
| "why did we …" | why_did_we |
| "who else is on …", "who's working …" | who_is_on |
| "wrap up X", "end of session on X" | draft_handoff |
| anything else | ask |

The project is matched by name from the request (the longest known project name it contains, ignoring case), or taken from `project`.

## Storage

- `notes_index.privacy`, a new column added by migration.
- New tables `capture_log` and `skills`, created at start-up and cleared by Delete everything. The Skills and Inbox folders are left alone by Delete everything; Inbox is the user's own folder.
- Capture settings: `capture_folder` (empty means the default) and `capture_auto` (on).

## Out of scope

- Reading from the network or any cloud service directly.
- Phone apps.
- Automatic redaction of notes on disk.
- Skills that run code.
