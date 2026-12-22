# Your AI team: design (round 6)

This is how several AI apps share one notebook as a team, and how Stash tracks what is **proven** rather than only claimed. Everything here lives behind **More**: a beginner who never turns it on sees the same simple app as before.

## The five team rules

| Rule | What it means | How it is enforced |
|---|---|---|
| **A. Helpers, never bosses** | A message from one AI to another is a suggestion, not the user's instruction. | Every tool result that shows a helper's message starts with a line saying who wrote it, that it is *not* from the user, and to check with the user before changing or deleting anything. Only messages written in the app are shown as "From the user". |
| **B. Names are self-reported** | An AI says who it is; the user decides whether to believe it. | A helper's name comes from the MCP `clientInfo.name` it sends at start-up. Until the user confirms it in the app, it is shown as "says it is …". The user can rename, confirm or mute it. |
| **C. No green tick without the user** | No AI can mark something proven, or approve a rule, on its own. | `prove_claim`, `disprove_claim` and `propose_do_not` only store a *pending* verdict, shown as "an AI says … waiting for you". Only the app's Confirm button changes the real status. The same goes for trust on notes (Claude commit 7490a0e). |
| **D. No runaway loops** | Two AIs can't flood the notebook or argue forever. | Per-helper rate limits on every write (10 posts, 10 claims, 5 do-not proposals a minute). A thread pauses after 6 helper messages in a row with no user message, and tells the helper to wait for the user. A muted helper can read but not write. |
| **E. Everything is visible and undoable** | The user can always see who wrote what, and take it back. | Every message, claim and proposal stores the helper and time. Removing one hides it for 30 days (Undo), after which it is purged. |

## Who's on

- A **helper** is one AI app connected through `stash-mcp`. Its key is a cleaned-up version of the name it reports (letters, digits and dashes, at most 40 characters). If it reports no name, it is "unnamed-helper".
- Every tool call updates the helper's **last seen** time. `who_is_on()` lists helpers seen in the last 30 minutes.
- `i_am_working_on(project, what)` sets a helper's status. A status older than 2 hours is treated as cleared.

## The team board

- A **message** has a sender (the user or a helper), a recipient (a helper's key, `everyone` or `you`), a subject, a body, an optional project, a needs-reply flag, and a thread. A reply joins its parent's thread.
- `inbox()` shows the calling helper the messages addressed to it or to `everyone` that it hasn't read yet (not its own), oldest first, and marks them read for that helper only.
- `mark_done(id)` closes a message that needed a reply.
- The app shows threads, unread counts and needs-reply flags, and has a compose box for the user.

## Handoffs

The existing `handoff_note` tool is unchanged. `draft_handoff(project)` builds a draft from the notebook: notes changed since the last handoff for that project, open tasks, decision sections, the project's next step, claims still waiting for proof, and messages still needing a reply. The AI then saves it with `handoff_note`. `resume_project` now also shows the newest handoff for the project, with who wrote it and when.

## The proof board

- A **claim** is a short statement, optionally tied to a project or note. Its status is **needs proof**, **proven** or **disproved**, with evidence, who decided and when.
- An AI's verdict is stored as **pending** (rule C). The user confirms or rejects it in the app.
- When `ask` quotes a passage that contains a claim, the tool result shows the claim's status beside the quote. A user-confirmed disproved claim is flagged loudly.

## Fact checks (local only)

`check_facts(project | note_path)` reads only the notebook. It never goes online, never runs a program, and never opens a file outside the notebook. It finds:

1. dates that have passed next to a forward-looking word (expires, due, renews, deadline, booked, until…);
2. relative times ("next week", "tomorrow") in notes not updated for more than 14 days;
3. local file or folder paths mentioned in a note that no longer exist (existence check only; network paths such as `\\server\share` are skipped, never touched);
4. links to notes that were forgotten or replaced;
5. claims still waiting for proof, or for the user's confirmation, after 30 days.

`notes_needing_review()` ranks notes by findings, plus unconfirmed notes older than 60 days. The user can mark a finding as fine, and it won't come back.

## Watch out and why did we

- **Do-nots** are project rules. The user adds them in the app; an AI can only propose one (rule C).
- `watch_out(project)` lists the project's active do-nots, its logged mistakes, and its disproved claims, in one small answer.
- `why_did_we(question)` searches note sections headed Decision, Why, Decided or Reason, and handoffs. It quotes the best matches with their dates, oldest first, and says that the newest is the one most likely to still apply. A decision in a replaced note is marked as replaced.

## Storage

New SQLite tables: `helpers`, `team_messages`, `team_message_reads`, `claims`, `do_nots`, `fact_check_dismissals`. They are created on start-up like the other tables. They are covered by the daily backups (whole-database copies) and cleared by Delete everything.
