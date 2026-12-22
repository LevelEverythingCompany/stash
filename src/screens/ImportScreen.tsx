import { useState, type FormEvent } from "react";
import { Check, ClipboardPaste, Pencil, Sparkles, X } from "lucide-react";
import { BRAND } from "../brand";
import { PipMascot } from "../components/PipMascot";
import { TrustBadge } from "../components/TrustBadge";
import type { ImportCommitResult, ImportPreview } from "../types";

interface ImportScreenProps {
  onPreviewImport: (rawText: string) => Promise<ImportPreview>;
  onSaveImported: (approvedTexts: string[]) => Promise<ImportCommitResult>;
  onOpenNotebook: () => void;
}

interface ReviewItem {
  id: string;
  text: string;
  keep: boolean;
  editing: boolean;
  alreadyExists: boolean;
  matchingExistingText: string | null;
}

export function ImportScreen({
  onPreviewImport,
  onSaveImported,
  onOpenNotebook,
}: ImportScreenProps) {
  const [rawPaste, setRawPaste] = useState("");
  const [busy, setBusy] = useState(false);
  const [errorMsg, setErrorMsg] = useState<string | null>(null);
  const [items, setItems] = useState<ReviewItem[] | null>(null);
  const [duplicateInPasteCount, setDuplicateInPasteCount] = useState(0);
  const [alreadyInNotebookCount, setAlreadyInNotebookCount] = useState(0);
  const [commitResult, setCommitResult] = useState<ImportCommitResult | null>(null);

  async function handleSplitSubmit(e: FormEvent) {
    e.preventDefault();
    if (!rawPaste.trim()) return;
    setBusy(true);
    setErrorMsg(null);
    setCommitResult(null);
    try {
      const preview = await onPreviewImport(rawPaste);
      if (preview.proposals.length === 0) {
        setItems([]);
        setDuplicateInPasteCount(preview.duplicateInPasteCount);
        setAlreadyInNotebookCount(0);
        return;
      }
      setDuplicateInPasteCount(preview.duplicateInPasteCount);
      setAlreadyInNotebookCount(preview.alreadyInNotebookCount);
      setItems(
        preview.proposals.map((p) => ({
          id: p.id,
          text: p.text,
          keep: p.defaultKeep,
          editing: false,
          alreadyExists: p.alreadyExists,
          matchingExistingText: p.matchingExistingText,
        })),
      );
    } catch (err) {
      setErrorMsg(err instanceof Error ? err.message : String(err));
    } finally {
      setBusy(false);
    }
  }

  async function handleSaveApproved() {
    if (!items) return;
    const kept = items
      .filter((it) => it.keep && it.text.trim().length > 0)
      .map((it) => it.text.trim());
    if (kept.length === 0) {
      setErrorMsg("Please keep at least one note before saving, or click Start over.");
      return;
    }
    setBusy(true);
    setErrorMsg(null);
    try {
      const result = await onSaveImported(kept);
      setCommitResult(result);
      setItems(null);
      setRawPaste("");
    } catch (err) {
      setErrorMsg(err instanceof Error ? err.message : String(err));
    } finally {
      setBusy(false);
    }
  }

  const keptCount = items ? items.filter((it) => it.keep && it.text.trim().length > 0).length : 0;

  return (
    <div className="screen-stack">
      <header className="screen-header">
        <div>
          <h1>Bring your memories</h1>
          <p className="subtitle">
            Don&apos;t start from an empty page. Paste your saved memories from ChatGPT (under{" "}
            <strong>Settings → Personalization → Manage memories</strong>) or any list of facts
            about yourself. Nothing is saved until you review and approve each note.
          </p>
        </div>
        <PipMascot mood={commitResult ? "proud" : "happy"} size={68} />
      </header>

      {errorMsg && (
        <div className="warning-banner" role="alert">
          <span>{errorMsg}</span>
        </div>
      )}

      {commitResult && (
        <section className="panel-card import-done-card" role="status" aria-live="polite">
          <div className="import-done-top">
            <TrustBadge label="yellow" />
            <strong>
              Saved {commitResult.saved.length}{" "}
              {commitResult.saved.length === 1 ? "memory" : "memories"} to your notebook!
            </strong>
          </div>
          <p className="muted-copy">
            Every imported note starts as yellow (<strong>I think this</strong>) with the source{" "}
            <strong>Imported</strong> so your AI knows to treat it gently until you confirm it.
            {commitResult.skippedDuplicates > 0
              ? ` Skipped ${commitResult.skippedDuplicates} duplicate ${
                  commitResult.skippedDuplicates === 1 ? "note" : "notes"
                } already in your notebook.`
              : ""}
          </p>
          <div className="inline-actions">
            <button type="button" className="btn btn-primary" onClick={onOpenNotebook}>
              View and confirm in Notebook
            </button>
            <button
              type="button"
              className="btn btn-ghost"
              onClick={() => setCommitResult(null)}
            >
              Bring in more notes
            </button>
          </div>
        </section>
      )}

      {/* Step 1: Paste box */}
      {items === null && (
        <form className="panel-card add-memory-form" onSubmit={handleSplitSubmit}>
          <h2>1. Paste your notes or memory list</h2>
          <p className="muted-small">
            Bullets, numbers, extra blank lines, or a paragraph about yourself all work — {BRAND.mascotName} will
            split them into tidy proposed notes for you to review first.
          </p>
          <label className="field-label" htmlFor="import-paste-textarea">
            Paste facts or memories to review
            <textarea
              id="import-paste-textarea"
              rows={8}
              maxLength={50000}
              required
              placeholder={
                "Example:\n• I live in Bristol with my terrier Barnaby.\n• I am allergic to kiwi fruit.\n• I prefer warm, plain-English emails."
              }
              value={rawPaste}
              onChange={(e) => setRawPaste(e.target.value)}
            />
          </label>
          <div className="inline-actions">
            <button
              type="submit"
              className="btn btn-primary"
              disabled={busy || !rawPaste.trim()}
            >
              <ClipboardPaste size={16} aria-hidden="true" />
              {busy ? "Splitting into notes..." : "Review proposed notes"}
            </button>
            {rawPaste.trim().length > 0 && (
              <button
                type="button"
                className="btn btn-ghost"
                onClick={() => {
                  setRawPaste("");
                  setErrorMsg(null);
                }}
              >
                Clear
              </button>
            )}
          </div>
        </form>
      )}

      {/* Step 2: Review list (Keep, Edit, or Skip each; nothing saved yet) */}
      {items !== null && (
        <section className="panel-card import-review-card" aria-labelledby="import-review-heading">
          <div className="import-review-header">
            <div>
              <h2 id="import-review-heading">
                2. Review proposed notes ({items.length} found — nothing saved yet)
              </h2>
              <p className="muted-small">
                Kept notes will be saved as yellow (<strong>I think this</strong>) from{" "}
                <strong>Imported</strong> until you confirm them.
                {alreadyInNotebookCount > 0
                  ? ` ${alreadyInNotebookCount} ${
                      alreadyInNotebookCount === 1 ? "note matches" : "notes match"
                    } something already in your notebook and ${
                      alreadyInNotebookCount === 1 ? "was" : "were"
                    } set to Skip automatically.`
                  : ""}
                {duplicateInPasteCount > 0
                  ? ` Combined ${duplicateInPasteCount} repeated ${
                      duplicateInPasteCount === 1 ? "line" : "lines"
                    } in what you pasted.`
                  : ""}
              </p>
            </div>
            {items.length > 0 && (
              <div className="inline-actions inline-actions-tight">
                <button
                  type="button"
                  className="btn btn-ghost btn-sm"
                  onClick={() =>
                    setItems((prev) =>
                      prev
                        ? prev.map((it) => ({
                            ...it,
                            keep: !it.alreadyExists,
                          }))
                        : prev,
                    )
                  }
                >
                  Keep all new
                </button>
                <button
                  type="button"
                  className="btn btn-ghost btn-sm"
                  onClick={() =>
                    setItems((prev) => (prev ? prev.map((it) => ({ ...it, keep: false })) : prev))
                  }
                >
                  Skip all
                </button>
              </div>
            )}
          </div>

          {items.length === 0 ? (
            <div className="empty-state">
              <p className="empty-copy">
                Pip couldn&apos;t spot any separate facts in that paste. Try pasting one fact per
                line or a short paragraph about yourself.
              </p>
              <div className="inline-actions">
                <button
                  type="button"
                  className="btn btn-secondary"
                  onClick={() => setItems(null)}
                >
                  Back to paste box
                </button>
              </div>
            </div>
          ) : (
            <>
              <ul className="memory-card-list">
                {items.map((item, idx) => (
                  <li
                    key={item.id}
                    className={`memory-card ${!item.keep ? "is-replaced" : ""}`}
                  >
                    <div className="memory-card-header">
                      <div className="inline-actions inline-actions-tight">
                        <TrustBadge label="yellow" />
                        <span className="import-source-chip">Source: Imported</span>
                        {item.alreadyExists && (
                          <span className="duplicate-chip">Already in your notebook</span>
                        )}
                      </div>
                      <span className="muted-small">
                        {item.keep ? "Will be saved" : "Skipped"}
                      </span>
                    </div>

                    {item.editing ? (
                      <div className="inline-edit">
                        <textarea
                          rows={2}
                          maxLength={2000}
                          aria-label={`Edit proposed note ${idx + 1}`}
                          value={item.text}
                          onChange={(e) => {
                            const val = e.target.value;
                            setItems((prev) =>
                              prev
                                ? prev.map((it) => (it.id === item.id ? { ...it, text: val } : it))
                                : prev,
                            );
                          }}
                        />
                        <div className="inline-actions">
                          <button
                            type="button"
                            className="btn btn-primary btn-sm"
                            onClick={() =>
                              setItems((prev) =>
                                prev
                                  ? prev.map((it) =>
                                      it.id === item.id
                                        ? { ...it, editing: false, keep: it.text.trim().length > 0 }
                                        : it,
                                    )
                                  : prev,
                              )
                            }
                          >
                            Done editing
                          </button>
                        </div>
                      </div>
                    ) : (
                      <p className={`memory-card-text ${!item.keep ? "struck" : ""}`}>
                        {item.text}
                      </p>
                    )}

                    <div className="memory-card-actions">
                      <button
                        type="button"
                        aria-pressed={item.keep}
                        className={`btn btn-sm ${item.keep ? "btn-confirm" : "btn-ghost"}`}
                        onClick={() =>
                          setItems((prev) =>
                            prev
                              ? prev.map((it) => (it.id === item.id ? { ...it, keep: true } : it))
                              : prev,
                          )
                        }
                      >
                        <Check size={14} aria-hidden="true" />
                        Keep<span className="sr-only"> note {idx + 1}</span>
                      </button>

                      <button
                        type="button"
                        className="btn btn-ghost btn-sm"
                        onClick={() =>
                          setItems((prev) =>
                            prev
                              ? prev.map((it) =>
                                  it.id === item.id ? { ...it, editing: !it.editing } : it,
                                )
                              : prev,
                          )
                        }
                      >
                        <Pencil size={14} aria-hidden="true" />
                        Edit<span className="sr-only"> note {idx + 1}</span>
                      </button>

                      <button
                        type="button"
                        aria-pressed={!item.keep}
                        className={`btn btn-sm ${!item.keep ? "btn-secondary" : "btn-ghost"}`}
                        onClick={() =>
                          setItems((prev) =>
                            prev
                              ? prev.map((it) =>
                                  it.id === item.id ? { ...it, keep: false, editing: false } : it,
                                )
                              : prev,
                          )
                        }
                      >
                        <X size={14} aria-hidden="true" />
                        Skip<span className="sr-only"> note {idx + 1}</span>
                      </button>
                    </div>
                  </li>
                ))}
              </ul>

              <div className="import-review-footer">
                <button
                  type="button"
                  className="btn btn-primary"
                  disabled={busy || keptCount === 0}
                  onClick={handleSaveApproved}
                >
                  <Sparkles size={16} aria-hidden="true" />
                  {busy
                    ? "Saving..."
                    : `Save ${keptCount} ${keptCount === 1 ? "memory" : "memories"} to notebook`}
                </button>
                <button
                  type="button"
                  className="btn btn-ghost"
                  disabled={busy}
                  onClick={() => {
                    setItems(null);
                    setErrorMsg(null);
                  }}
                >
                  Back to paste box
                </button>
              </div>
            </>
          )}
        </section>
      )}
    </div>
  );
}
