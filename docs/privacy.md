# Privacy Policy

*Last checked against the app: December 22, 2026.*

**In plain words:** Your notebook stays on your own computer. There are no accounts to create, no analytics or crash trackers, and neither the desktop app nor its built-in AI helper makes network calls behind your back.

The no-network promises below are checked automatically before every release by [`src/test/privacyAudit.test.ts`](../src/test/privacyAudit.test.ts). If a code change adds an unexpected network library or remote web request, the release check fails.

---

## 1. Your notes stay on this computer

- All memories, colour labels (*"I know this"*, *"I think this"*), older set-aside versions, the 30-day *Recently forgotten* Undo bin, Starter Crew handoff notes, lessons, and preferences are saved in a local database file inside your personal app folder on your computer (or inside another local folder you pick in **Settings**).
- Your 14 automatic daily safety backups (which include your long notes and skills) and any `.stashbook` or `.md` files you export also stay strictly on your own computer unless you move them yourself.
- Uninstalling the app leaves your notebook untouched by default unless you explicitly tick **Also delete my notebook**.

## 2. No accounts, no analytics, and no hidden network traffic

Our technical audit verified all four places where a desktop app could reach the internet:

1. **Core library and AI helper (`stash-core` and `stash-mcp`):** Compiled with **zero** HTTP, WebSocket, or network client libraries. Searching your notebook (including smart word and spelling matching) runs 100% locally on your computer with no downloaded cloud models.
2. **Desktop app shell (`stash-desktop`):**
   - Ships with **zero** analytics, telemetry, advertising, or crash-reporting libraries.
   - Its WebView runs under a locked Content Security Policy (`connect-src 'self' ipc: http://ipc.localhost`) that blocks remote scripts, external fonts, and outbound web fetches, with **zero** browser permissions granted (`"permissions": []`).
3. **Automatic update checks (switched OFF today):**
   - In version `0.1.0`, automatic update checks are **disabled and not compiled into the default build** (`"enabled": false` in `src-tauri/updater.config.json`, `default = []` in `src-tauri/Cargo.toml`), so the app never contacts an update server.
   - If a future release turns signed update checks on, this policy will be updated first to state the exact `https://` update address and how to turn checks off.

## 3. What happens when you connect an AI app

Connecting an AI is always your choice — nothing is connected until you click **Connect** or paste a note yourself.

- **Small, relevant quotes by default:** When a connected AI (such as **Claude Desktop**, **LM Studio**, or **Cursor**) asks your notebook a question, Pip sends back the **3 to 6 short passages** that match it (plus any relevant past lesson), rather than your whole notebook.
- **It can also open more when it needs to:** A connected AI can search and list your memories and notes, read a note, look up a project's goal, tasks and next step, and read the team board, handoff notes, lessons and approved skills. Treat connecting an AI as letting it read your notebook, except for the notes below.
- **Notes marked "Has secrets" are never shown to an AI.** Notes marked **Private** can be used, with a reminder to keep them between you and the AI. That reminder is a request; Stash cannot control what the AI app does with it.
- **Things that look like passwords, keys and card numbers are hidden** from every reply. This catches common patterns, not every possible secret, so mark sensitive notes **Has secrets**.
- **It can save, but not approve:** An AI can save memories and notes, which stay yellow until you confirm them.
- **What your chosen AI app does next depends on that AI app:**
  - **Cloud AI apps** (such as Claude Desktop, ChatGPT, Cursor when using cloud models, or Visual Studio Code Copilot) send the passages they read during a conversation to their AI provider's servers so their model can answer you. Anything read by those apps is governed by **that AI provider's own privacy policy and account settings** (for example, whether you turned model training off in your Claude or OpenAI account).
  - **Local offline AI apps** (such as **LM Studio** running a model downloaded onto your own PC) process those passages locally on your computer without sending them to the cloud.
- You can click **Disconnect** on the **Connect** screen at any time to stop an AI app from reading or saving notes.

## 4. You are always in control

At any time in **Settings** or **Notebook**, you can:
- Read, edit, confirm, or forget any note (including notes marked **Saved by your AI**).
- Undo any forgotten note within **30 days** from **Notebook → Recently forgotten**.
- Open your notebook folder directly on your computer, export a readable copy, or save one portable `.stashbook` file to move to another computer.
- Click **Delete everything** in **Settings** to permanently clear your memories, notes, skills and daily safety backups in the notebook you have open. Files you exported, a notebook left in an earlier folder, and files in your Capture inbox folder are yours to delete.

## 5. Folders that sync, and other people on your computer

Your notebook is saved as ordinary, unencrypted files. If you put it, a move file, or your Capture inbox in a folder that OneDrive, Google Drive or Dropbox copies online, that service gets a copy too. Anyone who can open your Windows account can read the files.
