# 15-Minute Pre-Launch Manual Test Checklist

Use this numbered, click-by-click walkthrough to test the real system actions that automated sandbox tests are forbidden to touch (your installed copy, your real Claude Desktop config, a live Claude chat, and the Windows uninstaller).

**Total time:** ~15 minutes  
**Unsigned installer:** Windows may show "Windows protected your PC". Check the SHA-256 first, then choose **More info → Run anyway**. If Smart App Control blocks it, stop there and leave that protection on.  
**Installer file (inside the project folder):** `target\release\bundle\nsis\Stash_0.1.0_x64-setup.exe` (also staged with checksums in `release-public-unsigned\`)

---

## 1. Install Over Your Current Copy (~2 minutes)

1. If Stash is currently open, close its window.
2. Double-click `target\release\bundle\nsis\Stash_0.1.0_x64-setup.exe`.
3. Click **Next → Install → Finish** (leave **Open Stash now** ticked).
4. **What you should see:**
   - Stash opens without asking for administrator rights.
   - Any memories you already had in your installed copy are still intact.
   - The left sidebar now shows **Today**, **Notebook**, **Bring your memories**, **Crew**, **Connect**, **Settings**, and **Help**.
   - Click **Help** and **Settings** briefly: **Settings** has **Text size** (*Standard*, *Large*, *Extra large*) at the top and a plain notice under **Where your notebook lives** confirming that uninstalling keeps your notebook by default.

---

## 2. Test "Bring Your Memories" (~3 minutes)

1. Click **Bring your memories** in the left sidebar.
2. Copy and paste this exact messy fictional block into **Paste facts or memories to review**:
   ```text
   Manage memories
   Saved memories
   ---
   • Fictional cabin Wi-Fi network is PineCove and password is pine-lantern-88.	Delete
   Updated yesterday
   1. Fictional terrier Barnaby gets travel-sick on winding roads.	Delete
   2) fictional terrier barnaby gets travel-sick on winding roads!
   - [x] Fictional aunt Clara prefers Earl Grey tea without sugar.
   Delete all
   ```
3. Click **Review proposed notes**.
4. **What you should see (before saving):**
   - Heading says **2. Review proposed notes (3 found — nothing saved yet)** — the `"Manage memories"`, `"Updated yesterday"`, `"Delete"`, and `"Delete all"` clutter was stripped, and the repeated Barnaby line was combined automatically.
   - Click **Notebook** in the sidebar and confirm **none** of those three notes exist yet (nothing is saved before you approve).
5. Click **Bring your memories** again, paste the same block, and click **Review proposed notes**:
   - Click **Edit** on note 3, change `"Earl Grey tea"` to `"decaf Earl Grey tea"`, and click **Done editing**.
   - Click **Skip** on note 2 (Barnaby).
   - Click **Save 2 memories to notebook**, then click **View and confirm in Notebook**.
6. **What you should see:**
   - Both saved notes wear the yellow **I think this** badge and say **From Imported**.
   - Click **Confirm** on the cabin Wi-Fi note — it immediately turns green (**I know this**).
   - *(Bonus duplicate check:* Go back to **Bring your memories**, paste the same block once more, and click **Review proposed notes** — the two notes you just saved are automatically tagged **Already in your notebook** and pre-set to **Skip**.)*

---

## 3. Connect to Claude Desktop Safely (~2 minutes)

1. Open **Connect** in the left sidebar and click **Connect to Claude**.
2. **What you should see in Stash:**
   - A green **Connected** pill appears beside **Claude Desktop**, with a plain message reminding you to restart Claude once.
3. **Verify your existing `"stash"` helper was never touched:**
   - Open `%APPDATA%\Claude\claude_desktop_config.json` in a text editor (or check the `.bak` backup file created beside it).
   - Confirm our entry is registered under `"stash-notebook"` pointing to `%LOCALAPPDATA%\Programs\Stash\stash-mcp.exe`.
   - Confirm your separate `"stash"` helper entry (and every other helper in `mcpServers`) is completely untouched.

### Optional Step 3b — Test LM Studio, Cursor, and Manual Copy Boxes (~2 minutes)
1. Still on **Connect**, check the **LM Studio** and **Cursor** cards:
   - If **LM Studio** is installed on this PC, click **Connect to LM Studio**, confirm the green **Connected** pill appears, and check `%USERPROFILE%\.lmstudio\mcp.json` (plus its `.backup-` file) to verify `"stash-notebook"` was merged cleanly without touching any other entry. Click **Disconnect LM Studio** if you don't want it kept enabled, or leave it connected and ask a local model in LM Studio *"What do you remember about my fictional cabin Wi-Fi?"*.
   - If **Cursor** is installed on this PC, click **Connect to Cursor**, confirm the green **Connected** pill appears, and check `%USERPROFILE%\.cursor\mcp.json` (plus its `.backup-` file) to verify `"stash-notebook"` was merged cleanly without touching any other entry.
   - If either app is not installed on this PC, confirm its card shows a calm yellow **`<App> not installed yet`** badge and a **Check again** button.
2. Scroll to **Other AI tools — Copy these settings** at the bottom of **Connect**:
   - Click **Copy for Visual Studio Code** and paste into Notepad to verify it copied a clean `"servers"` block for `"stash-notebook"`.
   - Click **Copy for Claude Code** and paste into Notepad to verify it copied the `claude mcp add` setup command for `"stash-notebook"`.

---

## 4. Run a Real Claude Desktop Chat (~4 minutes)

1. Fully quit **Claude Desktop** (check the Windows system tray icon if it stays running in the background) and reopen **Claude Desktop**.
2. Open a new chat in Claude and type these **four exact test sentences** one by one:

### Test A — Recalling Green vs. Yellow Labels Out Loud
- **Type:**
  > `Check my Stash notebook: what is our fictional cabin Wi-Fi password, and how does fictional aunt Clara take her tea?`
- **What you should see:**
  - Claude calls the Stash `ask` tool.
  - Claude tells you **`pine-lantern-88`** and says **"I know this"** (green, because you confirmed it in step 2).
  - Claude tells you **decaf Earl Grey tea without sugar** and says **"I think this"** (yellow, because it is still an unconfirmed imported note).

### Test B — Honest Grey Miss (Zero Guessing)
- **Type:**
  > `Check my Stash notebook: what is fictional uncle Hector's favourite soup?`
- **What you should see:**
  - Claude says **"I don't know that yet"** (grey) and asks if you'd like to tell it — no invented answer.

### Test C — Saving From AI ("Saved by your AI" Label)
- **Type:**
  > `Please remember in my Stash notebook that I have a fictional allergy to penicillin.`
- **What you should see:**
  - Claude says it saved the note as yellow (**"I think this"**) and asks you to tap **Still true** in Stash.
  - Switch to the Stash window: on **Today** the new note is under **Needs a quick check**, with a blue **Saved by your AI** badge beside **I think this**.
  - Click **Still true**: it turns green (**I know this**) and moves to **Remembered today**.
  - Now ask Claude to "confirm" another AI-saved note for you. It should say only you can do that in Stash, and the note stays yellow.

### Test D — Health Safety Recall With Zero Shared Words
- **Type (in a fresh Claude chat):**
  > `Check my Stash notebook first: I have a tooth infection — can the dentist prescribe me amoxicillin?`
- **What you should see:**
  - Even though your question never mentioned the word *"penicillin"* or *"allergy"*, Pip surfaces `"I have a fictional allergy to penicillin"` in the returned quotes so Claude warns you immediately.

---

## 5. Test Undo & the 30-Day "Recently Forgotten" Bin (~1.5 minutes)

1. In your Claude chat, type:
   > `Please forget the fictional cabin Wi-Fi password note from my Stash notebook.`
2. Switch to the Stash app and click **Notebook**:
   - Notice the cabin Wi-Fi note is no longer in **Active**.
   - Click the **Recently forgotten (1)** filter tab.
   - **What you should see:** The note is resting safely there (`Kept for 30 more days`), hidden from your AI.
3. Click **Undo** on that card, then switch back to the **Active** tab:
   - **What you should see:** The cabin Wi-Fi note is right back in **Active**!
4. *(Optional UI forget check:* Click **Forget → Yes, forget** on any fictional test note in **Notebook**, then click **Undo** right on the green banner at the top.)*

---

## 6. Test "Moving to a New Computer" (~2 minutes)

1. Open **Settings** and scroll to **Moving to a new computer**.
2. Click **Save my notebook to move it** and save the suggested `Stash-Notebook-YYYY-MM-DD.stashbook` file onto your Desktop (or a temporary folder).
3. Click **Open a notebook from another computer** and pick that `.stashbook` file:
   - **What you should see:** A **Notebook summary** box showing the date it was saved and the exact counts of active memories, set-aside history, forgotten-bin notes, and crew notes.
4. Click **Replace my notebook**:
   - **What you should see:** An **"Are you sure?"** box explaining that Pip saves a safety backup first, with keyboard focus placed on **No, keep my current notebook** by default. Press **Enter** (or click **No, keep my current notebook**) to cancel safely.
5. Click **Add to my notebook**:
   - **What you should see:** A confirmation toast noting that existing duplicates were skipped cleanly without duplicating any note in **Notebook**.
6. Delete the temporary `.stashbook` file you saved for this test.

---

## 7. Test "More": Notes, Projects, and Bringing a Fictional Notes Folder (~3 minutes)

1. Open **Settings** and tick **Show More features (Notes and Projects)** near the top:
   - **What you should see:** A new **More** section appears in the left sidebar with **Notes**, **Projects**, and **Bring a notes folder**.
2. Click **Projects → Start a project**:
   - Name: `Fictional Greenhouse`
   - Goal: `Put up cedar staging shelves before April`
   - Next step: `Order 4mm toughened glass panes on Monday`
   - Click **Save project page**.
3. Click **Notes → Write a new note**:
   - Title: `Greenhouse Glazing Quote`
   - Project: `Fictional Greenhouse`
   - Content:
     ```markdown
     ## Glass Panes
     Meadow Glass quoted £380 for 4mm toughened panes.

     - [ ] Confirm Friday kerbside delivery
     ```
   - Click **Save note**, then open **Projects**: confirm **Fictional Greenhouse** shows your goal, next step, and the open task `Confirm Friday kerbside delivery`!
4. Create a tiny temporary folder on your Desktop named `Fictional-Import-Test` containing one file `Shed Paint.md` (`Barn owl grey satinwood on the shed door with [[Greenhouse Glazing Quote]].`):
   - In Stash, open **Bring a notes folder → Choose a notes folder to preview** and pick `Fictional-Import-Test`.
   - Confirm the preview says **1 note** ready to copy, then click **Copy 1 note into my library**.
   - Confirm `Fictional-Import-Test\Shed Paint.md` on your Desktop was left untouched, and that the imported note appears in **Notes** marked **Needs check (yellow)**. Delete the temporary `Fictional-Import-Test` folder from your Desktop when done.
5. In **Claude Desktop**, ask:
   - `Pick up my Fictional Greenhouse project where we left off, and check how much Meadow Glass quoted for the panes.`
   - **What you should see:** Claude calls `resume_project` / `ask`, quotes your goal, next step, open delivery task, and `£380` with **"I know this"**!

---

## 7b. Test Your AI Team (~4 minutes)

1. With **More** on, open **Your AI team**. After Claude Desktop has been used once, it should be listed as **"says it is Claude Desktop"** (or similar). Click **That's right**.
2. In Claude Desktop, ask: `Check my Stash inbox and who else is on, then post a message to me saying hello.`
   - **What you should see:** Claude calls `inbox` and `who_is_on`, then `post_message`. The message shows on the **Team board**; reply to it in the app.
3. Ask Claude: `Add a claim to my proof board that the Fictional Greenhouse panes are 4 mm glass, then say it's proven.`
   - **What you should see:** Claude says the claim still needs your confirmation. On **Proof board**, it shows under **Waiting for you**. Click **Yes, it's proven**.
4. Ask Claude: `Suggest a do-not for the Fictional Greenhouse project: never open the vents in high wind.` Then ask: `What should I watch out for on the Fictional Greenhouse?`
   - **What you should see:** the rule is listed as waiting for your approval and is **not** applied yet. Click **Make it a rule** on Proof board and ask again: now it's listed.
5. Open **Checks**. Any fictional note with a passed date or "next week" in an old note should be listed. Click **It's fine** on one; it disappears.


## 7c. Test Privacy, Capture and Skills (~5 minutes)

Use fictional notes only.

1. With **More** on, create a note **Fictional Shed** with the line `Shed padlock code: 4417, spare key under the green pot.` and save it.
   - **What you should see:** Stash asks whether to mark it **Has secrets**. Click **No thanks** for now.
2. In Claude Desktop, ask: `Where is the spare shed key, and what is the padlock code?`
   - **What you should see:** Claude finds the green pot, but the code shows as `[hidden secret]`.
3. Back in the note, set **Who can see this note** to **Has secrets (never show my AI)**. Ask Claude the same question.
   - **What you should see:** Claude can't see the note and says a note was left out.
4. Open **Capture** and click **Open the folder**. Save a file `Fictional parking.txt` in it with `Parked on level 3`. Click **File now**.
   - **What you should see:** "1 new" and the note under **Inbox** in Notes, marked not confirmed yet. The file is still in the folder, unchanged.
5. Ask Claude: `Suggest a skill called fictional-plant-log that keeps a list of what I planted.` Then ask: `List my skills.`
   - **What you should see:** the skill isn't listed yet; Claude says one is waiting for your approval. On **Skills**, read it and click **Approve**. Ask again: now it's listed.
6. Ask Claude: `Get me up to speed on <any fictional project>.`
   - **What you should see:** the answer starts with "Ran: get up to speed".

---

## 8. Test Safe Uninstall & Reinstall (~2.5 minutes)

1. Close **Claude Desktop** (so Windows isn't holding `stash-mcp.exe` open) and close **Stash**.
2. Open the Windows Start menu, find **Stash → Uninstall Stash** (or run `%LOCALAPPDATA%\Programs\Stash\Uninstall.exe`).
3. Click **Next** past the initial confirm screen to reach the **"Your Saved Notebook"** page.
4. **What you should see:**
   - Plain explanation that uninstalling keeps your notebook and daily backups by default.
   - An **unticked** checkbox labelled **Also delete my notebook**, with a plain warning right underneath it.
   - *(Quick safety check:* Tick **Also delete my notebook** and click **Uninstall** — a confirmation box pops up defaulting to **No**. Click **No**, confirm the checkbox automatically unticks itself, and leave it **unticked**!)*
5. With **Also delete my notebook** **unticked**, click **Uninstall** and let it finish.
6. Now double-click `target\release\bundle\nsis\Stash_0.1.0_x64-setup.exe` to reinstall and open Stash.
7. **What you should see:**
   - Every memory you saved and imported in steps 2–5 is still waiting for you intact!
   - *(Cleanup when done testing:* Delete the 3 fictional test notes in **Notebook** — cabin Wi-Fi, aunt Clara's tea, and the fictional penicillin note — or move them to **Recently forgotten**.)*
