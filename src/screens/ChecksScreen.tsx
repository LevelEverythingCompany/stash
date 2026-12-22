import { useCallback, useEffect, useState } from "react";
import { CalendarClock, RefreshCw } from "lucide-react";
import { sanitizePlainError, stashApi } from "../api/stashApi";
import type { FactFinding, ReviewItem } from "../types";

interface ChecksScreenProps {
  onOpenNote: (notePath: string) => void;
}

export function ChecksScreen({ onOpenNote }: ChecksScreenProps) {
  const [findings, setFindings] = useState<FactFinding[]>([]);
  const [review, setReview] = useState<ReviewItem[]>([]);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);

  const load = useCallback(async () => {
    setLoading(true);
    try {
      const [f, r] = await Promise.all([stashApi.runChecks(), stashApi.listNotesNeedingReview()]);
      setFindings(f);
      setReview(r);
    } catch (err) {
      setError(sanitizePlainError(err));
    } finally {
      setLoading(false);
    }
  }, []);

  useEffect(() => {
    void load();
  }, [load]);

  async function dismiss(key: string) {
    try {
      await stashApi.dismissFinding(key);
      await load();
    } catch (err) {
      setError(sanitizePlainError(err));
    }
  }

  return (
    <div className="screen-stack">
      <header className="screen-header">
        <div>
          <h1>Checks — what might be out of date</h1>
          <p className="subtitle">
            Pip looks through your notes for dates that have passed, "next week" in notes you
            haven't touched for a while, files on this computer that have moved, and links to notes
            you replaced. Everything is checked on this computer; nothing is looked up online.
          </p>
        </div>
        <button type="button" className="btn btn-primary" onClick={() => void load()}>
          <RefreshCw size={16} aria-hidden="true" /> Check again
        </button>
      </header>

      {error && (
        <div className="app-error-banner" role="alert">
          <span>{error}</span>
          <button type="button" className="btn-link" onClick={() => setError(null)}>
            Dismiss
          </button>
        </div>
      )}

      <section className="panel-card" aria-labelledby="findings-heading">
        <h2 id="findings-heading">
          <CalendarClock size={18} aria-hidden="true" /> Might be out of date
        </h2>
        {loading && <p className="subtitle">Checking…</p>}
        {!loading && findings.length === 0 && <p className="subtitle">Nothing looks out of date. Nice.</p>}
        <ul className="plain-list">
          {findings.map((f) => (
            <li key={f.key} className="list-row">
              <div>
                <strong>
                  {f.noteTitle}
                  {f.section ? ` — ${f.section}` : ""}
                </strong>
                <p className="muted">{f.detail}</p>
              </div>
              <div className="inline-actions">
                {f.notePath && (
                  <button type="button" className="btn btn-ghost" onClick={() => onOpenNote(f.notePath!)}>
                    Open note
                  </button>
                )}
                <button type="button" className="btn btn-ghost" onClick={() => void dismiss(f.key)}>
                  It's fine
                </button>
              </div>
            </li>
          ))}
        </ul>
      </section>

      {review.length > 0 && (
        <section className="panel-card" aria-labelledby="review-heading">
          <h2 id="review-heading">Notes worth a look</h2>
          <ul className="plain-list">
            {review.map((r) => (
              <li key={r.notePath} className="list-row">
                <span>
                  <strong>{r.noteTitle}</strong> <span className="muted">· {r.reason}</span>
                </span>
                <button type="button" className="btn btn-ghost" onClick={() => onOpenNote(r.notePath)}>
                  Open note
                </button>
              </li>
            ))}
          </ul>
        </section>
      )}
    </div>
  );
}
