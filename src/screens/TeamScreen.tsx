import { useCallback, useEffect, useMemo, useState } from "react";
import { CheckCircle2, MessageSquare, PauseCircle, PlayCircle, Undo2, Users } from "lucide-react";
import { sanitizePlainError, stashApi } from "../api/stashApi";
import type { HelperStatus, TeamMessage } from "../types";

interface Thread {
  id: string;
  messages: TeamMessage[];
  unread: number;
  waitingForYou: boolean;
}

export function TeamScreen() {
  const [helpers, setHelpers] = useState<HelperStatus[]>([]);
  const [messages, setMessages] = useState<TeamMessage[]>([]);
  const [removed, setRemoved] = useState<TeamMessage[]>([]);
  const [openThread, setOpenThread] = useState<string | null>(null);
  const [replyText, setReplyText] = useState("");
  const [newTo, setNewTo] = useState("everyone");
  const [newSubject, setNewSubject] = useState("");
  const [newBody, setNewBody] = useState("");
  const [renaming, setRenaming] = useState<string | null>(null);
  const [renameText, setRenameText] = useState("");
  const [status, setStatus] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);

  const load = useCallback(async () => {
    try {
      const [h, m, r] = await Promise.all([
        stashApi.listHelpers(),
        stashApi.listMessages(false),
        stashApi.listMessages(true),
      ]);
      setHelpers(h);
      setMessages(m);
      setRemoved(r);
    } catch (err) {
      setError(sanitizePlainError(err));
    }
  }, []);

  useEffect(() => {
    void load();
  }, [load]);

  const threads: Thread[] = useMemo(() => {
    const byId = new Map<string, TeamMessage[]>();
    for (const m of messages) {
      byId.set(m.threadId, [...(byId.get(m.threadId) ?? []), m]);
    }
    return [...byId.entries()]
      .map(([id, list]) => ({
        id,
        messages: list,
        unread: list.filter((m) => m.unreadForYou).length,
        waitingForYou: list.some((m) => m.needsReply && !m.doneAt && m.fromKind === "helper"),
      }))
      .sort((a, b) => (b.messages.at(-1)?.createdAt ?? "").localeCompare(a.messages.at(-1)?.createdAt ?? ""));
  }, [messages]);

  async function act(fn: () => Promise<unknown>, done: string) {
    setError(null);
    try {
      await fn();
      setStatus(done);
      await load();
    } catch (err) {
      setError(sanitizePlainError(err));
    }
  }

  async function openConversation(id: string) {
    setOpenThread(id === openThread ? null : id);
    setReplyText("");
    if (id !== openThread) {
      await stashApi.markThreadRead(id);
      await load();
    }
  }

  const activeHelpers = helpers.filter((h) => h.active);
  const quietHelpers = helpers.filter((h) => !h.active);

  return (
    <div className="screen-stack">
      <header className="screen-header">
        <div>
          <h1>Your AI team</h1>
          <p className="subtitle">
            See which AI helpers are working in your notebook, read what they left for you, and
            leave them messages. A helper's message is only ever a suggestion: helpers can't give
            each other orders in your name.
          </p>
        </div>
      </header>

      {status && (
        <div className="status-toast" role="status">
          <span>{status}</span>
          <button type="button" className="btn-link" onClick={() => setStatus(null)}>
            Dismiss
          </button>
        </div>
      )}
      {error && (
        <div className="app-error-banner" role="alert">
          <span>{error}</span>
          <button type="button" className="btn-link" onClick={() => setError(null)}>
            Dismiss
          </button>
        </div>
      )}

      <section className="panel-card" aria-labelledby="whos-on-heading">
        <h2 id="whos-on-heading">
          <Users size={18} aria-hidden="true" /> Who's on
        </h2>
        {helpers.length === 0 && (
          <p className="subtitle">No AI helper has connected yet. Connect one from the Connect screen.</p>
        )}
        <ul className="plain-list">
          {[...activeHelpers, ...quietHelpers].map((h) => (
            <li key={h.key} className="list-row">
              <div>
                <strong>{h.confirmed ? h.label : `A helper that ${h.label}`}</strong>
                <span className="muted">
                  {" "}
                  · {h.active ? "on now" : `last seen ${h.lastSeenText.toLowerCase()}`}
                  {h.workingOn ? ` · working on "${h.workingOn}"${h.workingProject ? ` in ${h.workingProject}` : ""}` : ""}
                  {h.muted ? " · paused (can read, can't write)" : ""}
                </span>
                {renaming === h.key && (
                  <form
                    className="inline-actions"
                    onSubmit={(e) => {
                      e.preventDefault();
                      void act(
                        () => stashApi.updateHelper(h.key, { displayName: renameText, confirmed: true }),
                        "Saved the helper's name.",
                      ).then(() => setRenaming(null));
                    }}
                  >
                    <label className="form-field">
                      <span>Name for this helper</span>
                      <input
                        className="text-input"
                        value={renameText}
                        onChange={(e) => setRenameText(e.target.value)}
                        maxLength={80}
                      />
                    </label>
                    <button type="submit" className="btn btn-primary">
                      Save name
                    </button>
                    <button type="button" className="btn btn-ghost" onClick={() => setRenaming(null)}>
                      Cancel
                    </button>
                  </form>
                )}
              </div>
              <div className="inline-actions">
                {!h.confirmed && (
                  <button
                    type="button"
                    className="btn btn-ghost"
                    onClick={() => void act(() => stashApi.updateHelper(h.key, { confirmed: true }), "Confirmed this helper's name.")}
                  >
                    That's right
                  </button>
                )}
                <button
                  type="button"
                  className="btn btn-ghost"
                  onClick={() => {
                    setRenaming(h.key);
                    setRenameText(h.displayName ?? h.reportedName);
                  }}
                >
                  Rename
                </button>
                <button
                  type="button"
                  className="btn btn-ghost"
                  onClick={() =>
                    void act(
                      () => stashApi.updateHelper(h.key, { muted: !h.muted }),
                      h.muted ? "This helper can write again." : "Paused: this helper can read but not write.",
                    )
                  }
                >
                  {h.muted ? <PlayCircle size={16} aria-hidden="true" /> : <PauseCircle size={16} aria-hidden="true" />}
                  {h.muted ? "Let it write again" : "Pause this helper"}
                </button>
              </div>
            </li>
          ))}
        </ul>
      </section>

      <section className="panel-card" aria-labelledby="board-heading">
        <h2 id="board-heading">
          <MessageSquare size={18} aria-hidden="true" /> Team board
        </h2>
        {threads.length === 0 && <p className="subtitle">No messages yet.</p>}
        <ul className="plain-list">
          {threads.map((t) => {
            const first = t.messages[0];
            const last = t.messages.at(-1)!;
            const open = openThread === t.id;
            return (
              <li key={t.id} className="list-row list-row-stack">
                <button
                  type="button"
                  className="btn-link thread-toggle"
                  aria-expanded={open}
                  onClick={() => void openConversation(t.id)}
                >
                  <strong>{first.subject}</strong>
                  <span className="muted">
                    {" "}
                    · {t.messages.length} message{t.messages.length === 1 ? "" : "s"} · last from {last.fromLabel},{" "}
                    {last.ageText.toLowerCase()}
                    {t.unread > 0 ? ` · ${t.unread} new` : ""}
                    {t.waitingForYou ? " · waiting for your reply" : ""}
                  </span>
                </button>
                {open && (
                  <div className="thread-body">
                    {t.messages.map((m) => (
                      <article key={m.id} className="thread-message" aria-label={`Message from ${m.fromLabel}`}>
                        <p className="muted">
                          From {m.fromLabel} to {m.toLabel} · {m.ageText}
                          {m.project ? ` · ${m.project}` : ""}
                          {m.doneAt ? " · done" : ""}
                        </p>
                        <p>{m.body}</p>
                        <div className="inline-actions">
                          {!m.doneAt && (
                            <button
                              type="button"
                              className="btn btn-ghost"
                              onClick={() => void act(() => stashApi.markDone(m.id), "Marked as done.")}
                            >
                              <CheckCircle2 size={16} aria-hidden="true" /> Mark done
                            </button>
                          )}
                          <button
                            type="button"
                            className="btn btn-ghost"
                            onClick={() => void act(() => stashApi.removeMessage(m.id), "Removed. You can undo this for 30 days.")}
                          >
                            Remove
                          </button>
                        </div>
                      </article>
                    ))}
                    <form
                      onSubmit={(e) => {
                        e.preventDefault();
                        void act(
                          () => stashApi.postMessage({ to: "everyone", body: replyText, replyTo: last.id }),
                          "Reply sent.",
                        ).then(() => setReplyText(""));
                      }}
                    >
                      <label className="form-field">
                        <span>Your reply</span>
                        <textarea
                          className="text-input"
                          rows={3}
                          value={replyText}
                          onChange={(e) => setReplyText(e.target.value)}
                          maxLength={4000}
                        />
                      </label>
                      <button type="submit" className="btn btn-primary" disabled={!replyText.trim()}>
                        Send reply
                      </button>
                    </form>
                  </div>
                )}
              </li>
            );
          })}
        </ul>
      </section>

      <section className="panel-card" aria-labelledby="new-message-heading">
        <h2 id="new-message-heading">Leave a message for your helpers</h2>
        <form
          className="note-edit-form"
          onSubmit={(e) => {
            e.preventDefault();
            void act(
              () => stashApi.postMessage({ to: newTo, subject: newSubject, body: newBody }),
              "Message left. Helpers see it the next time they check in.",
            ).then(() => {
              setNewSubject("");
              setNewBody("");
            });
          }}
        >
          <div className="form-grid-two">
            <label className="form-field">
              <span>For</span>
              <select className="text-input" value={newTo} onChange={(e) => setNewTo(e.target.value)}>
                <option value="everyone">Every helper</option>
                {helpers.map((h) => (
                  <option key={h.key} value={h.key}>
                    {h.confirmed ? h.label : h.reportedName}
                  </option>
                ))}
              </select>
            </label>
            <label className="form-field">
              <span>Subject</span>
              <input
                className="text-input"
                value={newSubject}
                onChange={(e) => setNewSubject(e.target.value)}
                maxLength={200}
                placeholder="For example: Fence plans"
              />
            </label>
          </div>
          <label className="form-field">
            <span>Message</span>
            <textarea
              className="text-input"
              rows={3}
              value={newBody}
              onChange={(e) => setNewBody(e.target.value)}
              maxLength={4000}
            />
          </label>
          <button type="submit" className="btn btn-primary" disabled={!newBody.trim()}>
            Leave message
          </button>
        </form>
      </section>

      {removed.length > 0 && (
        <section className="panel-card" aria-labelledby="removed-messages-heading">
          <h2 id="removed-messages-heading">Recently removed messages</h2>
          <p className="subtitle">You can bring these back for 30 days.</p>
          <ul className="plain-list">
            {removed.map((m) => (
              <li key={m.id} className="list-row">
                <span>
                  {m.subject} <span className="muted">· from {m.fromLabel}</span>
                </span>
                <button
                  type="button"
                  className="btn btn-ghost"
                  onClick={() => void act(() => stashApi.restoreMessage(m.id), "Brought back.")}
                >
                  <Undo2 size={16} aria-hidden="true" /> Undo
                </button>
              </li>
            ))}
          </ul>
        </section>
      )}
    </div>
  );
}
