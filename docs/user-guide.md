# Stash User Guide (Plain-English Edition)

Welcome to **Stash**! Stash is a calm, private notebook on your computer that gives your AI an honest memory — so you never have to explain yourself from scratch, and you never get fooled by confident guesses.

Everything in your notebook stays right on your own computer. There are no accounts to create, no cloud uploads, and no hidden tracking.

---

## 1. Meeting Pip on Your First Run

When you open Stash for the first time, **Pip** (your friendly pocket-owl librarian) greets you with a short, three-step welcome tour.

![Welcome to Stash](screenshots/01-onboarding-welcome.png)

At the end of the tour, you can click **Open sample notebook** to explore a fictional notebook (Maya's spring garden and book club) before adding your own notes or connecting an AI. Whenever you are ready for your own notes, you can clear the sample in **Settings**.

---

## 2. What the Three Colours Mean

Every memory in Stash wears an honest colour label. When your AI answers a question using Stash, it speaks these labels out loud so you always know how sure it is:

- **Green — "I know this":** A fact you typed in yourself or confirmed recently. Only you can make something green: your AI can't.
- **Yellow — "I think this":** An older note that hasn't been checked in a while (90 days by default), something your AI saved for you during a chat, or a note you pasted in through **Bring your memories**. One click on **Confirm** (or **Still true**) turns it green and refreshes the timer.
- **Grey — "I don't know this yet":** Shown whenever nothing in your notebook answers a question. Grey is **never** saved as a fact. Instead, your AI tells you honestly, *"I don't know that yet,"* and asks you.

Two extra helpful tags keep everything transparent:
- **Set aside as old:** When you click **Fix** to update a note, the older wording isn't erased — Pip tucks it aside and links it to your newer note so you can always see what changed.
- **Saved by your AI:** Whenever your connected AI saves a memory for you during a conversation, Stash labels it **Saved by your AI** so you can tell it apart from notes you typed yourself.

---

## 3. Your Daily Check-In (`Today`)

The **Today** screen is your calm home base.

![Today Screen](screenshots/04-today.png)

Here you can:
1. **Ask Pip a question** in the search bar to see the exact 3 to 6 short quotes (including important health or allergy safety notes), trust labels, and confidence level your AI receives.
2. **See how much reading Pip saved your AI today** (instead of dumping your entire notebook into every chat, Pip sends only the short quotes that matter).
3. **Review older yellow notes** under **Needs a quick check** and click **Still true**, **Fix**, or **Delete**.

---

## 4. Bring Your Memories In (No Empty-Page Start)

Already use ChatGPT or keep a list of personal facts in another notes app? Open **Bring your memories** in the left menu so you don't have to retype anything one by one.

![Bring Your Memories Screen](screenshots/09-bring-memories.png)

1. **Copy and paste your list:** For example, in ChatGPT open **Settings → Personalization → Manage memories**, select your saved memories, copy them, and paste them into Stash — or paste any bulleted list or short paragraph about yourself.
2. **Click "Review proposed notes":** Nothing is saved yet! Pip cleans up bullets, numbers, and extra buttons, splits multi-fact bullets (for example *"Is training for a 10k in April. Works as a school nurse."*) into separate proposed notes, and automatically sets any duplicates that are **Already in your notebook** to **Skip**.
3. **Keep, Edit, or Skip each note:** Adjust any wording you want, then click **Save memories to notebook**.
4. **Confirm at your own pace:** Imported notes start as yellow (**I think this**) with the source **Imported**, so your AI treats them gently until you confirm them.

---

## 5. Reading, Fixing, and Undoing (`Notebook`)

Open **Notebook** to browse, search, or filter every single memory on your computer.

![Your Notebook Screen](screenshots/05-notebook.png)

- **Add a memory:** Click **Add a memory** in the top-right corner. Anything you type yourself starts as green (**I know this**).
- **Fix a memory:** Click **Fix** on any card when a detail changes (like a new budget or address). Your updated note becomes green, and the older version moves to **Set aside as old**.
- **Undo a forgotten memory (for 30 days):** If you click **Forget** by mistake — or if your connected AI forgets something you wanted to keep — **it is not gone!** Every forgotten note moves into the **Recently forgotten** tab for **30 days** (hidden from your AI while there). Click **Undo** on the banner or inside **Recently forgotten** anytime within 30 days to bring it right back.

---

## 6. Connecting Your AI (`Connect`)

Open **Connect** when you are ready for your AI to use your notebook.

![Connect Your AI Screen](screenshots/07-connect.png)

### Connecting Claude Desktop, LM Studio, or Cursor (One Click)
1. Make sure **Claude Desktop**, **LM Studio**, or **Cursor** is installed on your computer and that you have opened it at least once.
2. In Stash, open **Connect** and click **Connect to Claude**, **Connect to LM Studio**, or **Connect to Cursor**.
   - *Safe by design:* Stash saves a backup copy of that app's settings file first and leaves every other helper untouched.
3. Close and reopen your AI app once.
4. Start a chat and ask: *"What do you remember about me?"* Your AI will quote your notes and say *"I know this"*, *"I think this"*, or *"I don't know that yet."*

### Visual Studio Code & Claude Code (Copy These Settings)
If you use **Visual Studio Code (Copilot Chat)** or **Claude Code**, scroll to **Other AI tools — Copy these settings** at the bottom of **Connect**, click **Copy for Visual Studio Code** or **Copy for Claude Code**, and follow the three short steps on the card.

### Using ChatGPT (Three Honest Manual Steps)
Because ChatGPT runs from cloud servers rather than launching helpers privately on your computer, Stash never opens a public internet tunnel into your home PC. Instead:
1. Click **Copy starter note for ChatGPT** on the **Connect** screen.
2. Follow the three illustrated steps to paste that note into ChatGPT's **Personalization / Custom Instructions** (or directly into a chat).
3. Whenever ChatGPT learns new facts later, paste them back into **Bring your memories**.

---

## 7. Your Starter Crew (`Crew`)

Open **Crew** to use three ready-made helpers that work right inside your own AI — with **no extra subscriptions or setup keys**:

![Starter Crew Screen](screenshots/06-crew.png)

- **Planner:** Breaks a goal or project into calm, clear steps and checks your notebook first.
- **Researcher:** Checks what you already know, flags any gaps honestly, and gathers facts.
- **Writer:** Drafts emails, letters, or plans in your own voice using your saved preferences.

Click **Copy starter line** on any helper card and paste it into your AI chat. As the helpers work, they leave short **Handoff notes** for one another, and any slip recorded in the **Mistakes log** teaches Pip to warn your AI before the same mistake repeats.

---

## 8. Text Size, Daily Backups, and Safe Uninstall (`Settings` & `Help`)

Open **Settings** anytime to adjust Stash to your liking, or open **Help** for a quick refresher right inside the app.

| Settings | In-App Help & Quick Guide |
| --- | --- |
| ![Settings Screen](screenshots/08-settings.png) | ![Help Screen](screenshots/10-help.png) |

- **Larger text size:** Choose **Standard**, **Large**, or **Extra large** at the top of **Settings** to scale letters and buttons comfortably across every screen. Stash also supports full keyboard navigation and respects your computer's reduced-motion setting.
- **How long memories stay green:** Pick 30, 60, 90, 180, or 365 days (or any custom number of days) before green notes gently turn yellow for a check-in.
- **Automatic daily backups & one-click recovery:** Pip automatically saves a daily safety backup of your notebook on your computer (keeping the last 14 days). If a power cut or crash ever damages your notebook file, Stash pauses safely and offers a one-click **Restore from daily backup** button. You can also click **Save backup now** or **Export readable notebook** anytime.
- **Moving to a new computer:** Under **Moving to a new computer** in **Settings**:
  - Click **Save my notebook to move it** on your old computer to save one date-named `.stashbook` file holding your memories, green and yellow colours, past corrections, 30-day forgotten bin, long notes, skills, and crew and AI team notes.
  - On your new computer, click **Open a notebook from another computer**. Pip checks the file first and shows a plain summary (how many notes and from what dates), then lets you choose **Add to my notebook** (skips duplicates and keeps the newer correction; skills, do-not rules, proven claims and confirmed helpers from the file wait until you approve them on **Skills**, **Proof board** and **Your AI team**) or **Replace my notebook** (saves a backup of your current notebook first and asks *"Are you sure?"* with **No** selected by default).
- **Uninstalling keeps your notebook safe by default:** If you ever uninstall or reinstall Stash on Windows, the uninstaller **keeps your saved notebook and backups by default** (unless you deliberately tick *Also delete my notebook* and confirm the warning).
- **Delete everything:** Only the red **Delete everything** button at the bottom of **Settings** (behind an *"Are you sure?"* confirmation) permanently wipes your notebook, including long notes, skills and its daily safety backups. Files you exported yourself stay.
- **Choosing a different folder:** An empty folder gets a full copy of your notebook, and the old copy stays where it was. If the folder already has a Stash notebook, Stash opens that one instead. If it holds other files, your notebook goes in its own **Stash Notebook** subfolder.

---

## 9. Optional Power Library: Turning On "More" (`Notes`, `Projects`, and `Bring a notes folder`)

By default, Stash hides extra screens so first-time users never feel overwhelmed. Whenever you are ready to keep longer notes and multi-note projects alongside your short memories:

1. Open **Settings** and tick **Show More features (Notes and Projects)**. A new **More** section appears in your left sidebar (turning it back off simply hides those tabs without deleting any notes).
2. **Notes:** Write long notes organized into folders with `##` section headings and `- [ ]` task checkboxes. Every note is saved as a plain `.md` file inside your `Notes` folder, so you can also open or edit it in Notepad or Obsidian anytime — Pip automatically notices outside edits and searches your long notes and short memories together in one small answer!
3. **Projects ("Pick up where I left off"):** Give any project a **Goal**, **Status**, and **Next step**. Stash gathers every open `- [ ]` task across that project's notes and highlights what changed since you last looked. In a connected AI chat, you can simply ask *"Pick up my Spring Garden project where we left off."*
4. **Bring a notes folder:** Have an existing folder of `.md` or `.txt` notes (like an Obsidian folder)? Choose it to see a preview of how many notes and folders will be copied (and which non-note or hidden files will be skipped), then click **Copy into my library**. Your original folder is never changed, `[[wiki links]]` convert cleanly, and imported notes start as yellow (**Needs check**) until you mark them verified.

## 10. Your AI Team (`Your AI team`, `Proof board`, and `Checks`)

If you use more than one AI helper (say Claude Desktop and Cursor), they share your notebook and can work as a team. Turn on **More** to see three extra screens:

1. **Your AI team:** shows which helpers were active in the last 30 minutes and what each says it is working on. A helper's name is what its app reports about itself ("says it is Claude Desktop") until you click **That's right** or **Rename**. **Pause this helper** lets it read but not write. The **Team board** holds messages between you and your helpers; open a conversation to read it, reply, mark it done, or remove it (removed messages can be brought back for 30 days).
2. **Proof board:** claims such as "The backup runs every night", grouped as **Needs proof**, **Proven** and **Disproved**. A helper can say a claim is true or wrong and give its evidence, but the claim only changes when you click **Yes, it's proven** (or **Yes, it's wrong**). Helpers can also suggest **do-not** rules for a project ("Never paint the fence when frost is forecast"); a suggestion only becomes a rule when you click **Make it a rule**.
3. **Checks:** lists things that might be out of date: dates that have passed ("expires on 3 March 2026"), words like "next week" in notes you haven't touched for over two weeks, files on this computer that no longer exist, and links to notes you replaced or forgot. Click **It's fine** to hide one. Everything is checked on this computer; nothing is looked up online.

**Safety rules your helpers follow:** a message from one helper is always shown to the others as a suggestion, never as your instruction. Each helper can post at most 10 messages a minute, and a conversation pauses after six helper messages in a row until you reply.

## 11. Privacy, Capture and Skills (`Capture` and `Skills` under More)

**Who can see a note.** Open a note and choose **Who can see this note**:

- **Normal:** your AI helpers can quote it.
- **Private (keep between me and my AI):** your helpers can use it, but every quote is marked "private: keep it between you and the user", so they know not to put it in an email, a post or anything shared.
- **Has secrets (never show my AI):** your helpers never see this note at all. When an answer would have used it, they're told how many notes were left out, so they can ask you instead.

Only you can change this. Notes your helpers write or change keep the label you chose.

**Passwords and keys are hidden automatically.** Before anything from your notebook reaches an AI helper, Stash replaces things that look like passwords, PINs, door codes, keys and card numbers with `[hidden secret]`. Ordinary things such as dates, phone numbers, prices and version numbers are left alone. If you save a note that looks like it has a password in it, Stash asks whether to mark it **Has secrets**. Nothing changes unless you say yes.

**Capture: send notes from your phone.** Stash files any `.md` or `.txt` file that lands in its inbox folder into your notebook under **Inbox**, marked "not confirmed yet":

1. Open **Capture** and click **Choose a different folder…** to pick a folder your cloud drive (Google Drive, OneDrive, Dropbox) keeps in sync on this computer.
2. On your phone, save a note as a `.txt` or `.md` file into that same folder.
3. Within about 5 minutes, or straight away with **File now**, it appears under Inbox.

Stash only reads that folder: it never changes, moves or deletes your files there. Saving a changed file again makes a new version and keeps the old one, marked replaced. A file that looks like it has a password in it is filed as **Has secrets**. Stash itself never goes online; your cloud drive does the syncing.

**Skills: teach your AI how you like things done.** A skill is a short set of steps your AI loads when it needs them, such as "how to plan my weekly shop". Three are built in and teach any AI how to use Stash. On **Skills** you can write your own, edit or remove them, and **Save the skills pack…** to a folder you choose, as `SKILL.md` files that other AI apps can read. Your AI can suggest a new skill, but it waits under **New skills — waiting for you** until you read it and click **Approve**.

**Errands.** Your AI can do common jobs in one step. Try asking it: "get me up to speed on the Kitchen", "before I change the Kitchen, what should I know?", "is the Kitchen done?" or "wrap up the Kitchen for today". Its answer starts by saying what it ran.

