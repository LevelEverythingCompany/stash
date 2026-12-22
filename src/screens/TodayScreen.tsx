import { useState, type FormEvent } from "react";
import { CheckCircle2, HelpCircle, Archive, Search, Sparkles, Plus, AlertTriangle } from "lucide-react";
import { BRAND } from "../brand";
import { CountUp } from "../components/CountUp";
import { PipMascot } from "../components/PipMascot";
import { TrustBadge } from "../components/TrustBadge";
import type { AskResult, Memory, PipMood, TodaySummary } from "../types";

interface TodayScreenProps {
  summary: TodaySummary | null;
  allMemories: Memory[];
  onConfirm: (id: string) => Promise<void>;
  onCorrect: (id: string, newText: string) => Promise<void>;
  onForget: (id: string) => Promise<void>;
  onAsk: (question: string) => Promise<AskResult>;
  onOpenNotebook: (highlightId?: string) => void;
  onAddMemory: () => void;
  dismissedTips: string[];
  onDismissTip: (tipId: string) => Promise<void>;
}

function formatWords(count: number): string {
  return count.toLocaleString("en-US");
}

const TODAY_CARD_LIMIT = 15;

export function TodayScreen({
  summary,
  allMemories,
  onConfirm,
  onCorrect,
  onForget,
  onAsk,
  onOpenNotebook,
  onAddMemory,
  dismissedTips,
  onDismissTip,
}: TodayScreenProps) {
  const [question, setQuestion] = useState("");
  const [asking, setAsking] = useState(false);
  const [askResult, setAskResult] = useState<AskResult | null>(null);
  const [editingId, setEditingId] = useState<string | null>(null);
  const [editText, setEditText] = useState("");

  const memoryLookup = new Map(allMemories.map((m) => [m.id, m]));

  const unsureCount = summary?.totalYellowMemories ?? summary?.unsureMemories.length ?? 0;
  const savedToday = summary?.savedWordsToday ?? 0;

  let pipMood: PipMood = "happy";
  let greeting = "Welcome back! Your notebook is safe and ready.";
  if (asking) {
    pipMood = "thinking";
    greeting = "Let me check your notebook for the exact notes...";
  } else if (askResult?.notFound && askResult.passages.length === 0) {
    pipMood = "unsure";
    greeting = "I don't know that yet — tell me if you'd like me to remember it!";
  } else if (unsureCount > 0) {
    pipMood = "unsure";
    greeting = `Good to see you! I have ${unsureCount} older ${
      unsureCount === 1 ? "note" : "notes"
    } I'm not completely sure about.`;
  } else if ((summary?.totalActiveMemories ?? 0) > 0) {
    pipMood = "proud";
    greeting = "Everything in your notebook is fresh, clear, and ready for your AI.";
  }

  async function handleAskSubmit(e: FormEvent) {
    e.preventDefault();
    if (!question.trim()) return;
    setAsking(true);
    try {
      const res = await onAsk(question.trim());
      setAskResult(res);
    } finally {
      setAsking(false);
    }
  }

  async function handleSaveCorrection(id: string) {
    if (!editText.trim()) return;
    await onCorrect(id, editText.trim());
    setEditingId(null);
    setEditText("");
  }

  const showStarterTip = !dismissedTips.includes("today-ask-tip");

  return (
    <div className="screen-stack">
      {/* Warm Greeting Hero with Pip */}
      <section className="hero-card">
        <div className="hero-top">
          <PipMascot mood={pipMood} size={96} />
          <div className="hero-copy">
            <p className="eyebrow">{BRAND.mascotName}, your personal librarian</p>
            <h1 className="hero-title">{greeting}</h1>
            <p className="savings-line">
              <Sparkles size={16} aria-hidden="true" />
              <span>
                I saved your AI about{" "}
                <strong aria-label={`${formatWords(savedToday)} words`}>
                  <CountUp value={savedToday} /> words
                </strong>{" "}
                of reading today.
              </span>
            </p>
          </div>
          <button type="button" className="btn btn-primary" onClick={onAddMemory}>
            <Plus size={16} aria-hidden="true" />
            Add a memory
          </button>
        </div>

        {/* Interactive Librarian Search Box */}
        <form className="ask-bar" onSubmit={handleAskSubmit}>
          <Search size={18} className="ask-icon" aria-hidden="true" />
          <input
            type="text"
            className="ask-input"
            placeholder={`Ask ${BRAND.mascotName} a question to see what your AI gets...`}
            value={question}
            onChange={(e) => setQuestion(e.target.value)}
            aria-label={`Ask ${BRAND.mascotName} a question`}
          />
          <button type="submit" className="btn btn-secondary" disabled={asking || !question.trim()}>
            {asking ? "Checking..." : `Ask ${BRAND.mascotName}`}
          </button>
        </form>

        {askResult && (
          <div className="ask-result-box" aria-live="polite">
            <div className="ask-result-header">
              <span className="ask-confidence">
                Confidence: <strong>{askResult.confidence}</strong>
              </span>
              <span className="muted-small">
                Returned {askResult.passages.length} short{" "}
                {askResult.passages.length === 1 ? "quote" : "quotes"} • Saved{" "}
                {formatWords(askResult.savings.savedWords)} words
              </span>
              <button
                type="button"
                className="btn-link"
                onClick={() => setAskResult(null)}
              >
                Close
              </button>
            </div>

            {askResult.warnings.length > 0 && (
              <div className="warning-banner">
                <AlertTriangle size={16} aria-hidden="true" />
                <div>
                  <strong>Heads up from past lessons:</strong>{" "}
                  {askResult.warnings[0].whatToDoInstead}
                </div>
              </div>
            )}

            {askResult.disagreements.length > 0 && (
              <div className="disagreement-banner">
                <AlertTriangle size={16} aria-hidden="true" />
                <div>
                  <strong>Two memories disagree:</strong> {askResult.disagreements[0].summary}
                </div>
              </div>
            )}

            {askResult.passages.length > 0 && (
              <ul className="passage-list">
                {askResult.passages.map((p) => (
                  <li key={p.memoryId} className="passage-item">
                    <div className="passage-meta">
                      <TrustBadge label={p.trustLabel} />
                      <span className="muted-small">
                        From {p.source} • {p.ageText}
                      </span>
                    </div>
                    <blockquote className="passage-quote">&ldquo;{p.quote}&rdquo;</blockquote>
                  </li>
                ))}
              </ul>
            )}

            {askResult.notFound && (
              <div className="not-found-row">
                <TrustBadge label="grey" />
                <span>{askResult.notFound.message}</span>
              </div>
            )}

            {askResult.suggestedAiLine && (
              <p className="suggested-line">
                <strong>What your AI can say:</strong> &ldquo;{askResult.suggestedAiLine}&rdquo;
              </p>
            )}
          </div>
        )}
      </section>

      {showStarterTip && (
        <aside className="gentle-tip" aria-label="Helpful tip">
          <div className="gentle-tip-text">
            <strong>Tip:</strong> Green means <em>I know this</em>. Yellow means{" "}
            <em>I think this</em> — one click confirms it and keeps it fresh for{" "}
            {summary?.ageingDays ?? 90} days.
          </div>
          <button
            type="button"
            className="btn-link"
            onClick={() => onDismissTip("today-ask-tip")}
          >
            Got it
          </button>
        </aside>
      )}

      {/* Three Today Columns / Sections */}
      <div className="today-grid">
        {/* 1. Remembered Today */}
        <section className="panel-card">
          <header className="panel-header">
            <div className="panel-title-group">
              <CheckCircle2 size={18} className="icon-green" aria-hidden="true" />
              <h2>Remembered today</h2>
            </div>
            <span className="count-pill">{summary?.rememberedToday.length ?? 0}</span>
          </header>

          {!summary || summary.rememberedToday.length === 0 ? (
            <p className="empty-copy">
              Nothing new saved yet today. Add a memory above, or chat with your connected AI.
            </p>
          ) : (
            <>
              <ul className="mini-memory-list">
                {summary.rememberedToday.slice(0, TODAY_CARD_LIMIT).map((mem) => (
                  <li key={mem.id} className="mini-memory-card">
                    <div className="mini-memory-top">
                      <TrustBadge label={mem.effectiveLabel} agedToYellow={mem.agedToYellow} />
                      <span className="muted-small">{mem.ageText}</span>
                    </div>
                    <p className="memory-text">{mem.text}</p>
                    <p className="memory-source">From: {mem.source}</p>
                  </li>
                ))}
              </ul>
              {summary.rememberedToday.length > TODAY_CARD_LIMIT && (
                <button
                  type="button"
                  className="btn-link"
                  onClick={() => onOpenNotebook()}
                >
                  See all {summary.rememberedToday.length.toLocaleString("en-US")} notes in Notebook →
                </button>
              )}
            </>
          )}
        </section>

        {/* 2. Unsure / Yellow Memories */}
        <section className="panel-card">
          <header className="panel-header">
            <div className="panel-title-group">
              <HelpCircle size={18} className="icon-yellow" aria-hidden="true" />
              <h2>Needs a quick check</h2>
            </div>
            <span className="count-pill count-yellow">{unsureCount}</span>
          </header>

          {unsureCount === 0 ? (
            <p className="empty-copy">
              All clear! Pip doesn&apos;t have any older or unsure notes waiting on you.
            </p>
          ) : (
            <>
              <ul className="mini-memory-list">
                {summary?.unsureMemories.slice(0, TODAY_CARD_LIMIT).map((mem) => (
                <li key={mem.id} className="mini-memory-card">
                  <div className="mini-memory-top">
                    <TrustBadge label={mem.effectiveLabel} agedToYellow={mem.agedToYellow} />
                    <span className="muted-small">{mem.ageText}</span>
                  </div>
                  {editingId === mem.id ? (
                    <div className="inline-edit">
                      <textarea
                        rows={3}
                        value={editText}
                        onChange={(e) => setEditText(e.target.value)}
                        aria-label="Update memory wording"
                      />
                      <div className="inline-actions">
                        <button
                          type="button"
                          className="btn btn-primary btn-sm"
                          onClick={() => handleSaveCorrection(mem.id)}
                        >
                          Save update
                        </button>
                        <button
                          type="button"
                          className="btn btn-ghost btn-sm"
                          onClick={() => setEditingId(null)}
                        >
                          Cancel
                        </button>
                      </div>
                    </div>
                  ) : (
                    <>
                      <p className="memory-text">{mem.text}</p>
                      <p className="memory-source">
                        From: {mem.source}
                        {mem.agedToYellow ? " • Turned yellow with age" : ""}
                      </p>
                      <div className="inline-actions">
                        <button
                          type="button"
                          className="btn btn-confirm btn-sm"
                          onClick={() => onConfirm(mem.id)}
                        >
                          Still true
                        </button>
                        <button
                          type="button"
                          className="btn btn-ghost btn-sm"
                          onClick={() => {
                            setEditingId(mem.id);
                            setEditText(mem.text);
                          }}
                        >
                          Fix
                        </button>
                        <button
                          type="button"
                          className="btn btn-danger-ghost btn-sm"
                          onClick={() => onForget(mem.id)}
                        >
                          Delete
                        </button>
                      </div>
                    </>
                  )}
                </li>
              ))}
              </ul>
              {unsureCount > TODAY_CARD_LIMIT && (
                <button
                  type="button"
                  className="btn-link"
                  onClick={() => onOpenNotebook()}
                >
                  See all {unsureCount.toLocaleString("en-US")} older notes in Notebook →
                </button>
              )}
            </>
          )}
        </section>
      </div>

      {/* 3. Set Aside As Old */}
      <section className="panel-card">
        <header className="panel-header">
          <div className="panel-title-group">
            <Archive size={18} className="icon-muted" aria-hidden="true" />
            <h2>Set aside as old</h2>
          </div>
          <span className="count-pill">{summary?.replacedMemories.length ?? 0}</span>
        </header>

        {!summary || summary.replacedMemories.length === 0 ? (
          <p className="empty-copy">
            When you update a memory, the older version rests here safely so nothing is silently lost.
          </p>
        ) : (
          <ul className="replaced-list">
            {summary.replacedMemories.map((mem) => {
              const replacement = mem.replacedById ? memoryLookup.get(mem.replacedById) : undefined;
              return (
                <li key={mem.id} className="replaced-item">
                  <div className="replaced-main">
                    <TrustBadge label={mem.effectiveLabel} isReplaced />
                    <p className="replaced-text">{mem.text}</p>
                  </div>
                  {replacement && (
                    <button
                      type="button"
                      className="btn-link"
                      onClick={() => onOpenNotebook(replacement.id)}
                    >
                      Replaced by newer note →
                    </button>
                  )}
                </li>
              );
            })}
          </ul>
        )}
      </section>
    </div>
  );
}
