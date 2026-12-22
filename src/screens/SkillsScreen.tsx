import { useCallback, useEffect, useState } from "react";
import { BookOpen, Download, Plus } from "lucide-react";
import { sanitizePlainError, stashApi } from "../api/stashApi";
import type { SkillDocument, SkillSummary } from "../types";

interface Draft {
  name: string;
  description: string;
  instructions: string;
  isNew: boolean;
}

export function SkillsScreen() {
  const [skills, setSkills] = useState<SkillSummary[]>([]);
  const [open, setOpen] = useState<SkillDocument | null>(null);
  const [draft, setDraft] = useState<Draft | null>(null);
  const [notice, setNotice] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);

  const load = useCallback(async () => {
    try {
      setSkills(await stashApi.listSkills());
    } catch (err) {
      setError(sanitizePlainError(err));
    }
  }, []);

  useEffect(() => {
    void load();
  }, [load]);

  async function run(fn: () => Promise<void>) {
    setBusy(true);
    setError(null);
    try {
      await fn();
      await load();
    } catch (err) {
      setError(sanitizePlainError(err));
    } finally {
      setBusy(false);
    }
  }

  const waiting = skills.filter((s) => s.status === "proposed");
  const active = skills.filter((s) => s.status === "active");

  return (
    <div className="screen-stack">
      <header className="screen-header">
        <div>
          <h1>Skills — teach your AI how you like things done</h1>
          <p className="subtitle">
            A skill is a short set of steps your AI can load when it needs them, like "how to plan my
            weekly shop". The built-in ones teach any AI how to use Stash. Your AI can suggest new
            skills, but they wait here until you approve them.
          </p>
        </div>
        <div className="button-row">
          <button
            type="button"
            className="btn"
            disabled={busy}
            onClick={() =>
              void run(async () => {
                const files = await stashApi.exportSkillsPack();
                if (files) setNotice(`Saved ${files.length} skill${files.length === 1 ? "" : "s"} as SKILL.md files.`);
              })
            }
          >
            <Download size={16} aria-hidden="true" /> Save the skills pack…
          </button>
          <button
            type="button"
            className="btn btn-primary"
            onClick={() => {
              setOpen(null);
              setDraft({ name: "", description: "", instructions: "", isNew: true });
            }}
          >
            <Plus size={16} aria-hidden="true" /> New skill
          </button>
        </div>
      </header>

      {error && (
        <div className="app-error-banner" role="alert">
          <span>{error}</span>
          <button type="button" className="btn-link" onClick={() => setError(null)}>
            Dismiss
          </button>
        </div>
      )}
      {notice && (
        <div className="info-banner" role="status">
          <span>{notice}</span>
          <button type="button" className="btn-link" onClick={() => setNotice(null)}>
            OK
          </button>
        </div>
      )}

      {waiting.length > 0 && (
        <section className="panel-card" aria-labelledby="skills-waiting-heading">
          <h2 id="skills-waiting-heading">New skills — waiting for you</h2>
          <p className="subtitle">Read the steps first. Nothing here is used by any AI until you approve it.</p>
          <ul className="plain-list">
            {waiting.map((s) => (
              <li key={s.name} className="list-row">
                <div>
                  <strong>{s.name}</strong>
                  <div className="subtitle">
                    {s.description}
                    {s.proposedBy === "added-notebook-file"
                      ? " (from a notebook file you added)"
                      : s.proposedBy
                        ? ` (suggested by a helper that says it is ${s.proposedBy})`
                        : ""}
                  </div>
                </div>
                <div className="button-row">
                  <button type="button" className="btn" disabled={busy} onClick={() => void run(async () => setOpen(await stashApi.getSkill(s.name)))}>
                    Read the steps
                  </button>
                  <button type="button" className="btn btn-primary" disabled={busy} onClick={() => void run(async () => { await stashApi.approveSkill(s.name); setOpen(null); })}>
                    Approve
                  </button>
                  <button type="button" className="btn-link" disabled={busy} onClick={() => void run(async () => { await stashApi.deleteSkill(s.name); setOpen(null); })}>
                    Turn down
                  </button>
                </div>
              </li>
            ))}
          </ul>
        </section>
      )}

      <section className="panel-card" aria-labelledby="skills-active-heading">
        <h2 id="skills-active-heading">
          <BookOpen size={18} aria-hidden="true" /> Skills your AI can use
        </h2>
        <ul className="plain-list">
          {active.map((s) => (
            <li key={s.name} className="list-row">
              <div>
                <strong>{s.name}</strong> <span className="subtitle">({s.plainLabel})</span>
                <div className="subtitle">{s.description}</div>
              </div>
              <div className="button-row">
                <button type="button" className="btn" disabled={busy} onClick={() => void run(async () => { setDraft(null); setOpen(await stashApi.getSkill(s.name)); })}>
                  Read
                </button>
                {s.source !== "built-in" && (
                  <>
                    <button
                      type="button"
                      className="btn"
                      disabled={busy}
                      onClick={() =>
                        void run(async () => {
                          const doc = await stashApi.getSkill(s.name);
                          setOpen(null);
                          setDraft({ name: doc.summary.name, description: doc.summary.description, instructions: doc.instructions, isNew: false });
                        })
                      }
                    >
                      Edit
                    </button>
                    <button type="button" className="btn-link" disabled={busy} onClick={() => void run(() => stashApi.deleteSkill(s.name))}>
                      Remove
                    </button>
                  </>
                )}
              </div>
            </li>
          ))}
        </ul>
      </section>

      {open && (
        <section className="panel-card" aria-labelledby="skill-open-heading">
          <h2 id="skill-open-heading">
            {open.summary.name} <span className="subtitle">({open.summary.plainLabel})</span>
          </h2>
          <p className="subtitle">{open.summary.description}</p>
          <pre className="skill-instructions">{open.instructions}</pre>
          <button type="button" className="btn-link" onClick={() => setOpen(null)}>
            Close
          </button>
        </section>
      )}

      {draft && (
        <section className="panel-card" aria-labelledby="skill-edit-heading">
          <h2 id="skill-edit-heading">{draft.isNew ? "New skill" : `Edit ${draft.name}`}</h2>
          <label className="field-label">
            <span>Name (letters, numbers and dashes)</span>
            <input
              value={draft.name}
              disabled={!draft.isNew}
              maxLength={64}
              placeholder="weekly-shop"
              onChange={(e) => setDraft({ ...draft, name: e.target.value })}
            />
          </label>
          <label className="field-label">
            <span>When should your AI use it? (one line)</span>
            <input
              value={draft.description}
              maxLength={300}
              placeholder="Plan the weekly food shop from the pantry note."
              onChange={(e) => setDraft({ ...draft, description: e.target.value })}
            />
          </label>
          <label className="field-label">
            <span>The steps</span>
            <textarea
              rows={8}
              value={draft.instructions}
              maxLength={20000}
              onChange={(e) => setDraft({ ...draft, instructions: e.target.value })}
            />
          </label>
          <div className="button-row">
            <button
              type="button"
              className="btn btn-primary"
              disabled={busy}
              onClick={() =>
                void run(async () => {
                  await stashApi.saveSkill(draft.name, draft.description, draft.instructions);
                  setDraft(null);
                })
              }
            >
              Save skill
            </button>
            <button type="button" className="btn-link" onClick={() => setDraft(null)}>
              Cancel
            </button>
          </div>
        </section>
      )}
    </div>
  );
}
