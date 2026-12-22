import { useEffect, useRef, useState, type FormEvent, type KeyboardEvent } from "react";
import { ArrowRight, Check, Pencil, Plus, RotateCcw, Search, Trash2 } from "lucide-react";
import { TrustBadge } from "../components/TrustBadge";
import type { Memory, MemoryFilter } from "../types";

const PAGE_SIZE = 50;
const VIRTUALIZE_THRESHOLD = 80;
const ESTIMATED_CARD_HEIGHT = 138;
const VIRTUAL_VIEWPORT_FALLBACK_PX = 680;
const VIRTUAL_OVERSCAN = 6;

interface NotebookScreenProps {
  memories: Memory[];
  allMemories: Memory[];
  forgottenCount: number;
  filter: MemoryFilter;
  query: string;
  highlightedId: string | null;
  showAddFormInitially?: boolean;
  onFilterChange: (filter: MemoryFilter) => void;
  onQueryChange: (query: string) => void;
  onRemember: (text: string, source: string) => Promise<void>;
  onConfirm: (id: string) => Promise<void>;
  onCorrect: (id: string, newText: string, source?: string) => Promise<void>;
  onForget: (id: string) => Promise<void>;
  onRestore: (id: string) => Promise<void>;
  onJumpToMemory: (id: string) => void;
  dismissedTips: string[];
  onDismissTip: (tipId: string) => Promise<void>;
}

const FILTER_OPTIONS: { id: MemoryFilter; label: string }[] = [
  { id: "active", label: "Active" },
  { id: "green", label: "I know this" },
  { id: "yellow", label: "I think this" },
  { id: "replaced", label: "Set aside as old" },
  { id: "forgotten", label: "Recently forgotten" },
  { id: "all", label: "Everything" },
];

export function NotebookScreen({
  memories,
  allMemories,
  forgottenCount,
  filter,
  query,
  highlightedId,
  showAddFormInitially = false,
  onFilterChange,
  onQueryChange,
  onRemember,
  onConfirm,
  onCorrect,
  onForget,
  onRestore,
  onJumpToMemory,
  dismissedTips,
  onDismissTip,
}: NotebookScreenProps) {
  const [showAdd, setShowAdd] = useState(showAddFormInitially);
  const [newText, setNewText] = useState("");
  const [newSource, setNewSource] = useState("You told me directly");
  const [saving, setSaving] = useState(false);
  const [formError, setFormError] = useState<string | null>(null);

  const [editingId, setEditingId] = useState<string | null>(null);
  const [editText, setEditText] = useState("");
  const [confirmDeleteId, setConfirmDeleteId] = useState<string | null>(null);
  const [recentForgottenId, setRecentForgottenId] = useState<string | null>(null);
  const [visibleLimit, setVisibleLimit] = useState(PAGE_SIZE);
  const [scrollTop, setScrollTop] = useState(0);
  const [viewportHeight, setViewportHeight] = useState(VIRTUAL_VIEWPORT_FALLBACK_PX);
  const scrollerRef = useRef<HTMLDivElement | null>(null);
  const tabRefs = useRef<Record<string, HTMLButtonElement | null>>({});

  const isVirtualized = memories.length > VIRTUALIZE_THRESHOLD;

  useEffect(() => {
    setVisibleLimit(PAGE_SIZE);
    setScrollTop(0);
    if (scrollerRef.current) {
      scrollerRef.current.scrollTop = 0;
    }
  }, [filter, query]);

  useEffect(() => {
    if (!isVirtualized || !scrollerRef.current) return;
    const h = scrollerRef.current.clientHeight;
    if (h > 0) {
      setViewportHeight(h);
    }
  }, [isVirtualized, memories.length]);

  useEffect(() => {
    if (!isVirtualized || !highlightedId || !scrollerRef.current) return;
    const idx = memories.findIndex((m) => m.id === highlightedId);
    if (idx >= 0) {
      const nextTop = Math.max(0, idx * ESTIMATED_CARD_HEIGHT - ESTIMATED_CARD_HEIGHT);
      scrollerRef.current.scrollTop = nextTop;
      setScrollTop(nextTop);
    }
  }, [highlightedId, isVirtualized, memories]);

  function handleTabKeyDown(e: KeyboardEvent<HTMLButtonElement>, currentIndex: number) {
    let nextIndex: number | null = null;
    if (e.key === "ArrowRight") {
      nextIndex = (currentIndex + 1) % FILTER_OPTIONS.length;
    } else if (e.key === "ArrowLeft") {
      nextIndex = (currentIndex - 1 + FILTER_OPTIONS.length) % FILTER_OPTIONS.length;
    } else if (e.key === "Home") {
      nextIndex = 0;
    } else if (e.key === "End") {
      nextIndex = FILTER_OPTIONS.length - 1;
    }
    if (nextIndex !== null) {
      e.preventDefault();
      const target = FILTER_OPTIONS[nextIndex];
      onFilterChange(target.id);
      tabRefs.current[target.id]?.focus();
    }
  }

  const virtualStartIndex = isVirtualized
    ? Math.max(0, Math.floor(scrollTop / ESTIMATED_CARD_HEIGHT) - VIRTUAL_OVERSCAN)
    : 0;
  const virtualWindowCount = isVirtualized
    ? Math.ceil(viewportHeight / ESTIMATED_CARD_HEIGHT) + VIRTUAL_OVERSCAN * 2
    : visibleLimit;
  const virtualEndIndex = isVirtualized
    ? Math.min(memories.length, virtualStartIndex + virtualWindowCount)
    : Math.min(memories.length, visibleLimit);

  const visibleMemories = memories.slice(virtualStartIndex, virtualEndIndex);
  const topSpacerPx = isVirtualized ? virtualStartIndex * ESTIMATED_CARD_HEIGHT : 0;
  const bottomSpacerPx = isVirtualized
    ? Math.max(0, (memories.length - virtualEndIndex) * ESTIMATED_CARD_HEIGHT)
    : 0;
  const hasMore = !isVirtualized && memories.length > visibleLimit;
  const needsLookup = visibleMemories.some((m) => m.replacedById || m.replacesId);
  const memoryMap = needsLookup
    ? new Map([...allMemories, ...memories].map((m) => [m.id, m]))
    : new Map<string, Memory>();

  async function handleAddSubmit(e: FormEvent) {
    e.preventDefault();
    if (!newText.trim()) return;
    setSaving(true);
    setFormError(null);
    try {
      await onRemember(newText.trim(), newSource.trim() || "You told me directly");
      setNewText("");
      setNewSource("You told me directly");
      setShowAdd(false);
    } catch (err) {
      setFormError(err instanceof Error ? err.message : String(err));
    } finally {
      setSaving(false);
    }
  }

  async function handleSaveEdit(mem: Memory) {
    if (!editText.trim()) return;
    setFormError(null);
    try {
      await onCorrect(mem.id, editText.trim(), "You updated this directly");
      setEditingId(null);
      setEditText("");
    } catch (err) {
      setFormError(err instanceof Error ? err.message : String(err));
    }
  }

  return (
    <div className="screen-stack">
      <header className="screen-header">
        <div>
          <h1>Your Notebook</h1>
          <p className="subtitle">
            Every memory your AI can read is right here in plain words. Confirm, fix, or move
            anything to Recently forgotten anytime.
          </p>
        </div>
        <button
          type="button"
          className="btn btn-primary"
          onClick={() => setShowAdd((prev) => !prev)}
        >
          <Plus size={16} aria-hidden="true" />
          {showAdd ? "Close form" : "Add a memory"}
        </button>
      </header>

      {formError && (
        <div className="warning-banner" role="alert">
          <span>{formError}</span>
        </div>
      )}

      {recentForgottenId && (
        <div className="status-toast" role="status">
          <span>Moved to Recently forgotten (kept safely for 30 days).</span>
          <div className="inline-actions inline-actions-tight">
            <button
              type="button"
              className="btn btn-secondary btn-sm"
              onClick={async () => {
                const idToRestore = recentForgottenId;
                setRecentForgottenId(null);
                await onRestore(idToRestore);
              }}
            >
              <RotateCcw size={14} aria-hidden="true" />
              Undo
            </button>
            <button
              type="button"
              className="btn-link"
              onClick={() => setRecentForgottenId(null)}
            >
              Dismiss
            </button>
          </div>
        </div>
      )}

      {showAdd && (
        <form className="panel-card add-memory-form" onSubmit={handleAddSubmit}>
          <h2>Save a new memory</h2>
          <p className="muted-small">
            Anything you add yourself starts as green (<strong>I know this</strong>). Up to 2,000
            characters.
          </p>
          <label className="field-label">
            What should your AI remember?
            <textarea
              rows={3}
              required
              maxLength={2000}
              placeholder="Example: I am planning a small herb garden on my sunny balcony."
              value={newText}
              onChange={(e) => setNewText(e.target.value)}
            />
          </label>
          <label className="field-label">
            Where did this come from?
            <input
              type="text"
              maxLength={200}
              value={newSource}
              onChange={(e) => setNewSource(e.target.value)}
              placeholder="You told me directly"
            />
          </label>
          <div className="inline-actions">
            <button type="submit" className="btn btn-primary" disabled={saving || !newText.trim()}>
              {saving ? "Saving..." : "Save to notebook"}
            </button>
            <button type="button" className="btn btn-ghost" onClick={() => setShowAdd(false)}>
              Cancel
            </button>
          </div>
        </form>
      )}

      {!dismissedTips.includes("notebook-fix-tip") && (
        <aside className="gentle-tip" aria-label="Notebook tip">
          <div className="gentle-tip-text">
            <strong>Good to know:</strong> Clicking <strong>Fix</strong> saves your updated note as
            green and safely sets the old version aside — so you can always see what changed.
          </div>
          <button
            type="button"
            className="btn-link"
            onClick={() => onDismissTip("notebook-fix-tip")}
          >
            Got it
          </button>
        </aside>
      )}

      {/* Search & Trust Label Filter Bar */}
      <div className="toolbar-card">
        <div className="search-field">
          <Search size={17} className="ask-icon" aria-hidden="true" />
          <input
            type="search"
            className="ask-input"
            maxLength={500}
            placeholder="Search your memories..."
            value={query}
            onChange={(e) => onQueryChange(e.target.value)}
            aria-label="Search your memories"
          />
        </div>
        <div className="filter-pills" role="tablist" aria-label="Filter memories by trust label">
          {FILTER_OPTIONS.map((opt, idx) => (
            <button
              key={opt.id}
              ref={(el) => {
                tabRefs.current[opt.id] = el;
              }}
              id={`memory-tab-${opt.id}`}
              type="button"
              role="tab"
              aria-selected={filter === opt.id}
              aria-controls="notebook-memories-panel"
              tabIndex={filter === opt.id ? 0 : -1}
              className={`filter-pill ${filter === opt.id ? "active" : ""}`}
              onClick={() => onFilterChange(opt.id)}
              onKeyDown={(e) => handleTabKeyDown(e, idx)}
            >
              {opt.label}
              {opt.id === "forgotten" && forgottenCount > 0 ? ` (${forgottenCount})` : ""}
            </button>
          ))}
        </div>
      </div>

      <div
        id="notebook-memories-panel"
        role="tabpanel"
        aria-labelledby={`memory-tab-${filter}`}
        className="screen-stack"
      >
      {filter === "forgotten" && (
        <aside className="gentle-tip" aria-label="Recently forgotten info">
          <div className="gentle-tip-text">
            Notes in <strong>Recently forgotten</strong> stay hidden from your AI and clear
            automatically after 30 days. Click <strong>Undo</strong> to bring any note right back.
          </div>
        </aside>
      )}

      {/* Memories List */}
      {memories.length === 0 ? (
        <div className="panel-card empty-state">
          <p className="empty-copy">
            {filter === "forgotten"
              ? "Nothing in Recently forgotten right now."
              : "No memories match this view yet. Try another filter or add your first memory above."}
          </p>
        </div>
      ) : (
        <>
          {isVirtualized && (
            <p className="muted-small" aria-live="off">
              Showing {memories.length.toLocaleString("en-US")} memories — scroll smoothly or use
              the search box above to jump straight to any note.
            </p>
          )}
          <div
            ref={scrollerRef}
            className={isVirtualized ? "notebook-virtual-scroller" : undefined}
            tabIndex={isVirtualized ? 0 : undefined}
            role={isVirtualized ? "region" : undefined}
            aria-label={isVirtualized ? "Scrollable memories list" : undefined}
            onScroll={
              isVirtualized
                ? (e) => {
                    const el = e.currentTarget;
                    setScrollTop(el.scrollTop);
                    if (el.clientHeight > 0 && el.clientHeight !== viewportHeight) {
                      setViewportHeight(el.clientHeight);
                    }
                  }
                : undefined
            }
          >
            <ul
              className="memory-card-list"
              style={
                isVirtualized
                  ? {
                      paddingTop: `${topSpacerPx}px`,
                      paddingBottom: `${bottomSpacerPx}px`,
                    }
                  : undefined
              }
            >
              {visibleMemories.map((mem, localIdx) => {
              const absoluteIndex = virtualStartIndex + localIdx;
              const replacement = mem.replacedById ? memoryMap.get(mem.replacedById) : undefined;
              const replacedOld = mem.replacesId ? memoryMap.get(mem.replacesId) : undefined;
              const isHighlighted = highlightedId === mem.id;
              const isAiSaved = mem.source === "Saved by your AI";

              return (
                <li
                  key={mem.id}
                  aria-setsize={isVirtualized ? memories.length : undefined}
                  aria-posinset={isVirtualized ? absoluteIndex + 1 : undefined}
                  className={`memory-card ${mem.isReplaced || mem.isForgotten ? "is-replaced" : ""} ${
                    isHighlighted ? "is-highlighted" : ""
                  }`}
              >
                <div className="memory-card-header">
                  <div className="inline-actions inline-actions-tight">
                    <TrustBadge
                      label={mem.effectiveLabel}
                      isReplaced={mem.isReplaced}
                      isForgotten={Boolean(mem.isForgotten)}
                      agedToYellow={mem.agedToYellow}
                    />
                    {isAiSaved && <span className="ai-source-chip">Saved by your AI</span>}
                  </div>
                  <span className="muted-small">
                    {mem.isForgotten
                      ? `Kept for ${mem.forgottenDaysLeft ?? 30} more ${
                          (mem.forgottenDaysLeft ?? 30) === 1 ? "day" : "days"
                        } • From ${mem.source}`
                      : `From ${mem.source} • ${mem.ageText}`}
                  </span>
                </div>

                {editingId === mem.id ? (
                  <div className="inline-edit">
                    <textarea
                      rows={3}
                      maxLength={2000}
                      value={editText}
                      onChange={(e) => setEditText(e.target.value)}
                      aria-label="Fix memory wording"
                    />
                    <p className="muted-small">
                      Saving keeps the older wording safely set aside as old and marks your fix as{" "}
                      <strong>I know this</strong>.
                    </p>
                    <div className="inline-actions">
                      <button
                        type="button"
                        className="btn btn-primary btn-sm"
                        onClick={() => handleSaveEdit(mem)}
                      >
                        Save fix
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
                    <p
                      className={`memory-card-text ${
                        mem.isReplaced || mem.isForgotten ? "struck" : ""
                      }`}
                    >
                      {mem.text}
                    </p>

                    {!mem.isForgotten && replacement && (
                      <div className="replacement-link-row">
                        <ArrowRight size={14} aria-hidden="true" />
                        <span>Replaced by:</span>
                        <button
                          type="button"
                          className="btn-link"
                          onClick={() => onJumpToMemory(replacement.id)}
                        >
                          &ldquo;{replacement.text.slice(0, 72)}
                          {replacement.text.length > 72 ? "..." : ""}&rdquo;
                        </button>
                      </div>
                    )}

                    {!mem.isForgotten && replacedOld && !mem.isReplaced && (
                      <p className="muted-small">Updated an older note that is now set aside.</p>
                    )}

                    <div className="memory-card-actions">
                      {mem.isForgotten ? (
                        <button
                          type="button"
                          className="btn btn-confirm btn-sm"
                          onClick={() => onRestore(mem.id)}
                        >
                          <RotateCcw size={14} aria-hidden="true" />
                          Undo
                        </button>
                      ) : (
                        <>
                          {!mem.isReplaced && mem.effectiveLabel === "yellow" && (
                            <button
                              type="button"
                              className="btn btn-confirm btn-sm"
                              onClick={() => onConfirm(mem.id)}
                            >
                              <Check size={14} aria-hidden="true" />
                              Confirm
                            </button>
                          )}
                          {!mem.isReplaced && (
                            <button
                              type="button"
                              className="btn btn-ghost btn-sm"
                              onClick={() => {
                                setEditingId(mem.id);
                                setEditText(mem.text);
                              }}
                            >
                              <Pencil size={14} aria-hidden="true" />
                              Fix
                            </button>
                          )}

                          {confirmDeleteId === mem.id ? (
                            <div className="confirm-delete-row">
                              <span className="muted-small">
                                Move to Recently forgotten (30 days)?
                              </span>
                              <button
                                type="button"
                                className="btn btn-danger btn-sm"
                                onClick={async () => {
                                  await onForget(mem.id);
                                  setConfirmDeleteId(null);
                                  setRecentForgottenId(mem.id);
                                }}
                              >
                                Yes, forget
                              </button>
                              <button
                                type="button"
                                className="btn btn-ghost btn-sm"
                                onClick={() => setConfirmDeleteId(null)}
                              >
                                Keep it
                              </button>
                            </div>
                          ) : (
                            <button
                              type="button"
                              className="btn btn-danger-ghost btn-sm"
                              onClick={() => setConfirmDeleteId(mem.id)}
                            >
                              <Trash2 size={14} aria-hidden="true" />
                              Forget
                            </button>
                          )}
                        </>
                      )}
                    </div>
                  </>
                )}
              </li>
            );
          })}
            </ul>
          </div>
          {hasMore && (
            <div className="load-more-row">
              <button
                type="button"
                className="btn btn-ghost"
                onClick={() => setVisibleLimit((prev) => prev + PAGE_SIZE)}
              >
                Show {Math.min(PAGE_SIZE, memories.length - visibleLimit)} more notes (showing{" "}
                {visibleMemories.length} of {memories.length.toLocaleString("en-US")})
              </button>
            </div>
          )}
        </>
      )}
      </div>
    </div>
  );
}
