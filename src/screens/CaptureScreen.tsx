import { useCallback, useEffect, useState } from "react";
import { FolderOpen, Inbox, RefreshCw } from "lucide-react";
import { sanitizePlainError, stashApi } from "../api/stashApi";
import type { CaptureReport, CaptureSettings } from "../types";

function reportLine(r: CaptureReport): string {
  const parts = [
    `${r.newNotes} new`,
    `${r.newVersions} new version${r.newVersions === 1 ? "" : "s"}`,
    `${r.unchanged} unchanged`,
    `${r.skipped} skipped`,
  ];
  return parts.join(", ");
}

export function CaptureScreen() {
  const [settings, setSettings] = useState<CaptureSettings | null>(null);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);

  const load = useCallback(async () => {
    try {
      setSettings(await stashApi.getCaptureSettings());
    } catch (err) {
      setError(sanitizePlainError(err));
    }
  }, []);

  useEffect(() => {
    void load();
  }, [load]);

  async function run<T>(fn: () => Promise<T>) {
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

  const report = settings?.lastReport ?? null;

  return (
    <div className="screen-stack">
      <header className="screen-header">
        <div>
          <h1>Capture — send notes from your phone</h1>
          <p className="subtitle">
            Any <code>.md</code> or <code>.txt</code> file that lands in your inbox folder is filed
            into your notebook under <strong>Inbox</strong>, marked "not confirmed yet". Stash only
            reads that folder: it never changes, moves or deletes your files there.
          </p>
        </div>
        <button
          type="button"
          className="btn btn-primary"
          disabled={busy}
          onClick={() => void run(() => stashApi.fileCaptureNow())}
        >
          <RefreshCw size={16} aria-hidden="true" /> File now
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

      <section className="panel-card" aria-labelledby="capture-folder-heading">
        <h2 id="capture-folder-heading">
          <Inbox size={18} aria-hidden="true" /> Your inbox folder
        </h2>
        <p className="capture-folder-path">{settings?.folder ?? "…"}</p>
        <div className="button-row">
          <button type="button" className="btn" disabled={busy} onClick={() => void run(() => stashApi.openCaptureFolder())}>
            <FolderOpen size={16} aria-hidden="true" /> Open the folder
          </button>
          <button type="button" className="btn" disabled={busy} onClick={() => void run(() => stashApi.pickCaptureFolder())}>
            Choose a different folder…
          </button>
          {settings && !settings.isDefault && (
            <button type="button" className="btn-link" disabled={busy} onClick={() => void run(() => stashApi.useDefaultCaptureFolder())}>
              Go back to the notebook's own Inbox folder
            </button>
          )}
        </div>
        <label className="toggle-row">
          <input
            type="checkbox"
            checked={settings?.auto ?? true}
            disabled={busy || !settings}
            onChange={(e) => void run(() => stashApi.setCaptureAuto(e.target.checked))}
          />
          <span>File new notes automatically (when Stash opens and every 5 minutes)</span>
        </label>
      </section>

      <section className="panel-card" aria-labelledby="capture-phone-heading">
        <h2 id="capture-phone-heading">From your phone, in three steps</h2>
        <ol className="steps-list">
          <li>
            Install a cloud drive on this computer (for example Google Drive, OneDrive or Dropbox)
            and click <strong>Choose a different folder…</strong> to pick a folder it keeps in sync.
          </li>
          <li>On your phone, save a note as a <code>.txt</code> or <code>.md</code> file into that same folder.</li>
          <li>Within about 5 minutes, or straight away with <strong>File now</strong>, it shows up under Inbox in your notes.</li>
        </ol>
        <p className="subtitle">
          Stash itself never goes online. Your cloud drive does the syncing. If a file looks like it
          has a password or key in it, it's filed as "Has secrets" and kept away from your AI helpers.
        </p>
      </section>

      <section className="panel-card" aria-labelledby="capture-last-heading" aria-live="polite">
        <h2 id="capture-last-heading">Last time it filed</h2>
        {!report && <p className="subtitle">Nothing filed yet.</p>}
        {report && (
          <>
            <p>
              <strong>{reportLine(report)}</strong>
            </p>
            {report.filed.length > 0 && (
              <ul className="plain-list">
                {report.filed.map((f) => (
                  <li key={f}>
                    {f}
                    {report.markedHasSecrets.includes(f) && (
                      <span className="privacy-chip privacy-chip-secret"> Has secrets (kept from your AI)</span>
                    )}
                  </li>
                ))}
              </ul>
            )}
            {report.skippedFiles.length > 0 && (
              <details>
                <summary>Skipped files ({report.skipped})</summary>
                <ul className="plain-list">
                  {report.skippedFiles.map((s) => (
                    <li key={s.file}>
                      {s.file}: {s.reason}
                    </li>
                  ))}
                </ul>
              </details>
            )}
          </>
        )}
      </section>
    </div>
  );
}
