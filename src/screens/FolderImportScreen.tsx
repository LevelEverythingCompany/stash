import { useEffect, useState } from "react";
import { CheckCircle2, FolderInput, ShieldCheck, XCircle } from "lucide-react";
import { sanitizePlainError, stashApi } from "../api/stashApi";
import type { FolderImportPreview, FolderImportProgress } from "../types";

interface FolderImportScreenProps {
  onOpenNotesScreen: () => void;
  onImportCompleted?: () => Promise<void>;
}

export function FolderImportScreen({
  onOpenNotesScreen,
  onImportCompleted,
}: FolderImportScreenProps) {
  const [preview, setPreview] = useState<FolderImportPreview | null>(null);
  const [progress, setProgress] = useState<FolderImportProgress | null>(null);
  const [picking, setPicking] = useState(false);
  const [errorMessage, setErrorMessage] = useState<string | null>(null);

  useEffect(() => {
    if (!progress || !progress.running) {
      return;
    }
    const timer = window.setInterval(() => {
      void (async () => {
        try {
          const next = await stashApi.getNotesFolderImportProgress();
          setProgress(next);
          if (!next.running && next.finished) {
            await onImportCompleted?.();
          }
        } catch (err) {
          setErrorMessage(sanitizePlainError(err));
        }
      })();
    }, 180);
    return () => window.clearInterval(timer);
  }, [progress, onImportCompleted]);

  async function handleChooseFolder() {
    setPicking(true);
    setErrorMessage(null);
    setProgress(null);
    try {
      const picked = await stashApi.pickNotesFolderDialog();
      if (picked) {
        setPreview(picked);
      }
    } catch (err) {
      setErrorMessage(sanitizePlainError(err));
    } finally {
      setPicking(false);
    }
  }

  async function handleStartCopy() {
    setErrorMessage(null);
    try {
      const started = await stashApi.startNotesFolderImport();
      setProgress(started);
      if (started.finished) {
        await onImportCompleted?.();
      }
    } catch (err) {
      setErrorMessage(sanitizePlainError(err));
    }
  }

  async function handleCancel() {
    try {
      await stashApi.cancelNotesFolderImport();
      if (!progress?.running) {
        setPreview(null);
        setProgress(null);
      }
    } catch (err) {
      setErrorMessage(sanitizePlainError(err));
    }
  }

  const pct =
    progress && progress.total > 0
      ? Math.min(100, Math.round((progress.processed / progress.total) * 100))
      : progress?.finished
        ? 100
        : 0;

  return (
    <div className="screen-stack">
      <header className="screen-header">
        <div>
          <h1>Bring a notes folder</h1>
          <p className="subtitle">
            Have an existing folder of Markdown or text notes (such as an Obsidian folder)? Choose
            it to preview what is inside, then copy your notes safely into your library.
          </p>
        </div>
      </header>

      {errorMessage && (
        <div className="app-error-banner" role="alert">
          <span>{errorMessage}</span>
          <button type="button" className="btn-link" onClick={() => setErrorMessage(null)}>
            Dismiss
          </button>
        </div>
      )}

      <section className="panel-card" aria-labelledby="folder-import-promise-heading">
        <div className="project-highlight-label">
          <ShieldCheck size={18} aria-hidden="true" />
          <h2 id="folder-import-promise-heading" style={{ margin: 0 }}>
            Your original folder stays 100% untouched
          </h2>
        </div>
        <p className="muted-copy">
          We only <strong>copy</strong> your <code>.md</code> and <code>.txt</code> notes into your
          notebook — we never edit, move, or delete anything in the folder you pick. Imported notes
          keep their folder structure, convert <code>[[wiki links]]</code> cleanly, and start as{" "}
          <strong>Needs check (yellow)</strong> until you confirm them.
        </p>

        <div className="inline-actions">
          <button
            type="button"
            className="btn btn-primary"
            disabled={picking || Boolean(progress?.running)}
            onClick={() => void handleChooseFolder()}
          >
            <FolderInput size={16} aria-hidden="true" />
            Choose a notes folder to preview
          </button>
        </div>
      </section>

      {preview && (
        <section className="panel-card" aria-labelledby="folder-preview-heading">
          <h2 id="folder-preview-heading">Preview: {preview.folderName}</h2>
          <div className="project-highlights-grid">
            <div className="project-highlight-box accent-box">
              <strong>Notes ready to copy</strong>
              <p>
                <strong>{preview.noteCount.toLocaleString()}</strong>{" "}
                {preview.noteCount === 1 ? "note" : "notes"} across{" "}
                <strong>{preview.subfolderCount.toLocaleString()}</strong>{" "}
                {preview.subfolderCount === 1 ? "subfolder" : "subfolders"} ({preview.totalSizeLabel})
              </p>
            </div>

            <div className="project-highlight-box">
              <strong>Files that will be skipped</strong>
              <p>
                <strong>{preview.skippedTotal.toLocaleString()}</strong>{" "}
                {preview.skippedTotal === 1 ? "item" : "items"} skipped safely
              </p>
            </div>
          </div>

          {preview.skippedTotal > 0 && (
            <div className="project-section-block">
              <h3>Why items are skipped</h3>
              <ul className="md-preview-list">
                {preview.skippedHiddenOrSystem > 0 && (
                  <li>
                    {preview.skippedHiddenOrSystem} hidden or app-settings items (such as{" "}
                    <code>.obsidian</code>)
                  </li>
                )}
                {preview.skippedOtherFormats > 0 && (
                  <li>
                    {preview.skippedOtherFormats} non-note files (images or other formats; only{" "}
                    <code>.md</code> and <code>.txt</code> notes are copied)
                  </li>
                )}
                {preview.skippedShortcutsOrLinks > 0 && (
                  <li>
                    {preview.skippedShortcutsOrLinks} shortcuts or linked folders (never followed
                    outside your chosen folder)
                  </li>
                )}
                {preview.skippedOversizedOrBinary > 0 && (
                  <li>
                    {preview.skippedOversizedOrBinary} binary or oversized files (over 500,000
                    characters)
                  </li>
                )}
              </ul>

              {preview.skippedExamples.length > 0 && (
                <details style={{ marginTop: "10px" }}>
                  <summary className="muted-small" style={{ cursor: "pointer" }}>
                    See examples of skipped files ({preview.skippedExamples.length})
                  </summary>
                  <ul className="md-preview-list" style={{ marginTop: "8px" }}>
                    {preview.skippedExamples.slice(0, 12).map((ex, idx) => (
                      <li key={`${ex.relativeName}-${idx}`} className="muted-small">
                        <strong>{ex.relativeName}</strong> — {ex.reason}
                      </li>
                    ))}
                  </ul>
                </details>
              )}
            </div>
          )}

          {!progress && (
            <div className="inline-actions" style={{ marginTop: "16px" }}>
              <button
                type="button"
                className="btn btn-primary"
                disabled={preview.noteCount === 0}
                onClick={() => void handleStartCopy()}
              >
                Copy {preview.noteCount.toLocaleString()}{" "}
                {preview.noteCount === 1 ? "note" : "notes"} into my library
              </button>
              <button
                type="button"
                className="btn btn-ghost"
                onClick={() => void handleCancel()}
              >
                Cancel
              </button>
            </div>
          )}
        </section>
      )}

      {progress && (
        <section className="panel-card" aria-labelledby="folder-progress-heading">
          <h2 id="folder-progress-heading">
            {progress.running
              ? "Copying notes into your library..."
              : progress.cancelled
                ? "Import stopped"
                : "Notes copied into your library"}
          </h2>

          <div
            className="import-progress-track"
            role="progressbar"
            aria-label="Notes folder import progress"
            aria-valuemin={0}
            aria-valuemax={100}
            aria-valuenow={pct}
          >
            <div className="import-progress-fill" style={{ width: `${pct}%` }} />
          </div>

          <p className="muted-copy" style={{ marginTop: "10px" }}>
            Copied <strong>{progress.copiedNotes.toLocaleString()}</strong>
            {progress.total > 0 ? ` of ${progress.total.toLocaleString()}` : ""} notes ({pct}%) ·{" "}
            {progress.currentLabel}
          </p>

          {progress.errorMessage && (
            <p className="app-error-banner" role="alert">
              {progress.errorMessage}
            </p>
          )}

          <div className="inline-actions">
            {progress.running ? (
              <button
                type="button"
                className="btn btn-danger-outline"
                onClick={() => void handleCancel()}
              >
                <XCircle size={16} aria-hidden="true" />
                Cancel import
              </button>
            ) : (
              <>
                <button type="button" className="btn btn-primary" onClick={onOpenNotesScreen}>
                  <CheckCircle2 size={16} aria-hidden="true" />
                  Open my imported notes
                </button>
                <button
                  type="button"
                  className="btn btn-ghost"
                  onClick={() => {
                    setPreview(null);
                    setProgress(null);
                  }}
                >
                  Bring another folder
                </button>
              </>
            )}
          </div>
        </section>
      )}
    </div>
  );
}
