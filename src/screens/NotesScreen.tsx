import { useCallback, useEffect, useState } from "react";
import { Check, Eye, FilePlus2, Folder, Pencil, RotateCcw, Search, Trash2 } from "lucide-react";
import { sanitizePlainError, stashApi } from "../api/stashApi";
import type {
  ForgottenNoteSummary,
  NoteDocument,
  NoteFilter,
  NotePrivacy,
  NoteSummary,
  NoteTrust,
} from "../types";

const PRIVACY_CHOICES: Array<{ value: NotePrivacy; label: string }> = [
  { value: "normal", label: "Normal" },
  { value: "private", label: "Private (keep between me and my AI)" },
  { value: "needs-redaction", label: "Has secrets (never show my AI)" },
];

interface NotesScreenProps {
  initialNotePath?: string | null;
  onClearInitialNotePath?: () => void;
  onNotesChanged?: () => Promise<void>;
}

function renderSimpleMarkdownBlocks(markdown: string) {
  const lines = markdown.split(/\r?\n/);
  const elements: React.ReactNode[] = [];
  let listItems: { key: number; content: React.ReactNode }[] = [];

  const flushList = (keyBase: number) => {
    if (listItems.length > 0) {
      elements.push(
        <ul key={`ul-${keyBase}`} className="md-preview-list">
          {listItems.map((item) => (
            <li key={item.key}>{item.content}</li>
          ))}
        </ul>,
      );
      listItems = [];
    }
  };

  const renderInline = (text: string): React.ReactNode => {
    const parts = text.split(/(\*\*[^*]+\*\*|\[\[[^\]]+\]\])/g);
    return parts.map((part, idx) => {
      if (part.startsWith("**") && part.endsWith("**") && part.length > 4) {
        return <strong key={idx}>{part.slice(2, -2)}</strong>;
      }
      if (part.startsWith("[[") && part.endsWith("]]") && part.length > 4) {
        const inner = part.slice(2, -2);
        const label = inner.includes("|") ? inner.split("|")[1] : inner;
        return (
          <span key={idx} className="md-wikilink-chip">
            {label}
          </span>
        );
      }
      return part;
    });
  };

  lines.forEach((rawLine, idx) => {
    const trimmed = rawLine.trim();
    if (!trimmed) {
      flushList(idx);
      return;
    }
    if (trimmed.startsWith("### ")) {
      flushList(idx);
      elements.push(
        <h4 key={`h4-${idx}`} className="md-preview-h4">
          {renderInline(trimmed.slice(4))}
        </h4>,
      );
      return;
    }
    if (trimmed.startsWith("## ")) {
      flushList(idx);
      elements.push(
        <h3 key={`h3-${idx}`} className="md-preview-h3">
          {renderInline(trimmed.slice(3))}
        </h3>,
      );
      return;
    }
    if (trimmed.startsWith("# ")) {
      flushList(idx);
      elements.push(
        <h2 key={`h2-${idx}`} className="md-preview-h2">
          {renderInline(trimmed.slice(2))}
        </h2>,
      );
      return;
    }
    const openTask = trimmed.match(/^[-*+]\s+\[\s\]\s+(.+)$/);
    if (openTask) {
      listItems.push({
        key: idx,
        content: (
          <span>
            <span aria-hidden="true">☐ </span>
            {renderInline(openTask[1])}
          </span>
        ),
      });
      return;
    }
    const doneTask = trimmed.match(/^[-*+]\s+\[[xX]\]\s+(.+)$/);
    if (doneTask) {
      listItems.push({
        key: idx,
        content: (
          <span className="muted-copy">
            <span aria-hidden="true">☑ </span>
            {renderInline(doneTask[1])}
          </span>
        ),
      });
      return;
    }
    const bullet = trimmed.match(/^[-*+]\s+(.+)$/);
    if (bullet) {
      listItems.push({
        key: idx,
        content: renderInline(bullet[1]),
      });
      return;
    }
    flushList(idx);
    elements.push(
      <p key={`p-${idx}`} className="md-preview-p">
        {renderInline(trimmed)}
      </p>,
    );
  });

  flushList(lines.length + 1);
  return elements.length > 0 ? (
    elements
  ) : (
    <p className="muted-copy">Nothing written in this note yet.</p>
  );
}

export function NotesScreen({
  initialNotePath,
  onClearInitialNotePath,
  onNotesChanged,
}: NotesScreenProps) {
  const [notes, setNotes] = useState<NoteSummary[]>([]);
  const [folders, setFolders] = useState<string[]>([]);
  const [forgotten, setForgotten] = useState<ForgottenNoteSummary[]>([]);
  const [filter, setFilter] = useState<NoteFilter | "forgotten">("active");
  const [selectedFolder, setSelectedFolder] = useState<string>("");
  const [query, setQuery] = useState<string>("");

  const [selectedDoc, setSelectedDoc] = useState<NoteDocument | null>(null);
  const [editorMode, setEditorMode] = useState<"write" | "preview">("preview");
  const [draftTitle, setDraftTitle] = useState<string>("");
  const [draftFolder, setDraftFolder] = useState<string>("");
  const [draftProject, setDraftProject] = useState<string>("");
  const [draftTags, setDraftTags] = useState<string>("");
  const [draftTrust, setDraftTrust] = useState<NoteTrust>("verified");
  const [draftBody, setDraftBody] = useState<string>("");
  const [creatingNew, setCreatingNew] = useState<boolean>(false);

  const [statusMessage, setStatusMessage] = useState<string | null>(null);
  const [secretHint, setSecretHint] = useState<string | null>(null);
  const [errorMessage, setErrorMessage] = useState<string | null>(null);

  const loadList = useCallback(
    async (
      nextFilter: NoteFilter | "forgotten" = filter,
      nextFolder: string = selectedFolder,
      nextQuery: string = query,
    ) => {
      try {
        const [folderList, forgottenList] = await Promise.all([
          stashApi.listNoteFolders(),
          stashApi.listForgottenNotes(),
        ]);
        setFolders(folderList);
        setForgotten(forgottenList);

        if (nextFilter === "forgotten") {
          setNotes([]);
          return;
        }
        const list = await stashApi.listNotes(
          nextFilter,
          nextFolder || null,
          null,
          nextQuery,
        );
        setNotes(list);
      } catch (err) {
        setErrorMessage(sanitizePlainError(err));
      }
    },
    [filter, selectedFolder, query],
  );

  const openNoteByPath = useCallback(async (notePath: string) => {
    try {
      setErrorMessage(null);
      const doc = await stashApi.getNote(notePath);
      setSelectedDoc(doc);
      setCreatingNew(false);
      setDraftTitle(doc.summary.title);
      setDraftFolder(doc.summary.folder);
      setDraftProject(doc.summary.project ?? "");
      setDraftTags(doc.summary.tags.join(", "));
      setDraftTrust(doc.summary.trust);
      setDraftBody(doc.body);
      setEditorMode("preview");
    } catch (err) {
      setErrorMessage(sanitizePlainError(err));
    }
  }, []);

  useEffect(() => {
    void loadList();
  }, [loadList]);

  useEffect(() => {
    if (initialNotePath) {
      void openNoteByPath(initialNotePath);
      onClearInitialNotePath?.();
    }
  }, [initialNotePath, openNoteByPath, onClearInitialNotePath]);

  function startNewNote() {
    setSelectedDoc(null);
    setCreatingNew(true);
    setDraftTitle("");
    setDraftFolder(selectedFolder);
    setDraftProject("");
    setDraftTags("");
    setDraftTrust("verified");
    setDraftBody("## Overview\n\n");
    setEditorMode("write");
    setErrorMessage(null);
  }

  async function handleSaveNote(e: React.FormEvent) {
    e.preventDefault();
    setErrorMessage(null);
    try {
      const cleanTitle = draftTitle.trim();
      if (!cleanTitle) {
        setErrorMessage("Please give your note a title before saving.");
        return;
      }
      const safeFile = cleanTitle.replace(/[<>:"/\\|?*]/g, "-").trim() || "Untitled Note";
      const targetPath =
        !creatingNew && selectedDoc
          ? selectedDoc.summary.path
          : draftFolder.trim()
            ? `${draftFolder.trim().replace(/^\/+|\/+$/g, "")}/${safeFile}.md`
            : `${safeFile}.md`;

      const tagsList = draftTags
        .split(",")
        .map((t) => t.trim())
        .filter(Boolean);

      const saved = await stashApi.saveNote({
        path: targetPath,
        title: cleanTitle,
        body: draftBody,
        project: draftProject.trim() || null,
        tags: tagsList,
        trust: draftTrust,
      });

      setSelectedDoc(saved);
      setCreatingNew(false);
      setEditorMode("preview");
      setStatusMessage(`Saved "${saved.summary.title}" as a plain Markdown file in your Notes folder.`);
      const found = saved.summary.privacy === "normal" ? await stashApi.countSecretsInText(draftBody) : 0;
      setSecretHint(found > 0 ? saved.summary.path : null);
      await loadList();
      await onNotesChanged?.();
    } catch (err) {
      setErrorMessage(sanitizePlainError(err));
    }
  }

  async function handleSetPrivacy(notePath: string, privacy: NotePrivacy) {
    try {
      const updated = await stashApi.setNotePrivacy(notePath, privacy);
      setSelectedDoc(updated);
      setSecretHint(null);
      const label = PRIVACY_CHOICES.find((c) => c.value === privacy)?.label ?? privacy;
      setStatusMessage(`"${updated.summary.title}" is now: ${label}.`);
      await loadList();
      await onNotesChanged?.();
    } catch (err) {
      setErrorMessage(sanitizePlainError(err));
    }
  }

  async function handleMarkVerified(notePath: string) {
    try {
      const updated = await stashApi.setNoteTrust(notePath, "verified");
      setSelectedDoc(updated);
      setDraftTrust("verified");
      setStatusMessage(`Marked "${updated.summary.title}" as verified (I know this).`);
      await loadList();
      await onNotesChanged?.();
    } catch (err) {
      setErrorMessage(sanitizePlainError(err));
    }
  }

  async function handleForgetNote(notePath: string) {
    try {
      const trashed = await stashApi.forgetNote(notePath);
      if (selectedDoc?.summary.path === notePath) {
        setSelectedDoc(null);
        setCreatingNew(false);
      }
      setStatusMessage(
        `Moved "${trashed.title}" to Recently forgotten notes for 30 days. Click Undo anytime to bring it back.`,
      );
      await loadList();
      await onNotesChanged?.();
    } catch (err) {
      setErrorMessage(sanitizePlainError(err));
    }
  }

  async function handleUndoNote(trashId: string) {
    try {
      const restored = await stashApi.restoreForgottenNote(trashId);
      setStatusMessage(`Restored "${restored.summary.title}" back into your Notes folder.`);
      setFilter("active");
      await loadList("active", selectedFolder, query);
      await openNoteByPath(restored.summary.path);
      await onNotesChanged?.();
    } catch (err) {
      setErrorMessage(sanitizePlainError(err));
    }
  }

  async function handleResolveProposal(notePath: string, accept: boolean) {
    try {
      const updated = await stashApi.resolveAiNoteProposal(notePath, accept);
      setSelectedDoc(updated);
      setDraftBody(updated.body);
      setDraftTitle(updated.summary.title);
      setStatusMessage(
        accept
          ? "Accepted your AI's suggested update and marked the note verified."
          : "Dismissed your AI's suggestion and kept your original note untouched.",
      );
      await loadList();
    } catch (err) {
      setErrorMessage(sanitizePlainError(err));
    }
  }

  return (
    <div className="screen-stack">
      <header className="screen-header">
        <div>
          <h1>Notes</h1>
          <p className="subtitle">
            Long notes with headings, folders, and checklists. Every note is saved as a plain
            Markdown file you can also open in any text editor.
          </p>
        </div>
        <button type="button" className="btn btn-primary" onClick={startNewNote}>
          <FilePlus2 size={16} aria-hidden="true" />
          Write a new note
        </button>
      </header>

      {statusMessage && (
        <div className="status-toast" role="status">
          <span>{statusMessage}</span>
          <button type="button" className="btn-link" onClick={() => setStatusMessage(null)}>
            Dismiss
          </button>
        </div>
      )}

      {errorMessage && (
        <div className="app-error-banner" role="alert">
          <span>{errorMessage}</span>
          <button type="button" className="btn-link" onClick={() => setErrorMessage(null)}>
            Dismiss
          </button>
        </div>
      )}

      <section className="toolbar-card" aria-label="Filter and search notes">
        <div className="search-field">
          <Search size={17} aria-hidden="true" />
          <label htmlFor="notes-search-input" className="sr-only">
            Search your notes
          </label>
          <input
            id="notes-search-input"
            type="search"
            value={query}
            onChange={(e) => {
              const q = e.target.value;
              setQuery(q);
              void loadList(filter, selectedFolder, q);
            }}
            placeholder="Search titles, headings, tags, or passages..."
          />
        </div>

        <div className="notes-filter-row">
          <div className="filter-tabs" role="tablist" aria-label="Note trust filters">
            {(
              [
                { id: "active", label: "All active" },
                { id: "verified", label: "Verified (green)" },
                { id: "unconfirmed", label: "Needs check (yellow)" },
                { id: "draft", label: "Drafts" },
                { id: "replaced", label: "Replaced" },
                { id: "forgotten", label: `Recently forgotten (${forgotten.length})` },
              ] as const
            ).map((tab) => (
              <button
                key={tab.id}
                type="button"
                role="tab"
                aria-selected={filter === tab.id}
                className={`filter-tab ${filter === tab.id ? "active" : ""}`}
                onClick={() => {
                  setFilter(tab.id);
                  void loadList(tab.id, selectedFolder, query);
                }}
              >
                {tab.label}
              </button>
            ))}
          </div>

          <div className="folder-select-wrap">
            <Folder size={15} aria-hidden="true" />
            <label htmlFor="notes-folder-filter" className="sr-only">
              Filter by folder
            </label>
            <select
              id="notes-folder-filter"
              className="text-input compact-select"
              value={selectedFolder}
              onChange={(e) => {
                const f = e.target.value;
                setSelectedFolder(f);
                void loadList(filter, f, query);
              }}
            >
              <option value="">All folders</option>
              {folders.map((f) => (
                <option key={f} value={f}>
                  {f}
                </option>
              ))}
            </select>
          </div>
        </div>
      </section>

      {filter === "forgotten" ? (
        <section className="panel-card" aria-labelledby="forgotten-notes-heading">
          <h2 id="forgotten-notes-heading">Recently forgotten notes (30-day Undo bin)</h2>
          <p className="muted-copy">
            Forgotten notes wait safely inside your Notes folder for 30 days before they are
            permanently cleared.
          </p>
          {forgotten.length === 0 ? (
            <p className="muted-copy">No forgotten notes right now.</p>
          ) : (
            <div className="memory-list">
              {forgotten.map((item) => (
                <article key={item.trashId} className="memory-card">
                  <div className="memory-card-top">
                    <strong>{item.title}</strong>
                    <span className="muted-small">
                      {item.daysLeft} {item.daysLeft === 1 ? "day" : "days"} left to undo
                    </span>
                  </div>
                  <p className="muted-small">Was in: {item.originalPath}</p>
                  <div className="inline-actions">
                    <button
                      type="button"
                      className="btn btn-secondary"
                      onClick={() => void handleUndoNote(item.trashId)}
                    >
                      <RotateCcw size={15} aria-hidden="true" />
                      Undo and restore note
                    </button>
                  </div>
                </article>
              ))}
            </div>
          )}
        </section>
      ) : (
        <div className="notes-workspace-grid">
          <section className="panel-card notes-list-pane" aria-label="Notes list">
            <h2 className="pane-heading">
              {notes.length} {notes.length === 1 ? "note" : "notes"}
            </h2>
            {notes.length === 0 ? (
              <p className="muted-copy">
                No notes match this view yet. Click <strong>Write a new note</strong> to create one.
              </p>
            ) : (
              <div className="notes-item-stack">
                {notes.map((n) => {
                  const isActive = selectedDoc?.summary.path === n.path && !creatingNew;
                  return (
                    <button
                      key={n.path}
                      type="button"
                      className={`note-list-item ${isActive ? "selected" : ""}`}
                      onClick={() => void openNoteByPath(n.path)}
                    >
                      <div className="note-list-item-top">
                        <strong>{n.title}</strong>
                        <span className={`trust-pill trust-${n.effectiveTrustLabel}`}>
                          {n.effectiveTrustLabel === "green" ? "Verified" : "Needs check"}
                        </span>
                        {n.privacy === "private" && <span className="privacy-chip privacy-chip-private">Private</span>}
                        {n.privacy === "needs-redaction" && (
                          <span className="privacy-chip privacy-chip-secret">Has secrets</span>
                        )}
                      </div>
                      <span className="muted-small">
                        {n.folder ? `${n.folder} · ` : ""}
                        {n.wordCount} words · {n.ageText}
                      </span>
                      {n.hasPendingProposal && (
                        <span className="proposal-pill">AI suggestion waiting for review</span>
                      )}
                    </button>
                  );
                })}
              </div>
            )}
          </section>

          <section className="panel-card notes-detail-pane" aria-label="Note reader and editor">
            {!selectedDoc && !creatingNew ? (
              <div className="empty-detail-box">
                <h2>Pick a note to read or edit</h2>
                <p className="muted-copy">
                  Select any note on the left, or start a fresh note with headings and checklists.
                </p>
              </div>
            ) : (
              <div className="note-editor-stack">
                {selectedDoc?.pendingProposal && (
                  <div className="proposal-review-box" role="region" aria-label="AI suggested update">
                    <strong>Your AI suggested an update to this note</strong>
                    <p className="muted-small">
                      Your AI is never allowed to overwrite a note you wrote. Check its suggestion
                      below and choose whether to accept or dismiss it.
                    </p>
                    <pre className="proposal-preview-pre">
                      {selectedDoc.pendingProposal.proposedBody}
                    </pre>
                    <div className="inline-actions">
                      <button
                        type="button"
                        className="btn btn-primary"
                        onClick={() => void handleResolveProposal(selectedDoc.summary.path, true)}
                      >
                        Accept suggested update
                      </button>
                      <button
                        type="button"
                        className="btn btn-secondary"
                        onClick={() => void handleResolveProposal(selectedDoc.summary.path, false)}
                      >
                        Keep my note as-is
                      </button>
                    </div>
                  </div>
                )}

                <div className="note-detail-toolbar">
                  <div className="inline-actions">
                    <button
                      type="button"
                      className={`btn ${editorMode === "preview" ? "btn-secondary" : "btn-ghost"}`}
                      onClick={() => setEditorMode("preview")}
                    >
                      <Eye size={15} aria-hidden="true" />
                      Preview
                    </button>
                    <button
                      type="button"
                      className={`btn ${editorMode === "write" ? "btn-secondary" : "btn-ghost"}`}
                      onClick={() => setEditorMode("write")}
                    >
                      <Pencil size={15} aria-hidden="true" />
                      Edit Markdown
                    </button>
                  </div>

                  {selectedDoc && !creatingNew && (
                    <div className="inline-actions">
                      {selectedDoc.summary.effectiveTrustLabel !== "green" && (
                        <button
                          type="button"
                          className="btn btn-primary"
                          onClick={() => void handleMarkVerified(selectedDoc.summary.path)}
                        >
                          <Check size={15} aria-hidden="true" />
                          Mark verified
                        </button>
                      )}
                      <button
                        type="button"
                        className="btn btn-danger-outline"
                        onClick={() => void handleForgetNote(selectedDoc.summary.path)}
                      >
                        <Trash2 size={15} aria-hidden="true" />
                        Forget note
                      </button>
                    </div>
                  )}
                </div>

                {editorMode === "preview" && selectedDoc && !creatingNew ? (
                  <article className="note-preview-article">
                    <div className="memory-card-top">
                      <span className={`trust-pill trust-${selectedDoc.summary.effectiveTrustLabel}`}>
                        {selectedDoc.summary.plainLabel}
                      </span>
                      <span className="muted-small">
                        {selectedDoc.summary.sourceLabel} · {selectedDoc.summary.ageText}
                      </span>
                    </div>
                    <h2>{selectedDoc.summary.title}</h2>
                    {selectedDoc.summary.project && (
                      <p className="muted-small">
                        Project: <strong>{selectedDoc.summary.project}</strong>
                      </p>
                    )}
                    <label className="privacy-row muted-small">
                      <span>Who can see this note:</span>
                      <select
                        value={selectedDoc.summary.privacy}
                        onChange={(e) =>
                          void handleSetPrivacy(selectedDoc.summary.path, e.target.value as NotePrivacy)
                        }
                      >
                        {PRIVACY_CHOICES.map((c) => (
                          <option key={c.value} value={c.value}>
                            {c.label}
                          </option>
                        ))}
                      </select>
                    </label>
                    {secretHint === selectedDoc.summary.path && (
                      <div className="info-banner" role="status">
                        <span>This note looks like it has a password or key in it. Mark it "Has secrets" so your AI never sees it?</span>
                        <div className="button-row">
                          <button
                            type="button"
                            className="btn btn-primary"
                            onClick={() => void handleSetPrivacy(selectedDoc.summary.path, "needs-redaction")}
                          >
                            Mark it "Has secrets"
                          </button>
                          <button type="button" className="btn-link" onClick={() => setSecretHint(null)}>
                            No thanks
                          </button>
                        </div>
                      </div>
                    )}
                    <div className="md-rendered-body">
                      {renderSimpleMarkdownBlocks(selectedDoc.body)}
                    </div>
                  </article>
                ) : (
                  <form className="note-edit-form" onSubmit={(e) => void handleSaveNote(e)}>
                    <div className="form-grid-two">
                      <label className="form-field">
                        <span>Note title</span>
                        <input
                          type="text"
                          className="text-input"
                          value={draftTitle}
                          onChange={(e) => setDraftTitle(e.target.value)}
                          placeholder="For example: Boiler Service Guide"
                          required
                        />
                      </label>

                      <label className="form-field">
                        <span>Folder (optional)</span>
                        <input
                          type="text"
                          className="text-input"
                          value={draftFolder}
                          onChange={(e) => setDraftFolder(e.target.value)}
                          placeholder="For example: Home or Projects/Spring Garden"
                          disabled={!creatingNew}
                        />
                      </label>
                    </div>

                    <div className="form-grid-three">
                      <label className="form-field">
                        <span>Project (optional)</span>
                        <input
                          type="text"
                          className="text-input"
                          value={draftProject}
                          onChange={(e) => setDraftProject(e.target.value)}
                          placeholder="For example: Spring Garden"
                        />
                      </label>

                      <label className="form-field">
                        <span>Tags (comma-separated)</span>
                        <input
                          type="text"
                          className="text-input"
                          value={draftTags}
                          onChange={(e) => setDraftTags(e.target.value)}
                          placeholder="garden, compost"
                        />
                      </label>

                      <label className="form-field">
                        <span>Trust level</span>
                        <select
                          className="text-input"
                          value={draftTrust}
                          onChange={(e) => setDraftTrust(e.target.value as NoteTrust)}
                        >
                          <option value="verified">Verified — I know this</option>
                          <option value="unconfirmed">Needs check — I think this</option>
                          <option value="draft">Draft — work in progress</option>
                        </select>
                      </label>
                    </div>

                    <label className="form-field">
                      <span>Note content (use ## for sections and - [ ] for tasks)</span>
                      <textarea
                        className="text-area note-markdown-textarea"
                        rows={12}
                        value={draftBody}
                        onChange={(e) => setDraftBody(e.target.value)}
                      />
                    </label>

                    <div className="inline-actions">
                      <button type="submit" className="btn btn-primary">
                        Save note
                      </button>
                      {selectedDoc && (
                        <button
                          type="button"
                          className="btn btn-ghost"
                          onClick={() => {
                            setCreatingNew(false);
                            setEditorMode("preview");
                          }}
                        >
                          Cancel
                        </button>
                      )}
                    </div>
                  </form>
                )}
              </div>
            )}
          </section>
        </div>
      )}
    </div>
  );
}
