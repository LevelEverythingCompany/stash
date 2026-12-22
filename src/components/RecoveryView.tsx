import { RotateCcw, ShieldAlert, Sparkles } from "lucide-react";
import { PipMascot } from "./PipMascot";
import type { NotebookHealth } from "../types";

interface RecoveryViewProps {
  health: NotebookHealth;
  busy: boolean;
  errorMessage: string | null;
  onRestoreBackup: () => Promise<void>;
  onStartFresh: () => Promise<void>;
  onRetry: () => Promise<void>;
}

export function RecoveryView({
  health,
  busy,
  errorMessage,
  onRestoreBackup,
  onStartFresh,
  onRetry,
}: RecoveryViewProps) {
  const isCorrupt = health.problem === "corrupt";

  return (
    <div className="recovery-shell" role="main" aria-labelledby="recovery-heading">
      <section className="panel-card recovery-card">
        <PipMascot mood="unsure" size={104} />
        <h1 id="recovery-heading">{health.title}</h1>
        <p className="recovery-copy">{health.message}</p>

        {errorMessage && (
          <div className="warning-banner" role="alert">
            <ShieldAlert size={17} aria-hidden="true" />
            <span>{errorMessage}</span>
          </div>
        )}

        <div className="recovery-actions">
          {isCorrupt && health.hasBackup && (
            <button
              type="button"
              className="btn btn-primary btn-lg"
              disabled={busy}
              onClick={onRestoreBackup}
            >
              <RotateCcw size={17} aria-hidden="true" />
              {busy
                ? "Restoring your backup..."
                : `Restore from daily backup${
                    health.latestBackupLabel ? ` (${health.latestBackupLabel})` : ""
                  }`}
            </button>
          )}

          <button
            type="button"
            className={`btn ${isCorrupt && health.hasBackup ? "btn-ghost" : "btn-primary"}`}
            disabled={busy}
            onClick={onRetry}
          >
            <RotateCcw size={16} aria-hidden="true" />
            Try opening again
          </button>

          {isCorrupt && (
            <button
              type="button"
              className="btn btn-ghost"
              disabled={busy}
              onClick={onStartFresh}
            >
              <Sparkles size={16} aria-hidden="true" />
              Start with a blank notebook
            </button>
          )}
        </div>
      </section>
    </div>
  );
}
