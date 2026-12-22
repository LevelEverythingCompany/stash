import { useCallback, useEffect, useState } from "react";
import { BadgeCheck, Ban, Undo2 } from "lucide-react";
import { sanitizePlainError, stashApi } from "../api/stashApi";
import type { Claim, DoNot } from "../types";

export function ProofScreen() {
  const [claims, setClaims] = useState<Claim[]>([]);
  const [removedClaims, setRemovedClaims] = useState<Claim[]>([]);
  const [doNots, setDoNots] = useState<DoNot[]>([]);
  const [removedDoNots, setRemovedDoNots] = useState<DoNot[]>([]);
  const [claimText, setClaimText] = useState("");
  const [claimProject, setClaimProject] = useState("");
  const [ruleProject, setRuleProject] = useState("");
  const [ruleText, setRuleText] = useState("");
  const [ruleReason, setRuleReason] = useState("");
  const [status, setStatus] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);

  const load = useCallback(async () => {
    try {
      const [c, rc, d, rd] = await Promise.all([
        stashApi.listClaims(false),
        stashApi.listClaims(true),
        stashApi.listDoNots(false),
        stashApi.listDoNots(true),
      ]);
      setClaims(c);
      setRemovedClaims(rc);
      setDoNots(d);
      setRemovedDoNots(rd);
    } catch (err) {
      setError(sanitizePlainError(err));
    }
  }, []);

  useEffect(() => {
    void load();
  }, [load]);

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

  const waiting = claims.filter((c) => c.pendingStatus);
  const proposals = doNots.filter((d) => d.status === "proposed");
  const groups: Array<{ title: string; list: Claim[] }> = [
    { title: "Needs proof", list: claims.filter((c) => c.status === "needs_proof" && !c.pendingStatus) },
    { title: "Proven", list: claims.filter((c) => c.status === "proven") },
    { title: "Disproved", list: claims.filter((c) => c.status === "disproved") },
  ];

  return (
    <div className="screen-stack">
      <header className="screen-header">
        <div>
          <h1>Proof board</h1>
          <p className="subtitle">
            Things your AI helpers believe, and whether anyone has checked them. Only you can mark a
            claim proven or wrong, and only you can turn a suggested rule into a real one.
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

      {(waiting.length > 0 || proposals.length > 0) && (
        <section className="panel-card" aria-labelledby="waiting-heading">
          <h2 id="waiting-heading">Waiting for you</h2>
          <ul className="plain-list">
            {waiting.map((c) => (
              <li key={c.id} className="list-row list-row-stack">
                <p>
                  <strong>"{c.text}"</strong>
                </p>
                <p className="muted">
                  {c.pendingByLabel ?? "A helper"} says this is{" "}
                  {c.pendingStatus === "proven" ? "true" : "wrong"}.
                  {c.pendingEvidence ? ` Their evidence: "${c.pendingEvidence}"` : " No evidence was given."}
                </p>
                <div className="inline-actions">
                  <button
                    type="button"
                    className="btn btn-primary"
                    onClick={() =>
                      void act(
                        () => stashApi.resolveVerdict(c.id, true),
                        c.pendingStatus === "proven" ? "Marked as proven." : "Marked as wrong.",
                      )
                    }
                  >
                    {c.pendingStatus === "proven" ? "Yes, it's proven" : "Yes, it's wrong"}
                  </button>
                  <button
                    type="button"
                    className="btn btn-ghost"
                    onClick={() => void act(() => stashApi.resolveVerdict(c.id, false), "Kept as needs proof.")}
                  >
                    Not convinced
                  </button>
                </div>
              </li>
            ))}
            {proposals.map((d) => (
              <li key={d.id} className="list-row list-row-stack">
                <p>
                  <strong>Suggested rule for {d.project}:</strong> {d.rule}
                </p>
                <p className="muted">
                  Suggested by {d.proposedByLabel}
                  {d.reason ? `. Why: ${d.reason}` : ""}
                </p>
                <div className="inline-actions">
                  <button
                    type="button"
                    className="btn btn-primary"
                    onClick={() => void act(() => stashApi.decideDoNot(d.id, true), "Rule added. Helpers will see it before changing this project.")}
                  >
                    Make it a rule
                  </button>
                  <button
                    type="button"
                    className="btn btn-ghost"
                    onClick={() => void act(() => stashApi.decideDoNot(d.id, false), "Turned down.")}
                  >
                    No thanks
                  </button>
                </div>
              </li>
            ))}
          </ul>
        </section>
      )}

      <section className="panel-card" aria-labelledby="claims-heading">
        <h2 id="claims-heading">
          <BadgeCheck size={18} aria-hidden="true" /> Claims
        </h2>
        {claims.length === 0 && <p className="subtitle">Nothing on the proof board yet.</p>}
        {groups
          .filter((g) => g.list.length > 0)
          .map((g) => (
            <div key={g.title}>
              <h3>{g.title}</h3>
              <ul className="plain-list">
                {g.list.map((c) => (
                  <li key={c.id} className="list-row">
                    <div>
                      <span>"{c.text}"</span>
                      <span className="muted">
                        {c.project ? ` · ${c.project}` : ""} · added by {c.createdByLabel}
                        {c.evidence ? ` · evidence: ${c.evidence}` : ""}
                      </span>
                    </div>
                    <div className="inline-actions">
                      {c.status !== "proven" && (
                        <button type="button" className="btn btn-ghost" onClick={() => void act(() => stashApi.setClaimStatus(c.id, "proven"), "Marked as proven.")}>
                          It's true
                        </button>
                      )}
                      {c.status !== "disproved" && (
                        <button type="button" className="btn btn-ghost" onClick={() => void act(() => stashApi.setClaimStatus(c.id, "disproved"), "Marked as wrong.")}>
                          It's wrong
                        </button>
                      )}
                      <button type="button" className="btn btn-ghost" onClick={() => void act(() => stashApi.removeClaim(c.id), "Removed. You can undo this for 30 days.")}>
                        Remove
                      </button>
                    </div>
                  </li>
                ))}
              </ul>
            </div>
          ))}
        <form
          className="note-edit-form"
          onSubmit={(e) => {
            e.preventDefault();
            void act(() => stashApi.addClaim(claimText, claimProject), "Added to the proof board.").then(() => setClaimText(""));
          }}
        >
          <div className="form-grid-two">
            <label className="form-field">
              <span>Something to check</span>
              <input className="text-input" value={claimText} onChange={(e) => setClaimText(e.target.value)} maxLength={500} placeholder="For example: The backup runs every night" />
            </label>
            <label className="form-field">
              <span>Project (optional)</span>
              <input className="text-input" value={claimProject} onChange={(e) => setClaimProject(e.target.value)} maxLength={200} />
            </label>
          </div>
          <button type="submit" className="btn btn-primary" disabled={!claimText.trim()}>
            Add claim
          </button>
        </form>
      </section>

      <section className="panel-card" aria-labelledby="donots-heading">
        <h2 id="donots-heading">
          <Ban size={18} aria-hidden="true" /> Do-nots
        </h2>
        <p className="subtitle">Rules your helpers are shown before they change a project.</p>
        <ul className="plain-list">
          {doNots
            .filter((d) => d.status === "active")
            .map((d) => (
              <li key={d.id} className="list-row">
                <span>
                  <strong>{d.project}:</strong> {d.rule}
                  {d.reason ? <span className="muted"> · why: {d.reason}</span> : null}
                </span>
                <button type="button" className="btn btn-ghost" onClick={() => void act(() => stashApi.removeDoNot(d.id), "Removed. You can undo this for 30 days.")}>
                  Remove
                </button>
              </li>
            ))}
        </ul>
        <form
          className="note-edit-form"
          onSubmit={(e) => {
            e.preventDefault();
            void act(() => stashApi.addDoNot(ruleProject, ruleText, ruleReason), "Rule added.").then(() => {
              setRuleText("");
              setRuleReason("");
            });
          }}
        >
          <div className="form-grid-two">
            <label className="form-field">
              <span>Project</span>
              <input className="text-input" value={ruleProject} onChange={(e) => setRuleProject(e.target.value)} maxLength={200} />
            </label>
            <label className="form-field">
              <span>Rule</span>
              <input className="text-input" value={ruleText} onChange={(e) => setRuleText(e.target.value)} maxLength={500} placeholder="For example: Never paint when frost is forecast" />
            </label>
          </div>
          <label className="form-field">
            <span>Why (optional)</span>
            <input className="text-input" value={ruleReason} onChange={(e) => setRuleReason(e.target.value)} maxLength={500} />
          </label>
          <button type="submit" className="btn btn-primary" disabled={!ruleProject.trim() || !ruleText.trim()}>
            Add rule
          </button>
        </form>
      </section>

      {(removedClaims.length > 0 || removedDoNots.length > 0) && (
        <section className="panel-card" aria-labelledby="removed-proof-heading">
          <h2 id="removed-proof-heading">Recently removed</h2>
          <p className="subtitle">You can bring these back for 30 days.</p>
          <ul className="plain-list">
            {removedClaims.map((c) => (
              <li key={c.id} className="list-row">
                <span>"{c.text}"</span>
                <button type="button" className="btn btn-ghost" onClick={() => void act(() => stashApi.restoreClaim(c.id), "Brought back.")}>
                  <Undo2 size={16} aria-hidden="true" /> Undo
                </button>
              </li>
            ))}
            {removedDoNots.map((d) => (
              <li key={d.id} className="list-row">
                <span>{d.rule}</span>
                <button type="button" className="btn btn-ghost" onClick={() => void act(() => stashApi.restoreDoNot(d.id), "Brought back.")}>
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
