# Changelog

All notable changes to this project are documented in plain words in this file.

## [0.1.0]

First public version, from The Level Everything Company, free and open source under the MIT License. **The Windows installer is not signed**, so Windows may show an "Unknown publisher" warning. Check the SHA-256 against `SHA256SUMS.txt` before running it. Made for 64-bit Windows 10 and 11 with Microsoft Edge WebView2 (included in Windows 11). **Windows 10 has not been tested yet.** Updates are manual: new versions appear on the [releases page](https://github.com/LevelEverythingCompany/stash/releases).

### Known limits
- Because the installer is unsigned, Windows can block it completely, with no "Run anyway" choice, on PCs where Smart App Control or a work or school policy is on.
- **Replace my notebook** trusts the file you open: its skills, rules, proven claims and confirmed helpers are switched on straight away. Use it only with your own notebook. **Add to my notebook** makes them wait for your approval.
- **Add to my notebook** does not carry over a "still true" or "forget" made on the other computer for a memory both computers already have. If both corrected the same memory differently, both wordings stay and show as a disagreement.
- Capture settings are not part of a move file. Set them again on the new computer.
- If the installer says a file is in use, close your AI app and try again.
- If the computer crashes in the middle of Replace, long notes may need to be restored by hand from the `.notes-previous-` folder beside your notebook.

### Fixed before release
- Move files hold large libraries of long notes, and now also bring skills, do-not rules, claims and team messages. A memory corrected several times on another computer no longer leaves its old wording current here.
- Daily backups keep protecting your memories when something in the Notes folder can't be copied, and include skills. Recovery keeps newer notes that are still healthy and only fills in missing or damaged ones.
- Skills, do-not rules, proven claims and confirmed helpers that arrive through **Add to my notebook** wait until you approve them, and team messages from the file are never shown to an AI as your own words.
- Choosing a different notebook folder copies everything, checks the copy, and only then switches. Connected AI apps follow it without a restart.
- Notes marked "Has secrets" no longer show their project goal, status or next step to an AI. Replies built from private notes carry the "keep it between us" reminder.
- AI additions to a note with an unfinished code block can no longer look like your own words.
- **Delete everything** and the uninstaller's erase option also clear skills, daily backups and set-aside copies, including in folders with non-English names.
- AI apps can connect on computers without the Visual C++ runtime. Earlier test builds could not start the AI connector there.
- The installer includes third-party licence notices, and says so if Microsoft Edge WebView2 is missing.
- Adding an exported notebook keeps its complete correction chains, including the newest memory when its predecessor has the same update time. Reimport can repair the missing-head state from the earlier candidate.
- Notebook move files now preserve long notes, project tasks, forgotten note files and their original contents. Older move files still open. Conflicting long-note names stop an Add import before anything changes.
- Daily backups include the Notes files with the database, also protect notebooks containing only long notes, and restore missing Markdown. Recovery keeps the previous Notes tree aside.
- Reading an AI-added section now identifies it as AI text needing a check, while the user's verified sections keep their own labels.
- Explicit uninstall erasure covers long notes and retained recovery files without following linked folders. Keeping the notebook remains the default.
- The release gate runs all quality suites and stages the new installer with checksums and a build manifest.

### Added
- **More, when you want it:** Turn on **Show More features** for long Markdown notes, projects with goals and tasks, a team board for several AI helpers, a proof board, out-of-date checks, phone capture through a synced folder, and skills your AI can follow once you approve them.
- **Who can see a note:** Mark any note **Private** or **Has secrets**. Things that look like passwords, keys and card numbers are hidden from AI replies.
- **Your private notebook:** Save, search, edit, confirm, and organize personal memories locally on your computer with three honest colour labels — Green (*"I know this"*), Yellow (*"I think this"*), and Grey (*"I don't know this yet"*).
- **Pip the pocket-owl librarian:** Finds only the 3 to 6 short quotes that answer a question, flags unstated details as related-only instead of guessing, surfaces health and allergy safety notes, highlights disagreements, and tracks how many words of reading it saved your AI.
- **One-click desktop AI connections:** Safely connect **Claude Desktop**, **LM Studio**, and **Cursor** with automatic settings backups before every change, plus a 3-step picture guide for **ChatGPT** and ready-to-copy settings for **Visual Studio Code** and **Claude Code**.
- **Bring your memories in:** Paste saved facts or bullet lists from another AI, split multi-fact lines automatically, review or edit each proposed note before saving, and skip duplicates.
- **Moving to a new computer:** Save one date-stamped `.stashbook` file holding all memories, colour labels, past corrections, the 30-day forgotten bin, and crew notes, then add or replace on another computer with an automatic safety backup first.
- **Starter Crew helpers:** Built-in **Planner**, **Researcher**, and **Writer** roles that share your notebook, pass handoff notes, and learn from a shared lessons log with no extra accounts or keys.
- **Safety, recovery, and accessibility:** 30-day *Recently forgotten* Undo bin, automatic 14-day rolling daily backups with one-click corruption recovery, notebook-preserving Windows uninstaller, WCAG 2.1 AA high-contrast palette, *Standard / Large / Extra large* text sizing, full keyboard navigation, and reduced-motion support.
