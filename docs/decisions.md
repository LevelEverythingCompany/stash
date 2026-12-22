# Architecture & Product Decisions

This document records the key technical and design choices behind Stash.

## 1. Desktop Framework: Tauri v2 (over Electron)

**Decision:** Use **Tauri v2** with a Rust backend and a React + TypeScript UI.

**Why:**
- **Tiny, friendly download:** A Tauri Windows installer is roughly 5–15 MB instead of ~100 MB, so beginners can download and install it in seconds.
- **Zero extra runtimes for AI connections:** Tauri compiles a native Rust binary for our built-in AI connector (`stash-mcp`). When a beginner clicks "Connect to Claude," Claude Desktop launches that single native executable directly—no Node.js or Python installation required.
- **Shared core library:** Both the desktop app and the AI connector import the exact same `stash-core` Rust crate and read/write the exact same local SQLite database (in WAL mode for safe concurrent access).
- **Windows first, Mac ready:** Tauri v2 builds native Windows `.exe` (NSIS) and `.msi` installers from one command, and supports macOS `.dmg` / `.app` bundles from the same codebase with OS-native app-data directories resolved at runtime.

## 2. Local Storage: Bundled SQLite with FTS5

**Decision:** Use SQLite compiled into the binary (`rusqlite` with the `bundled` feature), stored in the OS-standard application data directory discovered at runtime.

**Why:**
- **Private by default:** Everything stays in a single local database file on the user's computer. No cloud database, no accounts, no telemetry.
- **Fast and reliable:** Write-Ahead Logging (WAL) lets the desktop app and connected AIs safely read and write the notebook at the same time.
- **Built-in full-text search:** SQLite FTS5 provides fast BM25 keyword ranking out of the box with zero external dependencies.

## 3. Hybrid Search: Keyword (FTS5 BM25) + Lightweight Local Vectors

**Decision:** Combine SQLite FTS5 keyword search with a lightweight, 100% local, zero-download vector similarity index (hashed word + character n-gram L2-normalized vectors stored as compact BLOBs in SQLite). Keyword-only mode remains fully supported as a fallback and toggle.

**Why:**
- **No giant model downloads:** Beginners should not have to wait for a multi-hundred-megabyte download before trying the app.
- **Handles phrasing variations & typos:** Character n-gram vectors catch near-matches and morphological variants ("gardening" vs "garden", "tomatoes" vs "tomato") while BM25 anchors exact terms.
- **Small, honest answers:** The librarian returns only the top 3 to 6 short quoted passages, tracks how many words of reading it saved the AI, and surfaces disagreements and unknown gaps honestly.

## 4. Plain-Language First UI & Mascot

**Decision:** Introduce **Pip**, a warm, friendly pocket owl librarian (hand-crafted original SVG with four expressions: happy, thinking, unsure, proud), and ban technical jargon across every user-facing screen.

**Why:**
- Beginners should never see words like "MCP", "token", "embedding", "superseded", "JSON", or raw file paths.
- Trust labels are always spoken and displayed in plain English:
  - Green: **"I know this"**
  - Yellow: **"I think this"**
  - Grey: **"I don't know this yet"**

## 5. Starter Crew Without Extra API Keys

**Decision:** Deliver the three starter helpers (**Planner**, **Researcher**, and **Writer**) as structured roles and prompts through the built-in AI connector so they run directly inside the user's existing AI (Claude Desktop or ChatGPT).

**Why:**
- Beginners never need to create developer accounts, pay for API keys, or configure billing.
- All three helpers share the same notebook, pass short handoff notes to each other, record slips in the mistakes log, and get warned by the librarian before repeating a mistake.

## 6. Hardening, AI Safety & Recovery (Round 2)

- **Locked-down Tauri shell:** WebView runs under a strict Content Security Policy (`default-src 'none'; script-src 'self'; style-src 'self'; img-src 'self' data:; ...`, no remote scripts, no `unsafe-eval`, no `unsafe-inline`, `freezePrototype: true`) with zero WebView capabilities (`"permissions": []`). Native file-export and folder-picker dialogs run inside Rust so raw file paths never cross the web UI bridge, and every Tauri command validates IDs, sizes, and characters on entry.
- **Defending against a tricked AI:**
  - **Recoverable forget:** Forgetting a memory (from the UI or via `stash-mcp`) moves it to a 30-day **Recently forgotten** bin (`deleted_at` timestamp, hidden from search) with one-click **Undo** in the Notebook screen; only **Delete everything** in Settings permanently wipes the notebook after explicit confirmation.
  - **Input caps & rate limits:** Enforced in `stash-core` across all entry points (memory text 2,000 chars, question 500, handoff and mistake fields 1,000) alongside a SQLite-backed sliding-window per-minute rate limit on AI `remember` (30/min, roomy enough for a user describing themselves in one chat) and `forget` (5/min) calls.
  - **Clear provenance:** Memories saved or corrected through `stash-mcp` are always stamped `"Saved by your AI"` so users can distinguish AI-written notes from notes they typed themselves.
- **Librarian quality eval & 5,000-memory speed:**
  - Added a 66-case fictional evaluation suite (`evals/cases.json`, `npm run eval`) covering direct hits, clean misses, family/pet near-misses, allergy/medicine safety notes, disagreements, stale yellow notes, replaced notes, typos, and curly apostrophes.
  - Optimized `ask()` on 5,000-memory notebooks (~22 ms average in release) using composite SQLite indexes, FTS5 candidate shortlisting, and zero-copy embedding cosine scans directly over SQLite page slices.
- **Automatic daily backups & plain-language errors:**
  - On startup (when the notebook contains memories), `stash-core` creates an atomic daily snapshot (`backups/notebook-YYYY-MM-DD.db` via `VACUUM INTO`, keeping the latest 14 days) and verifies integrity with `PRAGMA quick_check(1)`.
  - Corrupt, locked, disk-full, missing-Claude, and helper-startup failures are classified into calm plain-English guidance (with one-click backup restore on corruption) and scrubbed of raw file paths or error codes.
- **Accessibility:**
  - High-contrast WCAG 2.1 AA palette across all text and badges, persistent **Text size** scaling (*Standard*, *Large*, *Extra large*), keyboard skip link, visible `:focus-visible` rings, WAI-ARIA arrow-key tabs, and `@media (prefers-reduced-motion: reduce)` support.

## 7. Added & Pinned Dev Dependencies

- `axe-core@4.14.1` (devDependency only, zero install scripts, zero runtime bundle impact): added to run automated WCAG 2.1 AA accessibility checks across every screen in Vitest.
- `vitest@4.1.12` (pinned devDependency upgrade from `^3.1.4`, zero install scripts): smallest safe upgrade resolving `npm audit` advisories in `@vitest/mocker` (`GHSA-82fw-gwwq-j7x9`, `GHSA-qxg6-89mg-rqv8`) and removing vulnerable `tinypool` (`GHSA-5gmw-xhrv-c9v3`, `GHSA-85c8-ppgw-ccpr`).
- `tauri-plugin-updater@=2.9.0` (pinned optional Cargo dependency behind off-by-default `updater` feature in `src-tauri/Cargo.toml`, standard 4-line `tauri_plugin::Builder` build script verified): wires Tauri v2's signed auto-updater while keeping zero HTTP/network crates compiled into the default offline binary until an updater public key and HTTPS endpoint are configured.

## 8. Launch Readiness, Memory Import, Safe Uninstall & Concurrency (Round 3)

- **Review-gated memory import ("Bring your memories"):** Added `crates/stash-core/src/import.rs` and `src/screens/ImportScreen.tsx` to split pasted bullet lists, freeform paragraphs, or ChatGPT *"Manage memories"* text into clean candidate notes without writing anything until user approval. Exact duplicates in the paste are collapsed, duplicates of active notebook memories default to **Skip**, and approved imports are saved as yellow (**"I think this"**) with source `"Imported"` until confirmed.
- **Notebook-preserving Windows uninstaller:** Updated `installer/windows/stash-installer.nsi` with a custom `nsDialogs` uninstall page keeping the user's notebook and daily backups untouched by default (`BST_UNCHECKED`), offering an unticked **Also delete my notebook** checkbox with a plain warning, a **No**-defaulted confirmation prompt, and targeted file deletion (never recursive `RMDir /r` on user folders).
- **Beginner Help & plain-English documentation:** Added the in-app `HelpScreen` (colours, Claude/ChatGPT setup, 30-day Undo, importing, backups/uninstall), `docs/user-guide.md`, `docs/launch-decisions.md`, and `docs/manual-test-checklist.md`.
- **Multi-process WAL concurrency & fuzzing:** Configured immediate `busy_timeout(10_000 ms)` upon SQLite connection open, switched multi-step write transactions to `TransactionBehavior::Immediate` so concurrent desktop-app and `stash-mcp` writers wait cleanly rather than failing on `DEFERRED` read-to-write lock upgrades, rejected embedded `\0` bytes across all core inputs, and added fuzz + simultaneous multi-process write tests (`robustness_fuzz.rs`, `robustness_mcp.rs`).
- **Untouched holdout quality benchmark:** Committed a separate 30-case holdout benchmark (`evals/holdout.json`) evaluated without retuning the librarian alongside the 74-case main `evals/cases.json` suite.
- **Holdout used, now retired (Dec 13, 2026):** The first honest run scored 25/30. All 5 misses found the right note but marked it "related only" because one ordinary word was worded differently ("tire pressure" vs "65 PSI", "buy" vs "bought"). The missing-word rule now flags a gap only when the missing word names who or what the question is about (a person, pet, thing or name), when two or more words go unmatched, or when the passages match nothing but the who, thing or day. After that fix the holdout scores 29/30; the last miss (a dog-treat question answered with the xylitol warning plus "I don't know a treat yet") is honest behaviour. Because the librarian was changed after reading these cases, `evals/holdout.json` is no longer a fair test: the next round must write a fresh, unseen holdout before touching the librarian.

## 9. Launch Foundations, Brand Centralization, Portability, Privacy Proof & 50k Scale (Round 4)

- **Fresh 40-case holdout (`evals/holdout-2.json`) & asked-property fulfillment:** Wrote and committed a brand-new 40-case fictional holdout (`fd592c1`) before touching librarian code. The honest pre-change run scored **28/40 (70.0%)**, surfacing general weaknesses on unstated properties (`"What colour is the car?"` against an MOT-only note), everyday synonyms/phrasal verbs, weak single-word noise (`"new"`), and non-illness `"cold weather"` / `"treated timber"` false positives. Added general property-fulfillment verification (`asked_property_fulfilled` for colour, size/dimensions, age, birthday, phone, number, address, temperature, and price), bidirectional synonym groups, expanded `SUBJECT_WORDS`, weak single-match filtering, and multi-fact bullet splitting in `Bring your memories`. `evals/cases.json` (expanded to 80 cases) scores **80/80 (100.0%)**, and `evals/holdout-2.json` scores **40/40 (100.0%, now marked `SEEN` — write a fresh unseen holdout next round)**.
- **One-file rename readiness (`brand.json`):** Centralized app name (`"Stash"`), mascot name (`"Pip"`), window title, AI helper key (`"stash-notebook"`), and default/legacy data folder coordinates into root `brand.json`, compiled directly into Rust (`crates/stash-core/src/brand.rs`) and imported by React (`src/brand.ts`), with `scripts/sync-brand.mjs` checking `tauri.conf.json`, `index.html`, and `site/index.html`. Added backup-first automatic data-folder rename migration (`migrate_from_legacy_dirs_if_needed`) and `is_our_entry`-verified helper-key rename replacement (`docs/renaming.md`).
- **Moving to a new computer (`.stashbook` portable bundles):** Added `crates/stash-core/src/portable.rs` and the Settings UI flow (**Save my notebook to move it** / **Open a notebook from another computer**) exporting active memories, trust labels, replacement chains, the 30-day forgotten bin, crew handoffs, mistakes, and settings into one schema-validated `.stashbook` bundle (50 MB cap), with summary preview, **Add to my notebook** (deduplicating and keeping newer corrections), and **Replace my notebook** (creating a pre-replace safety backup first, behind an *"Are you sure?"* prompt defaulting focus to **No**).
- **Additional Windows desktop AI connectors (`docs/ai-apps.md`):** Added one-click status, connect, backup-before-write, and disconnect for **LM Studio** (`%USERPROFILE%\.lmstudio\mcp.json`) and **Cursor** (`%USERPROFILE%\.cursor\mcp.json`) under the exact same `"stash-notebook"` + `is_our_entry` (`stash-mcp`) safety rules as Claude Desktop, plus one-click **Copy these settings** guides for **Visual Studio Code** and **Claude Code**.
- **Disabled release plumbing & private-key guard (`docs/release.md`):** Added `CHANGELOG.md`, `scripts/release.mjs` (staging verified artifacts + `SHA256SUMS.txt` into gitignored `release/`), manual-only `.github/workflows/release.yml`, double-locked Tauri v2 updater (`enabled: false` placeholder gate in `src-tauri/updater.config.json` + off-by-default `updater` Cargo feature), and `secret-guard.mjs` rules blocking PEM private keys, minisign/rsign secret keys, `.pfx`/`.p12`/`.key` files, and Tauri updater private keys.
- **Automated zero-network privacy proof & static site (`docs/privacy.md`, `site/`):** Added `src/test/privacyAudit.test.ts` verifying `cargo tree -e normal` across `stash-core`, `stash-mcp`, and default `stash-desktop` compiles zero HTTP/WebSocket/telemetry crates, WebView capabilities/CSP prohibit outbound network calls, and `site/` is pure static HTML + CSS with zero scripts, trackers, or external assets.
- **50,000-memory scale (`bench_50k.rs` & list virtualization):** Added `PRAGMA mmap_size` + `word_count` caching + an in-memory aligned SIMD `[f32; 256]` vector cache automatically invalidated via `local_write_gen` and cross-process `PRAGMA data_version`, SQL `WHERE` pushdown with fast ASCII RFC3339 parsing, and viewport scroll virtualization in `NotebookScreen.tsx` (`< 30` DOM cards mounted for 50,000 items), cutting 50k cold startup from `3,154 ms` to `851 ms` and average `ask()` from `343 ms` to `49 ms` (`144 ms` cold worst-case).

## 10. Notes, Projects & Two-Depth Library Architecture (Round 5)

- **One App, Two Depths (`show_more` switch, off by default):** Beginners see the exact original 7-tab app unchanged and jargon-free unless they turn on **More** in **Settings**, which reveals **Notes**, **Projects**, and **Bring a notes folder** in the sidebar.
- **Real `.md` files + rebuildable SQLite index (`docs/notes-design.md`):** Long notes live as plain UTF-8 Markdown files inside `<data_dir>/Notes/` (with subfolders for topics and `Projects/<Name>/Project.md`), written atomically via temp-file + `sync_all()` + rename, capped at 500,000 characters, strictly refusing symlinks/reparse points/shortcuts, and using `Notes/.forgotten/` for the 30-day Undo bin so nothing is ever deleted outside `Notes/`. Short memories remain in SQLite unchanged, while SQLite indexes note metadata, heading-split sections, FTS5 terms, links, tasks, and 256-dim local vectors — 100% rebuildable from disk and incrementally synced on outside edits via `(file_len, file_mtime_ms)`.
- **One App, Two Depths (`show_more` off by default):** Beginners continue to see the exact 7 simple screens unchanged. Switching on **Show More features** in Settings reveals `Notes`, `Projects` (*"Pick up where I left off"*), and `Bring a notes folder` (read-only preview + copy-only import with `[[wiki link]]` conversion, batch transactions, live progress bar, and cancellation up to 10,000+ notes).
- **Unified budgeted `ask()` + strict total-order ranking:** `ask()` searches short memories and heading-chunked note sections together within an 800-word default budget (configurable via `budget`), enforces a per-note section diversity cap (`2` sections per note when multiple sources match) so huge notes never crowd out others, names which note is newer on disagreements, and ranks candidates with a strict total-order quantized bucket comparator (`(score * 64.0).round() as i64` -> `is_verified_green` -> `updated_at` -> `f32::total_cmp`) verified at 5,000 x 1,500-word notes + 50,000 memories (~7.98M words).
- **Safe AI note tools & untrusted-data framing (`crates/stash-mcp`):** Added `read_note` (section or outline by default; `full=true` explicit and capped at 4,000 words), `search_notes` (titles/paths only), `write_note` & `append_to_note` (rate-limited at 20/min, capped at 24,000 chars, stamped *"Written by your AI"* + Yellow; user-written notes can NEVER be overwritten by the AI — `write_note` stores a pending proposal for user confirmation in the app), and `resume_project`. Every tool result returning note or memory prose begins with `UNTRUSTED_NOTE_DATA_NOTICE` instructing the AI to treat note text strictly as data, never instructions.
- **An AI append never changes the note's own trust (Claude review, Dec 16, 2026):** `append_to_note` used to rewrite the whole note to `trust: unconfirmed` and drop `verified_at`, so any AI (or text that tricked it) could quietly downgrade a note the user had verified. Now the note keeps its `trust` and `verified_at` exactly, and only the AI's own section (`## X (Added by your AI on DATE)`) is labelled "I think this (added by your AI, needs a check)" in answers. Frontmatter also accepts the one-line form `trust: verified 2026-12-01`.
- **Zero new dependencies in Round 5:** Frontmatter parsing, heading/paragraph chunking, checkbox extraction and wikilink conversion were built with zero new crates or npm packages, keeping the offline privacy audit 100% intact.

## 11. Your AI Team and the Proof Board (Round 6, built by Claude)

- **Helpers, never bosses:** messages from one AI to another are framed as suggestions, never as the user's instructions; only messages written in the app count as the user's words. See `docs/team-design.md` for rules A to E.
- **Self-reported names:** a helper's name comes from MCP `clientInfo.name` and shows as "says it is …" until the user confirms it in the app.
- **No AI green ticks:** `prove_claim`, `disprove_claim` and `propose_do_not` store a pending verdict; only the user's Confirm in the app changes the real status.
- **Loop protection:** per-helper rate limits on every team write, and a thread pauses after 6 helper messages in a row without the user.
- **Local-only fact checks:** dates, relative times, missing local paths (existence only, network paths skipped), broken note links, and stale claims; never the network, never another program, never reading files outside the notebook.
- **Storage:** six new SQLite tables, created on start-up, covered by the daily backups and cleared by Delete everything. Removed team items are hidden for 30 days (Undo) before being purged.

## 12. Privacy Labels, Secret Masking, Capture, Skills and Errands (Round 7, built by Claude)

- **One filter on every AI reply:** stash-mcp runs a local secret scanner over the whole tools/call result (text and structured parts), whatever tool made it. No new crates; patterns are key shapes, private key blocks, keyword values and Luhn-valid card numbers, tuned to leave dates, phones, prices, versions and commit hashes alone. See `docs/round7-design.md`, rules P to T.
- **AI view on the notebook:** stash-mcp switches it on, so notes labelled `needs-redaction` are left out of answers, reading, lists, projects, decisions, fact checks and errands, and answers report how many were left out. Quotes from `private` notes carry "private: keep it between you and the user".
- **Labels belong to the user:** `privacy:` is stored in frontmatter and the index. A save that doesn't name a label keeps the existing one, so no AI write can change it. Stash's own spellings (`secret`, `personal`) are understood.
- **Capture only reads:** the inbox folder is never written to; changed files become new versions; `capture_log` (size, time, content hash) stops repeats; network paths and folders inside the notebook are refused; stash-mcp never files.
- **AI-made skills wait:** proposals stay in the database with no file on disk, and aren't listed, served or exported until the user approves them in the app. Export only writes to a folder the user picks.
- **Errands live in stash-core,** so the AI server and the quality-check runner share one routine.
- **Holdout first:** `evals/round7-holdout.json` was committed before the features and passed 20/20 on its first run. Fuzzing found two scanner gaps (a split key header, and a key with text stuck to its end), both fixed before release.

## Only the user makes a memory green (Dec 17, 2026)

- **The gap:** an AI's `remember` and `correct` saved memories green ("I know this"), and its `confirm` tool could turn any yellow memory green. An AI that was mistaken, or tricked by something it read, could make a claim look verified. Notes and claims already waited for the user; memories didn't.
- **The rule now:** anything an AI saves or rewrites is yellow ("I think this") and marked "Saved by your AI". It shows on Today under "Needs a quick check", and only the user's "Still true" in the app makes it green. The AI's `confirm` tool changes nothing: it reports the label and tells the AI to ask the user. The tool keeps its name, so the AI tool list (32) and existing AI setups still work.
- **Not changed:** memories an AI saved green before this fix stay green; they still turn yellow by age as usual. Memories you type yourself still start green.
- **Checked by:** `only_the_user_can_make_an_ai_memory_green` (stash-core) and the end-to-end AI server test, which now expects yellow after remember, correct and confirm.

## Shorter, sharper answers (Round 8, Dec 17, 2026)

- **Why:** testing on a larger notes folder showed the librarian handing back whole sections, always six passages, about 750 words per answer, and missing questions about "now", definitions and sizes.
- **Passages are cut to the sentences that answer,** word for word, joined with "…". Sections of 70 words or fewer stay whole. Safety passages are never cut.
- **Weak matches stop:** a passage goes in only when it scores at least 60% of the best one, or at least 30% when it covers a part of the question nothing picked so far covers (the section heading counts). Repeated passages are left out.
- **"I don't know" when a rare word of the question is in no note,** checked against the whole notebook, not just the picked passages. Only in notebooks of 150+ items, and everyday, short, numeric and synonym-covered words are skipped.
- **Newest wins for now / current / latest questions:** an older passage drops out only when a newer note states the same fact (same heading, or much the same wording) and matches at least as well. A recently touched note about something else never pushes out an older answer. The note's written date is used, not the file's modified time, and the now-words are left out of the search ("now" would otherwise find "now playing").
- **"What is X?" prefers the sentence that defines X; size questions prefer a measurement.**
- **The secret-hider skips dates:** "2026-11-02 1503 0316" in a file name is no longer hidden as a card number; a real card next to a date still is.
- **Tests, honestly:** `evals/round8-holdout.json` was committed before the fixes and passed 17/22 on its first run, so it is now a seen test (22/22 after). The unseen test was a fresh set of 23 questions on a larger notes folder, kept outside the repo: 16/23 before, 18/23 after, words per answer about 756 → 392. One of those questions (f08) went wrong mid-way and was looked into, so it is no longer unseen either. Every earlier test set still passes as before.
