# Stash

**A friendly desktop app that gives your AI a memory you can open, read, and trust — so you never start over and never get fooled by confident wrong answers.**

![Stash Today Screen](docs/screenshots/04-today.png)

---

## Why Stash Exists

Starting a new AI chat often feels like explaining your whole life from scratch. And when an AI *does* try to remember things, it can quietly guess or mix up old details.

Stash puts a calm, readable notebook right on your computer, looked after by **Pip**, your pocket-owl librarian:

- **You can open and read every memory** in plain English — confirm what is still true, fix what changed, or move anything to **Recently forgotten** (with one-click **Undo** for 30 days).
- **Bring your existing memories in:** Paste your saved memories from ChatGPT (*Settings → Personalization → Manage memories*) or any list of facts about yourself into **Bring your memories**. Multi-fact bullets are split automatically, duplicates already in your notebook default to **Skip**, and approved notes arrive as yellow (**"I think this"**) from **Imported** until you confirm them.
- **Move smoothly to a new computer:** In **Settings**, click **Save my notebook to move it** to export one date-stamped `.stashbook` file holding memories, long notes, project tasks, skills, do-not rules, claims, team messages, colour labels, replacement history, your 30-day forgotten bin, and crew notes. Then click **Open a notebook from another computer** to **Add to my notebook** or **Replace my notebook** (saving a complete safety backup first). Add skips identical files and stops safely if a long note has the same name but different contents; rename it first or choose Replace. New move files require this version or newer; older files still open.
- **Clear labels show who saved what:** Anything your connected AI saves is clearly marked **Saved by your AI**, so you can always tell it apart from notes you typed yourself.
- **Three honest trust labels** keep your AI grounded:
  - **Green — "I know this":** Something you typed yourself or confirmed recently. Only you can make something green, never your AI.
  - **Yellow — "I think this":** An older note (turns yellow after 90 days by default unless you confirm it), something your AI saved for you (tap **Still true** on Today to make it green), or a note from **Bring your memories**.
  - **Grey — "I don't know this yet":** When nothing in your notebook matches, your AI says so and asks — it never guesses or stores a guess as fact.
- **Small, focused answers:** Instead of dumping your whole notebook into every chat, when your AI asks a question Pip finds just the **3 to 6 short quotes** that answer it (including important safety notes like allergies and medicines), flags disagreements, warns before past mistakes repeat, and counts how many words of reading it saved your AI today.
- **One app, two depths ("More" for Notes & Projects):** Beginners get a simple, jargon-free memory app out of the box. Whenever you want a full personal library, tick **Show More features (Notes and Projects)** in **Settings** to unlock:
  - **Notes:** Plain Markdown (`.md`) files on your computer with headings, folders, tags, trust badges, and 30-day **Undo** — editable inside Stash or in Notepad / Obsidian, and searched alongside your short memories in one small answer.
  - **Projects ("Pick up where I left off"):** See each project's goal, status, next step, open `- [ ]` tasks gathered across its notes, and what changed since you last looked (or ask your connected AI to `resume_project`).
  - **Bring a notes folder:** Preview and **copy** an existing folder of `.md` or `.txt` notes (such as an Obsidian folder, up to 10,000+ notes with a progress bar and cancel button) into your library without changing your original folder.
- **Automatic daily safety backups & safe uninstall:** Pip quietly keeps up to 14 days of daily safety backups on your computer for one-click recovery, and uninstalling Stash keeps your saved notebook on your computer by default so reinstalling never loses your notes.
- **Built-in Help & plain-English guide:** Includes an in-app **Help** screen and a full illustrated [User Guide](docs/user-guide.md), adjustable **Text size** (*Standard*, *Large*, *Extra large*), high-contrast labels, full keyboard navigation, screen-reader labels, and respect for reduced-motion settings.
- **Private by default (proven by automated audit):** Everything lives on your computer. No accounts, no cloud uploads, no analytics, no tracking, and zero HTTP client crates in the default offline build. See [docs/privacy.md](docs/privacy.md).

---

## A Quick Peek Inside

| Welcome Tour (3 simple screens) | Your Notebook |
| --- | --- |
| ![Welcome](docs/screenshots/01-onboarding-welcome.png) | ![Notebook](docs/screenshots/05-notebook.png) |

| Your Starter Crew | Connect Your AI |
| --- | --- |
| ![Crew](docs/screenshots/06-crew.png) | ![Connect](docs/screenshots/07-connect.png) |

| Bring Your Memories In | In-App Help & Quick Guide |
| --- | --- |
| ![Bring Your Memories](docs/screenshots/09-bring-memories.png) | ![Help](docs/screenshots/10-help.png) |

---

## Getting Started (For Beginners)

1. **Download and run the Windows installer** (`Stash_0.1.0_x64-setup.exe`) from the [Stash 0.1.0 release page](https://github.com/LevelEverythingCompany/stash/releases/tag/v0.1.0). It installs for your user account only, with no administrator password.
   - **This installer is not signed.** Windows may say *"Windows protected your PC"* and *"Unknown publisher"*. Before you click **More info → Run anyway**, check that the file came from that page and that its SHA-256 matches the published `SHA256SUMS.txt` (in PowerShell: `Get-FileHash .\Stash_0.1.0_x64-setup.exe`). If they differ, don't run it.
   - **Some PCs will block it completely.** Where Windows 11's Smart App Control or a work or school policy is on, Windows can refuse an unsigned installer with no **Run anyway** choice. Please don't turn that protection off for Stash.
   - Made for 64-bit Windows 10 and 11. **Windows 10 has not been tested yet.** It needs Microsoft Edge WebView2, which Windows 11 already includes.
2. **Meet Pip in 3 quick screens** and click **Open sample notebook** to explore a fictional notebook (Maya's spring garden and book club) — or open **Bring your memories** to paste and review your existing memories from ChatGPT or another notes app.
3. **Ask Pip a question** right on the **Today** screen to see the exact quotes, trust labels, and word savings your AI receives.
4. **Connect your AI** on the **Connect** tab:
   - **Claude Desktop, LM Studio, or Cursor (one click):** Click **Connect to Claude**, **Connect to LM Studio**, or **Connect to Cursor**. Stash backs up your existing settings file first and safely merges Stash in without touching any other helper. Restart your AI app once and you're ready!
   - **ChatGPT:** Follow the 3 illustrated steps on the Connect screen, or click **Copy starter note for ChatGPT** to bring your notes and honesty rules into ChatGPT right away.
   - **Visual Studio Code & Claude Code:** Use the **Copy these settings** cards on the Connect screen to copy ready-made settings in one click.
5. **Meet your Starter Crew** on the **Crew** tab — **Planner**, **Researcher**, and **Writer** run inside your own AI with **no extra accounts or keys**, share your notebook, pass short handoff notes to each other, and log slips so Pip warns before a mistake repeats.
6. **Need a hand?** Click **Help** in the left menu anytime, or read the full plain-English [User Guide](docs/user-guide.md).

---

## For Developers: Running & Building Locally

### Prerequisites
- Node.js 20+ and npm
- Rust (`rustc` and `cargo`)
- On Windows: Visual Studio Build Tools (Desktop C++ workload) and NSIS (`makensis.exe`, bundled automatically by Tauri or installed locally)

### Run Tests & Librarian Quality Check
```bash
# Frontend UI, onboarding, plain-language, secret-guard, privacy-audit, and WCAG AA checks
npm run test

# 80-case fictional memory evaluation suite + 62-case long-notes library evaluation suite
# (Note: evals/holdout.json [29/30], evals/holdout-2.json [40/40], and evals/notes-holdout.json [30/30] have all been SEEN — write a fresh unseen holdout next round)
npm run eval
npm run eval:notes

# Your AI team: 42 development cases (why_did_we, watch_out, check_facts); the 20-case evals/team-holdout.json was run once honestly (17/20, then 20/20 after two runner fixes and one wording fix)
npm run eval:team

# Team speed check: 10,000 messages, 5,000 claims, 1,000 do-nots, 500 notes (inbox and who_is_on < 100 ms, check_facts < 3 s)
cargo run --release -p stash-core --example bench_team

# Round 7 (secret masking, privacy labels, capture, skills, errands): 30 development cases; the 20-case evals/round7-holdout.json, written before the features, passed 20/20 on its first run
npm run eval:round7

# Round 7 speed check: 1 MB reply masked, 500 inbox notes filed, errands on a 500-note notebook
cargo run --release -p stash-core --example bench_round7

# 5,000 x 1,500-word notes + 50,000-memory scale benchmark (< 300 ms ask(), < 2 min full re-index, < 1 s 1-note re-index, < 3 s app start)
cargo run --release -p stash-core --example bench_notes_5k

# 50,000-memory scale benchmark (< 200 ms ask(), < 3 s cold app start)
cargo run --release -p stash-core --example bench_50k

# TypeScript type check
npx tsc --noEmit

# Core storage, librarian engine, AI safety limits, backup recovery, and end-to-end stdio tests
cargo test --workspace

# Run every release check and stage an unsigned test build in gitignored release-unsigned/ (docs/release.md covers real releases)
node scripts/release.mjs --unsigned
```
*(On Windows, if `link.exe` is not on your default PATH, prefix Cargo commands with `scripts\with-msvc.cmd`.)*

### Run the Desktop App in Development
```bash
npm install
npm run tauri:dev
```

### Build the One-Download Windows Installer
```bash
npm run build:installer
```
This single command compiles the native `stash-mcp.exe` companion binary, builds the release `Stash` desktop app, and packages a per-user Windows `.exe` installer at:
```text
target/release/bundle/nsis/Stash_0.1.0_x64-setup.exe
```

### Secret & Privacy Guard
A git pre-commit hook (`.githooks/pre-commit`) runs `scripts/secret-guard.mjs` before every commit to prevent accidental commits of keys, tokens, emails, or user directory paths.
```bash
npm run secret-guard
npm run secret-guard:history
```

---

## Guides, Launch Pack & License

- See [docs/user-guide.md](docs/user-guide.md) for the plain-English beginner guide with screenshots.
- See [docs/privacy.md](docs/privacy.md) (and [PRIVACY.md](PRIVACY.md)) for our audit-verified local-first privacy policy.
- See [docs/ai-apps.md](docs/ai-apps.md) for documented Windows desktop AI app connectors and safety rules.
- See [docs/renaming.md](docs/renaming.md) for how `brand.json` supports a future one-file rename with automatic user migration.
- See [docs/release.md](docs/release.md) for cutting local releases and turning on signed updates later.
- See [docs/notes-design.md](docs/notes-design.md) for the Markdown notes layout, frontmatter format, and rebuildable index design.
- See [docs/decisions.md](docs/decisions.md) for architecture and design choices across Rounds 1–5.
- See [docs/launch-decisions.md](docs/launch-decisions.md) for launch options and cited research on naming, licensing, ChatGPT connectivity, code signing, and updates.
- See [docs/manual-test-checklist.md](docs/manual-test-checklist.md) for the manual pre-launch verification walkthrough.
- See [site/index.html](site/index.html) for the local zero-script static landing page.
- See [CHANGELOG.md](CHANGELOG.md) for what is in this version and its known limits.
- The source code lives at [github.com/LevelEverythingCompany/stash](https://github.com/LevelEverythingCompany/stash).
- Stash is free and open source under the [MIT License](LICENSE). The installer places `THIRD-PARTY-NOTICES.txt`, with the licences of the open-source parts Stash is built from, next to the app.

Copyright (c) 2026 The Level Everything Company.
