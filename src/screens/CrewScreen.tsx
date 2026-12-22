import { useState, type FormEvent } from "react";
import {
  AlertTriangle,
  ArrowRight,
  Check,
  Compass,
  Copy,
  Feather,
  Plus,
  SearchCheck,
  Trash2,
} from "lucide-react";
import { PipMascot } from "../components/PipMascot";
import type { CrewHelper, HandoffNote, MistakeEntry } from "../types";

interface CrewScreenProps {
  helpers: CrewHelper[];
  handoffs: HandoffNote[];
  mistakes: MistakeEntry[];
  onAddHandoff: (
    fromHelper: string,
    toHelper: string,
    topic: string,
    summary: string,
    nextStep: string,
  ) => Promise<void>;
  onDeleteHandoff: (id: string) => Promise<void>;
  onLogMistake: (
    topic: string,
    helper: string,
    whatHappened: string,
    whatToDoInstead: string,
  ) => Promise<void>;
  onDeleteMistake: (id: string) => Promise<void>;
  dismissedTips: string[];
  onDismissTip: (tipId: string) => Promise<void>;
}

const HELPER_NAMES = ["Planner", "Researcher", "Writer", "You"];

function HelperIcon({ id }: { id: string }) {
  if (id === "planner") return <Compass size={20} aria-hidden="true" />;
  if (id === "researcher") return <SearchCheck size={20} aria-hidden="true" />;
  return <Feather size={20} aria-hidden="true" />;
}

export function CrewScreen({
  helpers,
  handoffs,
  mistakes,
  onAddHandoff,
  onDeleteHandoff,
  onLogMistake,
  onDeleteMistake,
  dismissedTips,
  onDismissTip,
}: CrewScreenProps) {
  const [copiedId, setCopiedId] = useState<string | null>(null);

  // Add handoff form state
  const [showHandoffForm, setShowHandoffForm] = useState(false);
  const [fromHelper, setFromHelper] = useState("Planner");
  const [toHelper, setToHelper] = useState("Researcher");
  const [handoffTopic, setHandoffTopic] = useState("");
  const [handoffSummary, setHandoffSummary] = useState("");
  const [handoffNext, setHandoffNext] = useState("");

  // Log mistake form state
  const [showMistakeForm, setShowMistakeForm] = useState(false);
  const [mistakeTopic, setMistakeTopic] = useState("");
  const [mistakeHelper, setMistakeHelper] = useState("Writer");
  const [whatHappened, setWhatHappened] = useState("");
  const [whatInstead, setWhatInstead] = useState("");

  async function handleCopyStarter(helper: CrewHelper) {
    try {
      await navigator.clipboard.writeText(helper.starterLine);
    } catch {
      // Clipboard may be unavailable in test environments
    }
    setCopiedId(helper.id);
    setTimeout(() => setCopiedId((cur) => (cur === helper.id ? null : cur)), 2500);
  }

  async function submitHandoff(e: FormEvent) {
    e.preventDefault();
    if (!handoffTopic.trim() || !handoffSummary.trim()) return;
    await onAddHandoff(
      fromHelper,
      toHelper,
      handoffTopic.trim(),
      handoffSummary.trim(),
      handoffNext.trim() || "Pick up from this summary.",
    );
    setHandoffTopic("");
    setHandoffSummary("");
    setHandoffNext("");
    setShowHandoffForm(false);
  }

  async function submitMistake(e: FormEvent) {
    e.preventDefault();
    if (!mistakeTopic.trim() || !whatHappened.trim() || !whatInstead.trim()) return;
    await onLogMistake(
      mistakeTopic.trim(),
      mistakeHelper,
      whatHappened.trim(),
      whatInstead.trim(),
    );
    setMistakeTopic("");
    setWhatHappened("");
    setWhatInstead("");
    setShowMistakeForm(false);
  }

  const showCrewTip = !dismissedTips.includes("crew-no-keys-tip");

  return (
    <div className="screen-stack">
      <header className="screen-header">
        <div>
          <h1>Your Starter Crew</h1>
          <p className="subtitle">
            Three friendly helpers that run right inside your own AI — no extra subscriptions or
            setup keys needed. They share your notebook, pass notes to each other, and learn from
            every slip.
          </p>
        </div>
        <PipMascot mood="happy" size={68} />
      </header>

      {showCrewTip && (
        <aside className="gentle-tip" aria-label="Starter crew tip">
          <div className="gentle-tip-text">
            <strong>How they work together:</strong> Start with <strong>Planner</strong> to map out
            your idea, let <strong>Researcher</strong> check the facts, then let{" "}
            <strong>Writer</strong> draft it in your voice.
          </div>
          <button
            type="button"
            className="btn-link"
            onClick={() => onDismissTip("crew-no-keys-tip")}
          >
            Got it
          </button>
        </aside>
      )}

      {/* Three Starter Helper Cards */}
      <section aria-label="Starter helpers">
        <div className="crew-grid">
          {helpers.map((helper) => (
            <article key={helper.id} className="panel-card helper-card">
              <div className="helper-head">
                <span className="helper-icon-badge">
                  <HelperIcon id={helper.id} />
                </span>
                <div>
                  <h2 className="helper-name">{helper.name}</h2>
                  <p className="helper-tagline">{helper.tagline}</p>
                </div>
              </div>

              <p className="muted-copy">{helper.roleSummary}</p>
              <p className="muted-small">
                <strong>Best for:</strong> {helper.whenToUse}
              </p>

              <div className="helper-footer">
                <span className="handoff-chip">
                  Hands off to <strong>{helper.handsOffTo}</strong>
                  <ArrowRight size={13} aria-hidden="true" />
                </span>
                <button
                  type="button"
                  className="btn btn-secondary btn-sm"
                  onClick={() => handleCopyStarter(helper)}
                >
                  {copiedId === helper.id ? (
                    <>
                      <Check size={14} aria-hidden="true" />
                      Copied!
                    </>
                  ) : (
                    <>
                      <Copy size={14} aria-hidden="true" />
                      Copy starter line
                    </>
                  )}
                </button>
              </div>
            </article>
          ))}
        </div>
      </section>

      {/* Handoff Notes Board */}
      <section className="panel-card">
        <header className="panel-header">
          <div className="panel-title-group">
            <h2>Handoff notes</h2>
            <span className="count-pill">{handoffs.length}</span>
          </div>
          <button
            type="button"
            className="btn btn-ghost btn-sm"
            onClick={() => setShowHandoffForm((v) => !v)}
          >
            <Plus size={14} aria-hidden="true" />
            {showHandoffForm ? "Close" : "Leave a handoff note"}
          </button>
        </header>

        <p className="muted-small section-help-note">
          When one helper finishes a step, it leaves a short note here so the next helper can pick
          up smoothly without starting over.
        </p>

        {showHandoffForm && (
          <form className="inline-form-card" onSubmit={submitHandoff}>
            <div className="two-col-fields">
              <label className="field-label">
                From helper
                <select value={fromHelper} onChange={(e) => setFromHelper(e.target.value)}>
                  {HELPER_NAMES.map((n) => (
                    <option key={n} value={n}>
                      {n}
                    </option>
                  ))}
                </select>
              </label>
              <label className="field-label">
                To helper
                <select value={toHelper} onChange={(e) => setToHelper(e.target.value)}>
                  {HELPER_NAMES.map((n) => (
                    <option key={n} value={n}>
                      {n}
                    </option>
                  ))}
                </select>
              </label>
            </div>
            <label className="field-label">
              Project or topic
              <input
                type="text"
                required
                placeholder="Example: Spring Garden Newsletter"
                value={handoffTopic}
                onChange={(e) => setHandoffTopic(e.target.value)}
              />
            </label>
            <label className="field-label">
              What was finished?
              <textarea
                rows={2}
                required
                placeholder="Short summary of what is done..."
                value={handoffSummary}
                onChange={(e) => setHandoffSummary(e.target.value)}
              />
            </label>
            <label className="field-label">
              Next step for the next helper
              <input
                type="text"
                placeholder="Example: Draft the opening paragraph in plain English"
                value={handoffNext}
                onChange={(e) => setHandoffNext(e.target.value)}
              />
            </label>
            <div className="inline-actions">
              <button type="submit" className="btn btn-primary btn-sm">
                Save handoff note
              </button>
              <button
                type="button"
                className="btn btn-ghost btn-sm"
                onClick={() => setShowHandoffForm(false)}
              >
                Cancel
              </button>
            </div>
          </form>
        )}

        {handoffs.length === 0 ? (
          <p className="empty-copy">
            No handoff notes yet. Once a helper finishes a task, its note will appear here.
          </p>
        ) : (
          <ul className="mini-memory-list">
            {handoffs.map((note) => (
              <li key={note.id} className="mini-memory-card">
                <div className="mini-memory-top">
                  <span className="handoff-route">
                    <strong>{note.fromHelper}</strong>
                    <ArrowRight size={14} aria-hidden="true" />
                    <strong>{note.toHelper}</strong>
                    <span className="topic-chip">{note.topic}</span>
                  </span>
                  <div className="inline-actions inline-actions-tight">
                    <span className="muted-small">{note.ageText}</span>
                    <button
                      type="button"
                      className="btn btn-danger-ghost btn-sm"
                      aria-label={`Delete handoff note about ${note.topic}`}
                      onClick={() => onDeleteHandoff(note.id)}
                    >
                      <Trash2 size={14} aria-hidden="true" />
                    </button>
                  </div>
                </div>
                <p className="memory-text">{note.summary}</p>
                {note.nextStep && (
                  <p className="next-step-line">
                    <strong>Next step:</strong> {note.nextStep}
                  </p>
                )}
              </li>
            ))}
          </ul>
        )}
      </section>

      {/* Mistakes Log (Lessons Learned) */}
      <section className="panel-card">
        <header className="panel-header">
          <div className="panel-title-group">
            <AlertTriangle size={18} className="icon-yellow" aria-hidden="true" />
            <h2>Mistakes log</h2>
            <span className="count-pill count-yellow">{mistakes.length}</span>
          </div>
          <button
            type="button"
            className="btn btn-ghost btn-sm"
            onClick={() => setShowMistakeForm((v) => !v)}
          >
            <Plus size={14} aria-hidden="true" />
            {showMistakeForm ? "Close" : "Log a lesson"}
          </button>
        </header>

        <p className="muted-small section-help-note">
          When a helper makes a slip, Pip saves the lesson here and automatically warns your AI
          before the same mistake repeats.
        </p>

        {showMistakeForm && (
          <form className="inline-form-card" onSubmit={submitMistake}>
            <div className="two-col-fields">
              <label className="field-label">
                Topic
                <input
                  type="text"
                  required
                  placeholder="Example: Newsletter tone"
                  value={mistakeTopic}
                  onChange={(e) => setMistakeTopic(e.target.value)}
                />
              </label>
              <label className="field-label">
                Helper
                <select value={mistakeHelper} onChange={(e) => setMistakeHelper(e.target.value)}>
                  {HELPER_NAMES.map((n) => (
                    <option key={n} value={n}>
                      {n}
                    </option>
                  ))}
                </select>
              </label>
            </div>
            <label className="field-label">
              What went wrong?
              <input
                type="text"
                required
                placeholder="Example: Used stiff corporate jargon"
                value={whatHappened}
                onChange={(e) => setWhatHappened(e.target.value)}
              />
            </label>
            <label className="field-label">
              What should Pip warn helpers to do instead?
              <input
                type="text"
                required
                placeholder="Example: Keep writing warm, short, and plain-English"
                value={whatInstead}
                onChange={(e) => setWhatInstead(e.target.value)}
              />
            </label>
            <div className="inline-actions">
              <button type="submit" className="btn btn-primary btn-sm">
                Save lesson
              </button>
              <button
                type="button"
                className="btn btn-ghost btn-sm"
                onClick={() => setShowMistakeForm(false)}
              >
                Cancel
              </button>
            </div>
          </form>
        )}

        {mistakes.length === 0 ? (
          <p className="empty-copy">
            No slips logged yet. Whenever something goes sideways, add a quick lesson here so Pip
            guards against it next time.
          </p>
        ) : (
          <ul className="mini-memory-list">
            {mistakes.map((entry) => (
              <li key={entry.id} className="mini-memory-card mistake-card">
                <div className="mini-memory-top">
                  <span className="handoff-route">
                    <span className="topic-chip">{entry.topic}</span>
                    <span className="muted-small">Logged by {entry.helper}</span>
                  </span>
                  <div className="inline-actions inline-actions-tight">
                    <span className="muted-small">{entry.ageText}</span>
                    <button
                      type="button"
                      className="btn btn-danger-ghost btn-sm"
                      aria-label={`Delete lesson about ${entry.topic}`}
                      onClick={() => onDeleteMistake(entry.id)}
                    >
                      <Trash2 size={14} aria-hidden="true" />
                    </button>
                  </div>
                </div>
                <p className="memory-text">
                  <strong>Slip:</strong> {entry.whatHappened}
                </p>
                <p className="instead-line">
                  <strong>Pip warns next time:</strong> {entry.whatToDoInstead}
                </p>
              </li>
            ))}
          </ul>
        )}
      </section>
    </div>
  );
}
