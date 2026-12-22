import { useCallback, useEffect, useState } from "react";
import { CheckSquare, Compass, FolderPlus, Sparkles } from "lucide-react";
import { sanitizePlainError, stashApi } from "../api/stashApi";
import type { ProjectDetail, ProjectSummary } from "../types";

interface ProjectsScreenProps {
  onOpenNoteInNotesScreen: (notePath: string) => void;
}

export function ProjectsScreen({ onOpenNoteInNotesScreen }: ProjectsScreenProps) {
  const [projects, setProjects] = useState<ProjectSummary[]>([]);
  const [selectedDetail, setSelectedDetail] = useState<ProjectDetail | null>(null);
  const [editingOverview, setEditingOverview] = useState(false);
  const [creatingProject, setCreatingProject] = useState(false);

  const [formName, setFormName] = useState("");
  const [formGoal, setFormGoal] = useState("");
  const [formStatus, setFormStatus] = useState("active");
  const [formNextStep, setFormNextStep] = useState("");

  const [statusMessage, setStatusMessage] = useState<string | null>(null);
  const [errorMessage, setErrorMessage] = useState<string | null>(null);

  const loadProjects = useCallback(async (keepSelectedName?: string) => {
    try {
      const list = await stashApi.listProjects();
      setProjects(list);
      const targetName = keepSelectedName ?? list[0]?.name;
      if (targetName) {
        const detail = await stashApi.getProjectDetail(targetName, true);
        setSelectedDetail(detail);
      } else {
        setSelectedDetail(null);
      }
    } catch (err) {
      setErrorMessage(sanitizePlainError(err));
    }
  }, []);

  useEffect(() => {
    void loadProjects();
  }, [loadProjects]);

  async function handleSelectProject(name: string) {
    try {
      setErrorMessage(null);
      setCreatingProject(false);
      setEditingOverview(false);
      const detail = await stashApi.getProjectDetail(name, true);
      setSelectedDetail(detail);
    } catch (err) {
      setErrorMessage(sanitizePlainError(err));
    }
  }

  function openEditOverview() {
    if (!selectedDetail) return;
    setCreatingProject(false);
    setEditingOverview(true);
    setFormName(selectedDetail.summary.name);
    setFormGoal(selectedDetail.summary.goal);
    setFormStatus(selectedDetail.summary.status || "active");
    setFormNextStep(selectedDetail.summary.nextStep);
  }

  function openNewProject() {
    setEditingOverview(false);
    setCreatingProject(true);
    setFormName("");
    setFormGoal("");
    setFormStatus("active");
    setFormNextStep("");
  }

  async function handleSaveProject(e: React.FormEvent) {
    e.preventDefault();
    setErrorMessage(null);
    try {
      const saved = await stashApi.saveProjectOverview({
        name: formName,
        goal: formGoal,
        status: formStatus,
        nextStep: formNextStep,
      });
      setCreatingProject(false);
      setEditingOverview(false);
      setSelectedDetail(saved);
      setStatusMessage(`Saved project "${saved.summary.name}".`);
      await loadProjects(saved.summary.name);
    } catch (err) {
      setErrorMessage(sanitizePlainError(err));
    }
  }

  return (
    <div className="screen-stack">
      <header className="screen-header">
        <div>
          <h1>Projects — Pick up where I left off</h1>
          <p className="subtitle">
            Each project gathers a folder of notes, your current goal, the very next step, open
            tasks from your checklists, and what changed since you last looked.
          </p>
        </div>
        <button type="button" className="btn btn-primary" onClick={openNewProject}>
          <FolderPlus size={16} aria-hidden="true" />
          Start a project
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

      {(creatingProject || editingOverview) && (
        <section className="panel-card" aria-labelledby="project-form-heading">
          <h2 id="project-form-heading">
            {creatingProject ? "Start a new project" : `Update ${formName}`}
          </h2>
          <form className="note-edit-form" onSubmit={(e) => void handleSaveProject(e)}>
            <div className="form-grid-two">
              <label className="form-field">
                <span>Project name</span>
                <input
                  type="text"
                  className="text-input"
                  value={formName}
                  onChange={(e) => setFormName(e.target.value)}
                  disabled={editingOverview}
                  placeholder="For example: Kitchen Remodel"
                  required
                />
              </label>

              <label className="form-field">
                <span>Status</span>
                <select
                  className="text-input"
                  value={formStatus}
                  onChange={(e) => setFormStatus(e.target.value)}
                >
                  <option value="active">Active</option>
                  <option value="paused">Paused</option>
                  <option value="done">Done</option>
                </select>
              </label>
            </div>

            <label className="form-field">
              <span>Goal (what finished looks like)</span>
              <input
                type="text"
                className="text-input"
                value={formGoal}
                onChange={(e) => setFormGoal(e.target.value)}
                placeholder="For example: Fit new worktops and finish splashback tiling before May"
              />
            </label>

            <label className="form-field">
              <span>Next step (so you or your AI can pick right back up)</span>
              <input
                type="text"
                className="text-input"
                value={formNextStep}
                onChange={(e) => setFormNextStep(e.target.value)}
                placeholder="For example: Call joiner on Tuesday to confirm sink cutout measurements"
              />
            </label>

            <div className="inline-actions">
              <button type="submit" className="btn btn-primary">
                Save project page
              </button>
              <button
                type="button"
                className="btn btn-ghost"
                onClick={() => {
                  setCreatingProject(false);
                  setEditingOverview(false);
                }}
              >
                Cancel
              </button>
            </div>
          </form>
        </section>
      )}

      {projects.length === 0 ? (
        <section className="panel-card">
          <h2>No projects yet</h2>
          <p className="muted-copy">
            Click <strong>Start a project</strong> above (or add a project name to any note) to see
            its goal, next step, and open tasks all in one calm page.
          </p>
        </section>
      ) : (
        <div className="notes-workspace-grid">
          <section className="panel-card notes-list-pane" aria-label="Your projects">
            <h2 className="pane-heading">Your projects ({projects.length})</h2>
            <div className="notes-item-stack">
              {projects.map((p) => {
                const isSelected = selectedDetail?.summary.name === p.name;
                return (
                  <button
                    key={p.name}
                    type="button"
                    className={`note-list-item ${isSelected ? "selected" : ""}`}
                    onClick={() => void handleSelectProject(p.name)}
                  >
                    <div className="note-list-item-top">
                      <strong>{p.name}</strong>
                      <span className="status-chip">{p.status}</span>
                    </div>
                    <span className="muted-small">
                      {p.noteCount} {p.noteCount === 1 ? "note" : "notes"} · {p.openTaskCount} open{" "}
                      {p.openTaskCount === 1 ? "task" : "tasks"}
                    </span>
                    {p.changedSinceLastViewCount > 0 && (
                      <span className="proposal-pill">
                        {p.changedSinceLastViewCount} changed since you last looked
                      </span>
                    )}
                  </button>
                );
              })}
            </div>
          </section>

          {selectedDetail && (
            <section className="panel-card notes-detail-pane" aria-label="Project overview">
              <div className="note-detail-toolbar">
                <div>
                  <span className="eyebrow">Project page</span>
                  <h2 style={{ margin: "2px 0 0" }}>{selectedDetail.summary.name}</h2>
                </div>
                <div className="inline-actions">
                  <button type="button" className="btn btn-secondary" onClick={openEditOverview}>
                    Update goal &amp; next step
                  </button>
                  <button
                    type="button"
                    className="btn btn-ghost"
                    onClick={() => onOpenNoteInNotesScreen(selectedDetail.summary.overviewPath)}
                  >
                    Open project note
                  </button>
                </div>
              </div>

              <div className="project-highlights-grid">
                <div className="project-highlight-box">
                  <div className="project-highlight-label">
                    <Compass size={16} aria-hidden="true" />
                    <strong>Goal</strong>
                  </div>
                  <p>
                    {selectedDetail.summary.goal ||
                      "No goal written yet — click Update goal & next step to add one."}
                  </p>
                </div>

                <div className="project-highlight-box accent-box">
                  <div className="project-highlight-label">
                    <Sparkles size={16} aria-hidden="true" />
                    <strong>Next step</strong>
                  </div>
                  <p>
                    {selectedDetail.summary.nextStep ||
                      "No next step set yet — jot down the very next small action."}
                  </p>
                </div>
              </div>

              {selectedDetail.changedSinceLastView.length > 0 && (
                <div className="project-section-block">
                  <h3>Changed since you last looked</h3>
                  <ul className="project-note-links">
                    {selectedDetail.changedSinceLastView.map((n) => (
                      <li key={n.path}>
                        <button
                          type="button"
                          className="btn-link"
                          onClick={() => onOpenNoteInNotesScreen(n.path)}
                        >
                          {n.title}
                        </button>{" "}
                        <span className="muted-small">({n.ageText})</span>
                      </li>
                    ))}
                  </ul>
                </div>
              )}

              <div className="project-section-block">
                <h3>
                  <CheckSquare size={16} aria-hidden="true" style={{ verticalAlign: "middle" }} />{" "}
                  Open tasks ({selectedDetail.openTasks.length})
                </h3>
                {selectedDetail.openTasks.length === 0 ? (
                  <p className="muted-copy">
                    No open tasks right now. Add <code>- [ ]</code> lines inside any note in this
                    project and they will gather here automatically.
                  </p>
                ) : (
                  <ul className="project-tasks-list">
                    {selectedDetail.openTasks.map((task, idx) => (
                      <li key={`${task.notePath}-${task.lineNumber}-${idx}`}>
                        <span>☐ {task.text}</span>
                        <button
                          type="button"
                          className="btn-link"
                          onClick={() => onOpenNoteInNotesScreen(task.notePath)}
                        >
                          {task.noteTitle}
                        </button>
                      </li>
                    ))}
                  </ul>
                )}
              </div>

              <div className="project-section-block">
                <h3>Newest notes in this project</h3>
                <div className="memory-list">
                  {selectedDetail.newestNotes.map((n) => (
                    <div key={n.path} className="memory-card">
                      <div className="memory-card-top">
                        <strong>{n.title}</strong>
                        <span className={`trust-pill trust-${n.effectiveTrustLabel}`}>
                          {n.plainLabel}
                        </span>
                      </div>
                      <p className="muted-small">
                        {n.wordCount} words · {n.sourceLabel} · {n.ageText}
                      </p>
                      <button
                        type="button"
                        className="btn-link"
                        onClick={() => onOpenNoteInNotesScreen(n.path)}
                      >
                        Read or edit note
                      </button>
                    </div>
                  ))}
                </div>
              </div>
            </section>
          )}
        </div>
      )}
    </div>
  );
}
