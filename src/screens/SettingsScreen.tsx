import { useEffect, useRef, useState } from "react";
import { Download, FolderOpen, HardDriveDownload, HardDriveUpload, RotateCcw, Sparkles, Trash2 } from "lucide-react";
import { sanitizePlainError } from "../api/stashApi";
import { BRAND } from "../brand";
import type {
  AppSettings,
  NotebookHealth,
  PortableImportMode,
  PortableImportResult,
  PortableNotebookPreview,
  SearchMode,
  TextSize,
} from "../types";

interface SettingsScreenProps {
  settings: AppSettings | null;
  health: NotebookHealth | null;
  onUpdateAgeingDays: (days: number) => Promise<void>;
  onUpdateSearchMode: (mode: SearchMode) => Promise<void>;
  onUpdateTextSize: (size: TextSize) => Promise<void>;
  onUpdateShowMore?: (enabled: boolean) => Promise<void>;
  onOpenFolder: () => Promise<void>;
  onChooseFolder: () => Promise<void>;
  onResetFolder: () => Promise<void>;
  onSaveBackupNow: () => Promise<boolean>;
  onExport: () => Promise<boolean>;
  onSavePortableNotebook: () => Promise<string | null>;
  onPickPortableNotebook: () => Promise<PortableNotebookPreview | null>;
  onApplyPortableNotebook: (mode: PortableImportMode) => Promise<PortableImportResult>;
  onCancelPortableNotebook: () => Promise<void>;
  onLoadDemo: () => Promise<void>;
  onReplayTour: () => void;
  onDeleteEverything: () => Promise<boolean>;
}

const AGEING_PRESETS = [30, 60, 90, 180, 365];
const TEXT_SIZE_OPTIONS: { id: TextSize; title: string; description: string }[] = [
  {
    id: "normal",
    title: "Standard (default)",
    description: "Comfortable everyday reading size.",
  },
  {
    id: "large",
    title: "Large",
    description: "Larger letters and buttons across every screen.",
  },
  {
    id: "extra-large",
    title: "Extra large",
    description: "Biggest, easiest-to-read text and controls.",
  },
];

export function SettingsScreen({
  settings,
  health,
  onUpdateAgeingDays,
  onUpdateSearchMode,
  onUpdateTextSize,
  onUpdateShowMore,
  onOpenFolder,
  onChooseFolder,
  onResetFolder,
  onSaveBackupNow,
  onExport,
  onSavePortableNotebook,
  onPickPortableNotebook,
  onApplyPortableNotebook,
  onCancelPortableNotebook,
  onLoadDemo,
  onReplayTour,
  onDeleteEverything,
}: SettingsScreenProps) {
  const [customDays, setCustomDays] = useState<string>(
    String(settings?.ageingDays ?? 90),
  );
  const [statusMessage, setStatusMessage] = useState<string | null>(null);
  const [portableError, setPortableError] = useState<string | null>(null);
  const [portableBusy, setPortableBusy] = useState(false);
  const [portablePreview, setPortablePreview] = useState<PortableNotebookPreview | null>(null);
  const [confirmReplace, setConfirmReplace] = useState(false);
  const [confirmWipe, setConfirmWipe] = useState(false);
  const replaceNoButtonRef = useRef<HTMLButtonElement | null>(null);

  useEffect(() => {
    if (confirmReplace) {
      replaceNoButtonRef.current?.focus();
    }
  }, [confirmReplace]);

  const ageingDays = settings?.ageingDays ?? 90;
  const searchMode = settings?.searchMode ?? "hybrid";
  const textSize = settings?.textSize ?? "normal";
  const showMore = Boolean(settings?.showMore);

  async function applyDays(days: number) {
    const clamped = Math.max(1, Math.min(3650, Math.round(days)));
    await onUpdateAgeingDays(clamped);
    setCustomDays(String(clamped));
    setStatusMessage(`Memories will now stay green for ${clamped} days.`);
  }

  async function handleExport() {
    const ok = await onExport();
    if (ok) {
      setStatusMessage("Saved a readable copy of your notebook.");
    }
  }

  async function handleSavePortable() {
    setPortableBusy(true);
    setPortableError(null);
    try {
      const savedName = await onSavePortableNotebook();
      if (savedName) {
        setStatusMessage(`Saved your complete notebook as ${savedName} — ready to move to another computer.`);
      }
    } catch (err) {
      setPortableError(sanitizePlainError(err));
    } finally {
      setPortableBusy(false);
    }
  }

  async function handlePickPortable() {
    setPortableBusy(true);
    setPortableError(null);
    setConfirmReplace(false);
    try {
      const preview = await onPickPortableNotebook();
      if (preview) {
        setPortablePreview(preview);
      }
    } catch (err) {
      setPortablePreview(null);
      setPortableError(sanitizePlainError(err));
    } finally {
      setPortableBusy(false);
    }
  }

  async function handleApplyPortable(mode: PortableImportMode) {
    setPortableBusy(true);
    setPortableError(null);
    try {
      const result = await onApplyPortableNotebook(mode);
      setPortablePreview(null);
      setConfirmReplace(false);
      if (result.mode === "replace") {
        setStatusMessage(
          `Saved a backup of your previous notebook first, then loaded ${result.addedMemories} ${
            result.addedMemories === 1 ? "note" : "notes"
          } and ${result.addedNoteFiles ?? 0} long-note files from your other computer.`,
        );
      } else {
        const parts = [
          `Added ${result.addedMemories} ${result.addedMemories === 1 ? "note" : "notes"} to your notebook`,
          `${result.addedNoteFiles ?? 0} long-note files`,
        ];
        if (result.skippedDuplicates > 0) {
          parts.push(
            `skipped ${result.skippedDuplicates} ${
              result.skippedDuplicates === 1 ? "duplicate" : "duplicates"
            }`,
          );
        }
        if (result.keptNewerCorrections > 0) {
          parts.push(
            `kept ${result.keptNewerCorrections} newer ${
              result.keptNewerCorrections === 1 ? "correction" : "corrections"
            }`,
          );
        }
        const waiting = result.waitingForApproval ?? 0;
        setStatusMessage(
          `${parts.join(", ")}.${
            waiting > 0
              ? ` ${waiting} skills, rules, proven claims or helpers are waiting for you on the Skills, Proof board and Your AI team screens. None of them count until you approve them.`
              : ""
          }`,
        );
      }
    } catch (err) {
      setPortableError(sanitizePlainError(err));
    } finally {
      setPortableBusy(false);
    }
  }

  async function handleDismissPortablePreview() {
    setPortablePreview(null);
    setConfirmReplace(false);
    await onCancelPortableNotebook();
  }

  async function handleLoadDemo() {
    await onLoadDemo();
    setStatusMessage("Loaded sample notes so you can explore everything freely.");
  }

  async function handleWipe() {
    const cleared = await onDeleteEverything();
    setConfirmWipe(false);
    setStatusMessage(cleared ? "Your notebook has been cleared." : null);
  }

  return (
    <div className="screen-stack">
      <header className="screen-header">
        <div>
          <h1>Settings</h1>
          <p className="subtitle">
            Everything stays private on your computer. No accounts, no cloud uploads, and no
            tracking.
          </p>
        </div>
      </header>

      {statusMessage && (
        <div className="status-toast" role="status">
          <span>{statusMessage}</span>
          <button type="button" className="btn-link" onClick={() => setStatusMessage(null)}>
            Dismiss
          </button>
        </div>
      )}

      {/* Text Size (Accessibility) */}
      <section className="panel-card settings-card" aria-labelledby="settings-more-heading">
        <h2 id="settings-more-heading">More — Notes and projects</h2>
        <p className="muted-copy">
          Keep the app simple and focused on short memories, or switch on <strong>More</strong> in
          the sidebar to write longer notes with sections, organize projects, and bring in a folder
          of existing notes.
        </p>
        <label className="radio-card" htmlFor="settings-show-more-checkbox">
          <input
            id="settings-show-more-checkbox"
            type="checkbox"
            checked={showMore}
            onChange={async (e) => {
              const nextVal = e.target.checked;
              await onUpdateShowMore?.(nextVal);
              setStatusMessage(
                nextVal
                  ? "Turned on More — Notes and Projects are now ready in your sidebar."
                  : "Turned off More — your notes stay safely saved whenever you want them back.",
              );
            }}
          />
          <div>
            <strong>Show More features (Notes and Projects)</strong>
            <p className="muted-small">
              Off by default for a calm start. Turning this off hides the extra screens without
              deleting any notes.
            </p>
          </div>
        </label>
      </section>

      <section className="panel-card settings-card" aria-labelledby="settings-text-size-heading">
        <h2 id="settings-text-size-heading">Text size</h2>
        <p className="muted-copy">
          Make words and buttons larger across every screen so your notebook is always comfortable
          to read.
        </p>
        <div
          className="radio-stack"
          role="radiogroup"
          aria-labelledby="settings-text-size-heading"
        >
          {TEXT_SIZE_OPTIONS.map((opt) => (
            <label
              key={opt.id}
              className={`radio-card ${textSize === opt.id ? "selected" : ""}`}
            >
              <input
                type="radio"
                name="text-size"
                checked={textSize === opt.id}
                onChange={async () => {
                  await onUpdateTextSize(opt.id);
                  setStatusMessage(`Text size set to ${opt.title.replace(" (default)", "").toLowerCase()}.`);
                }}
              />
              <div>
                <strong>{opt.title}</strong>
                <p className="muted-small">{opt.description}</p>
              </div>
            </label>
          ))}
        </div>
      </section>

      {/* Ageing Time */}
      <section className="panel-card settings-card" aria-labelledby="settings-ageing-heading">
        <h2 id="settings-ageing-heading">How long memories stay green</h2>
        <p className="muted-copy">
          After <strong>{ageingDays} days</strong> without a check-in, an{" "}
          <strong>I know this</strong> note gently turns into <strong>I think this</strong> so your
          AI knows to double-check with you.
        </p>

        <div className="preset-row" role="group" aria-label="Preset days before memories turn yellow">
          {AGEING_PRESETS.map((days) => (
            <button
              key={days}
              type="button"
              aria-pressed={ageingDays === days}
              className={`filter-pill ${ageingDays === days ? "active" : ""}`}
              onClick={() => applyDays(days)}
            >
              {days} days
            </button>
          ))}
        </div>

        <div className="custom-days-row">
          <label htmlFor="ageing-days-input" className="muted-small">
            Or pick any number of days:
          </label>
          <input
            id="ageing-days-input"
            type="number"
            min={1}
            max={3650}
            className="days-input"
            value={customDays}
            onChange={(e) => setCustomDays(e.target.value)}
          />
          <button
            type="button"
            className="btn btn-secondary btn-sm"
            onClick={() => {
              const parsed = Number(customDays);
              if (!Number.isNaN(parsed) && parsed >= 1) {
                void applyDays(parsed);
              }
            }}
          >
            Save
          </button>
        </div>
      </section>

      {/* Search Style (plain language, zero jargon) */}
      <section className="panel-card settings-card" aria-labelledby="settings-search-heading">
        <h2 id="settings-search-heading">How {BRAND.mascotName} searches your notebook</h2>
        <div className="radio-stack" role="radiogroup" aria-labelledby="settings-search-heading">
          <label className={`radio-card ${searchMode === "hybrid" ? "selected" : ""}`}>
            <input
              type="radio"
              name="search-mode"
              checked={searchMode === "hybrid"}
              onChange={() => onUpdateSearchMode("hybrid")}
            />
            <div>
              <strong>Smart match (recommended)</strong>
              <p className="muted-small">
                Finds exact words plus close wording and small spelling differences — all privately
                on your computer.
              </p>
            </div>
          </label>
          <label className={`radio-card ${searchMode === "keyword" ? "selected" : ""}`}>
            <input
              type="radio"
              name="search-mode"
              checked={searchMode === "keyword"}
              onChange={() => onUpdateSearchMode("keyword")}
            />
            <div>
              <strong>Exact words only</strong>
              <p className="muted-small">
                Looks only for matching keywords when answering questions.
              </p>
            </div>
          </label>
        </div>
      </section>

      {/* Data Location */}
      <section className="panel-card settings-card" aria-labelledby="settings-location-heading">
        <h2 id="settings-location-heading">Where your notebook lives</h2>
        <p className="muted-copy">
          {settings?.dataFolderLabel ??
            "Saved privately on this computer (your personal app folder)"}
        </p>
        <p className="muted-small">
          Uninstalling {BRAND.appName} keeps your notebook and daily safety backups on this computer by
          default (unless you tick <strong>Also delete my notebook</strong> during uninstall), so
          updating or reinstalling never loses your memories.
        </p>
        <div className="inline-actions">
          <button type="button" className="btn btn-secondary" onClick={onOpenFolder}>
            <FolderOpen size={16} aria-hidden="true" />
            Open notebook folder
          </button>
          <button type="button" className="btn btn-ghost" onClick={onChooseFolder}>
            Choose a different folder
          </button>
          <button type="button" className="btn btn-ghost" onClick={onResetFolder}>
            <RotateCcw size={15} aria-hidden="true" />
            Use default folder
          </button>
        </div>
        <p className="muted-small">
          Choosing an empty folder copies your whole notebook there and leaves the old copy where it
          is. If the folder already has a {BRAND.appName} notebook, {BRAND.appName} opens that one
          instead. If it holds other files, your notebook gets its own subfolder.
        </p>
      </section>

      {/* Moving to a new computer */}
      <section className="panel-card settings-card" aria-labelledby="settings-move-heading">
        <h2 id="settings-move-heading">Moving to a new computer</h2>
        <p className="muted-copy">
          Moving to a new laptop or desktop? Save one complete notebook file — including your
          memories, their green and yellow colours, past corrections, the 30-day forgotten bin,
          long notes, skills, and your crew and AI team notes — then open it on your other computer.
        </p>

        {portableError && (
          <div className="warning-banner" role="alert">
            <span>{portableError}</span>
          </div>
        )}

        <div className="inline-actions">
          <button
            type="button"
            className="btn btn-primary"
            disabled={portableBusy}
            onClick={handleSavePortable}
          >
            <HardDriveDownload size={16} aria-hidden="true" />
            Save my notebook to move it
          </button>
          <button
            type="button"
            className="btn btn-secondary"
            disabled={portableBusy}
            onClick={handlePickPortable}
          >
            <HardDriveUpload size={16} aria-hidden="true" />
            Open a notebook from another computer
          </button>
        </div>

        {portablePreview && (
          <div className="ask-result-box" role="region" aria-labelledby="portable-summary-heading">
            <h3 id="portable-summary-heading">
              Notebook summary: {portablePreview.fileLabel}
            </h3>
            <p className="muted-copy">
              Saved on <strong>{portablePreview.exportedDateLabel}</strong>
              {portablePreview.oldestNoteDate && portablePreview.newestNoteDate
                ? portablePreview.oldestNoteDate === portablePreview.newestNoteDate
                  ? ` (notes from ${portablePreview.newestNoteDate})`
                  : ` (notes from ${portablePreview.oldestNoteDate} to ${portablePreview.newestNoteDate})`
                : ""}
              .
            </p>
            <ul className="help-steps-list">
              {(portablePreview.noteFileCount ?? 0) > 0 && (
                <li><strong>{portablePreview.noteFileCount}</strong> long notes, including project notes and tasks</li>
              )}
              {(portablePreview.libraryItemCount ?? 0) > 0 && (
                <li><strong>{portablePreview.libraryItemCount}</strong> skills, rules, claims and team messages</li>
              )}
              {(portablePreview.approvalCount ?? 0) > 0 && (
                <li>
                  If you choose Add, <strong>{portablePreview.approvalCount}</strong> skills,
                  rules, proven claims and helpers wait until you approve them. Replace trusts them
                  straight away. Only open
                  a notebook file from someone you trust.
                </li>
              )}
              <li>
                <strong>{portablePreview.activeMemoryCount}</strong> active{" "}
                {portablePreview.activeMemoryCount === 1 ? "memory" : "memories"}
              </li>
              {portablePreview.replacedHistoryCount > 0 && (
                <li>
                  <strong>{portablePreview.replacedHistoryCount}</strong> older{" "}
                  {portablePreview.replacedHistoryCount === 1 ? "version" : "versions"} set aside
                </li>
              )}
              {portablePreview.forgottenBinCount > 0 && (
                <li>
                  <strong>{portablePreview.forgottenBinCount}</strong>{" "}
                  {portablePreview.forgottenBinCount === 1 ? "note" : "notes"} in the 30-day
                  forgotten bin
                </li>
              )}
              {portablePreview.crewNoteCount > 0 && (
                <li>
                  <strong>{portablePreview.crewNoteCount}</strong> crew handoff and lesson{" "}
                  {portablePreview.crewNoteCount === 1 ? "note" : "notes"}
                </li>
              )}
            </ul>

            {!confirmReplace ? (
              <div className="inline-actions">
                <button
                  type="button"
                  className="btn btn-primary"
                  disabled={portableBusy}
                  onClick={() => handleApplyPortable("add")}
                >
                  Add to my notebook
                </button>
                <button
                  type="button"
                  className="btn btn-danger-outline"
                  disabled={portableBusy}
                  onClick={() => setConfirmReplace(true)}
                >
                  Replace my notebook
                </button>
                <button
                  type="button"
                  className="btn btn-ghost"
                  disabled={portableBusy}
                  onClick={handleDismissPortablePreview}
                >
                  Cancel
                </button>
              </div>
            ) : (
              <div
                className="confirm-wipe-box"
                role="alertdialog"
                aria-labelledby="confirm-replace-heading"
                onKeyDown={(e) => {
                  if (e.key === "Escape") {
                    e.preventDefault();
                    setConfirmReplace(false);
                  }
                }}
              >
                <p id="confirm-replace-heading">
                  <strong>Are you sure you want to replace this computer&apos;s notebook?</strong>{" "}
                  {BRAND.mascotName} will save a safety backup of your current notebook first, then
                  replace it with the notes from <strong>{portablePreview.fileLabel}</strong>.
                </p>
                <div className="inline-actions">
                  <button
                    ref={replaceNoButtonRef}
                    type="button"
                    className="btn btn-secondary"
                    disabled={portableBusy}
                    onClick={() => setConfirmReplace(false)}
                  >
                    No, keep my current notebook
                  </button>
                  <button
                    type="button"
                    className="btn btn-danger"
                    disabled={portableBusy}
                    onClick={() => handleApplyPortable("replace")}
                  >
                    Yes, back up and replace my notebook
                  </button>
                </div>
              </div>
            )}

            <p className="muted-small">
              <strong>Add to my notebook</strong> skips duplicates and keeps the newer correction.{" "}
              <strong>Replace my notebook</strong> saves a safety backup first before switching over.
            </p>
          </div>
        )}
      </section>

      {/* Export & Demo */}
      <section className="panel-card settings-card" aria-labelledby="settings-backup-heading">
        <h2 id="settings-backup-heading">Backup and sample notes</h2>
        <p className="muted-copy">
          {BRAND.mascotName} automatically keeps a daily safety backup of your notebook on this computer
          {health?.latestBackupLabel ? ` (latest backup: ${health.latestBackupLabel})` : ""}. You can
          also save a readable copy anytime.
        </p>
        {health?.notesBackupMissing && (
          <p role="alert">
            <strong>{health.title}.</strong> {health.message}
          </p>
        )}
        <div className="inline-actions">
          <button type="button" className="btn btn-secondary" onClick={handleExport}>
            <Download size={16} aria-hidden="true" />
            Export readable notebook
          </button>
          <button
            type="button"
            className="btn btn-ghost"
            onClick={async () => {
              if (await onSaveBackupNow()) {
                setStatusMessage("Saved a fresh daily safety backup.");
              }
            }}
          >
            Save backup now
          </button>
          <button type="button" className="btn btn-ghost" onClick={handleLoadDemo}>
            <Sparkles size={16} aria-hidden="true" />
            Load sample notebook
          </button>
          <button type="button" className="btn btn-ghost" onClick={onReplayTour}>
            Replay welcome tour
          </button>
        </div>
      </section>

      {/* Delete Everything */}
      <section className="panel-card settings-card danger-card" aria-labelledby="settings-delete-heading">
        <h2 id="settings-delete-heading">Delete everything</h2>
        <p className="muted-copy">
          Clears every memory, long note, skill, handoff note, and lesson in this notebook, and its
          daily safety backups, so you can start with a blank one.
        </p>
        {confirmWipe ? (
          <div className="confirm-wipe-box">
            <p>
              <strong>Are you sure?</strong> This removes everything in this notebook and its daily
              safety backups. It cannot be undone.
            </p>
            <div className="inline-actions">
              <button type="button" className="btn btn-danger" onClick={handleWipe}>
                Yes, delete everything
              </button>
              <button
                type="button"
                className="btn btn-ghost"
                onClick={() => setConfirmWipe(false)}
              >
                Cancel
              </button>
            </div>
          </div>
        ) : (
          <button
            type="button"
            className="btn btn-danger-outline"
            onClick={() => setConfirmWipe(true)}
          >
            <Trash2 size={16} aria-hidden="true" />
            Delete everything
          </button>
        )}
      </section>
    </div>
  );
}
