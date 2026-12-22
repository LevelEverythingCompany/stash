mod round7_commands;
mod team_commands;
mod updater;

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use chrono::Utc;
use stash_core::{
    build_manual_ai_settings_snippet, check_ai_app_status_at, check_claude_and_helper_status,
    connect_ai_app_checked_at, connect_claude_checked_at, default_ai_app_config_path,
    default_claude_config_path, disconnect_ai_app_at, disconnect_claude_at,
    inspect_portable_bundle, preview_notes_folder_import, resolve_mcp_binary_path,
    sanitize_plain_message, seed_demo_notebook, starter_crew, validate_relative_note_path,
    verify_ai_helper_starts, AiAppConnectionStatus, AiAppId, AppSettings, AskResult,
    ClaudeConnectionStatus, CrewHelper, FolderImportPreview, FolderImportProgress,
    ForgottenNoteSummary, HandoffNote, ImportCommitResult, ImportPreview, Memory, MemoryFilter,
    MistakeEntry, NoteDocument, NoteFilter, NoteSummary, NoteTrust, Notebook, NotebookHealth,
    PortableImportMode, PortableImportResult, PortableNotebookPreview, ProjectDetail,
    ProjectSummary, SaveNoteInput, SearchMode, StashError, TextSize, TodaySummary,
    MAX_IMPORT_PASTE_CHARS, MAX_IMPORT_PROPOSALS, MAX_NOTE_CHARS, MAX_NOTE_PATH_CHARS,
    MAX_NOTE_TITLE_CHARS, MAX_PORTABLE_BUNDLE_BYTES, PORTABLE_FILE_EXTENSION, DB_FILENAME,
};
use tauri::State;
use tauri_plugin_dialog::DialogExt;

pub const MAX_MEMORY_CHARS: usize = 2_000;
pub const MAX_QUESTION_CHARS: usize = 500;
pub const MAX_NOTE_FIELD_CHARS: usize = 1_000;
pub const MAX_SHORT_LABEL_CHARS: usize = 200;
pub const MAX_ID_CHARS: usize = 64;

enum NotebookSlot {
    Ready(Notebook),
    NeedsRecovery {
        data_dir: PathBuf,
        health: NotebookHealth,
    },
}

impl NotebookSlot {
    fn open_default() -> Self {
        let dir = Notebook::resolve_data_dir().unwrap_or_else(|_| PathBuf::from("."));
        Self::open_dir(dir)
    }

    fn open_dir(dir: PathBuf) -> Self {
        match Notebook::open_in_dir(&dir) {
            Ok(nb) => NotebookSlot::Ready(nb),
            Err(err) => {
                let health = Notebook::health_from_error(&dir, &err);
                NotebookSlot::NeedsRecovery {
                    data_dir: dir,
                    health,
                }
            }
        }
    }

    fn data_dir(&self) -> &Path {
        match self {
            NotebookSlot::Ready(nb) => nb.data_dir(),
            NotebookSlot::NeedsRecovery { data_dir, .. } => data_dir.as_path(),
        }
    }

    fn require_ready(&self) -> Result<&Notebook, String> {
        match self {
            NotebookSlot::Ready(nb) => Ok(nb),
            NotebookSlot::NeedsRecovery { health, .. } => Err(health.message.clone()),
        }
    }
}

struct AppState {
    slot: Mutex<NotebookSlot>,
    pending_portable_bytes: Mutex<Option<Vec<u8>>>,
    pending_import_folder: Mutex<Option<PathBuf>>,
    folder_import_cancel: Arc<AtomicBool>,
    folder_import_progress: Arc<Mutex<FolderImportProgress>>,
}

fn map_stash_err(err: StashError) -> String {
    err.friendly_message()
}

fn map_lock_err(_: impl std::fmt::Display) -> String {
    "Your notebook is busy right now. Please wait a moment and try again.".to_string()
}

fn has_disallowed_control_chars(value: &str) -> bool {
    value
        .chars()
        .any(|c| c.is_control() && c != '\n' && c != '\r' && c != '\t')
}

pub(crate) fn validate_id(raw: &str, field_name: &str) -> Result<String, String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err(format!("Please choose a valid {field_name}."));
    }
    if trimmed.chars().count() > MAX_ID_CHARS {
        return Err(format!("That {field_name} is too long."));
    }
    if !trimmed
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
    {
        return Err(format!("That {field_name} contains unsupported characters."));
    }
    Ok(trimmed.to_string())
}

pub(crate) fn validate_required_text(
    raw: &str,
    field_name: &str,
    max_chars: usize,
) -> Result<String, String> {
    if has_disallowed_control_chars(raw) {
        return Err(format!(
            "Please remove unsupported control characters from {field_name}."
        ));
    }
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err(format!("Please fill in {field_name}."));
    }
    let count = trimmed.chars().count();
    if count > max_chars {
        return Err(format!(
            "That {field_name} is a little too long ({count} characters). Please keep it under {max_chars} characters."
        ));
    }
    Ok(trimmed.to_string())
}

pub(crate) fn validate_optional_text(
    raw: Option<&str>,
    field_name: &str,
    max_chars: usize,
) -> Result<Option<String>, String> {
    match raw {
        None => Ok(None),
        Some(text) => {
            if has_disallowed_control_chars(text) {
                return Err(format!(
                    "Please remove unsupported control characters from {field_name}."
                ));
            }
            let trimmed = text.trim();
            if trimmed.is_empty() {
                return Ok(None);
            }
            let count = trimmed.chars().count();
            if count > max_chars {
                return Err(format!(
                    "That {field_name} is a little too long ({count} characters). Please keep it under {max_chars} characters."
                ));
            }
            Ok(Some(trimmed.to_string()))
        }
    }
}

pub(crate) fn validate_tip_id(raw: &str) -> Result<String, String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() || trimmed.len() > 64 {
        return Err("Unknown tip identifier.".to_string());
    }
    if !trimmed
        .chars()
        .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
    {
        return Err("Unknown tip identifier.".to_string());
    }
    Ok(trimmed.to_string())
}

pub(crate) fn validate_ageing_days(days: i64) -> Result<i64, String> {
    if !(1..=3650).contains(&days) {
        return Err("Please pick a number of days between 1 and 3,650.".to_string());
    }
    Ok(days)
}

fn is_safe_export_target(path: &Path) -> bool {
    let ext_ok = path
        .extension()
        .and_then(|e| e.to_str())
        .map(|e| matches!(e.to_ascii_lowercase().as_str(), "md" | "txt"))
        .unwrap_or(false);
    ext_ok && path.file_name().is_some()
}

fn is_safe_portable_target(path: &Path) -> bool {
    let ext_ok = path
        .extension()
        .and_then(|e| e.to_str())
        .map(|e| e.eq_ignore_ascii_case(PORTABLE_FILE_EXTENSION))
        .unwrap_or(false);
    ext_ok && path.file_name().is_some()
}

fn is_safe_notebook_directory(dir: &Path) -> bool {
    dir.parent().is_some() && dir.is_dir()
}

#[tauri::command]
fn get_notebook_health(state: State<'_, AppState>) -> Result<NotebookHealth, String> {
    let slot = state.slot.lock().map_err(map_lock_err)?;
    match &*slot {
        NotebookSlot::Ready(nb) => Ok(Notebook::healthy_status(nb.data_dir())),
        NotebookSlot::NeedsRecovery { data_dir, health } => {
            let backups = Notebook::list_valid_backups(data_dir);
            let mut refreshed = health.clone();
            refreshed.has_backup = !backups.is_empty();
            refreshed.latest_backup_label = backups.first().map(|(_, l)| l.clone());
            Ok(refreshed)
        }
    }
}

#[tauri::command]
fn restore_notebook_backup(state: State<'_, AppState>) -> Result<NotebookHealth, String> {
    let mut slot = state.slot.lock().map_err(map_lock_err)?;
    let dir = slot.data_dir().to_path_buf();
    let nb = Notebook::restore_from_latest_backup(&dir).map_err(map_stash_err)?;
    let health = Notebook::healthy_status(nb.data_dir());
    *slot = NotebookSlot::Ready(nb);
    Ok(health)
}

#[tauri::command]
fn start_fresh_notebook(state: State<'_, AppState>) -> Result<NotebookHealth, String> {
    let mut slot = state.slot.lock().map_err(map_lock_err)?;
    let dir = slot.data_dir().to_path_buf();
    let nb = Notebook::start_fresh_after_corruption(&dir).map_err(map_stash_err)?;
    let health = Notebook::healthy_status(nb.data_dir());
    *slot = NotebookSlot::Ready(nb);
    Ok(health)
}

#[tauri::command]
fn retry_open_notebook(state: State<'_, AppState>) -> Result<NotebookHealth, String> {
    let mut slot = state.slot.lock().map_err(map_lock_err)?;
    let dir = slot.data_dir().to_path_buf();
    *slot = NotebookSlot::open_dir(dir.clone());
    match &*slot {
        NotebookSlot::Ready(nb) => Ok(Notebook::healthy_status(nb.data_dir())),
        NotebookSlot::NeedsRecovery { health, .. } => Ok(health.clone()),
    }
}

#[tauri::command]
fn create_daily_backup_now(state: State<'_, AppState>) -> Result<NotebookHealth, String> {
    let slot = state.slot.lock().map_err(map_lock_err)?;
    let nb = slot.require_ready()?;
    nb.write_fresh_daily_backup_at(Utc::now())
        .map_err(map_stash_err)?;
    Ok(Notebook::healthy_status(nb.data_dir()))
}

#[tauri::command]
fn get_today_summary(state: State<'_, AppState>) -> Result<TodaySummary, String> {
    let slot = state.slot.lock().map_err(map_lock_err)?;
    let nb = slot.require_ready()?;
    nb.today_summary().map_err(map_stash_err)
}

#[tauri::command]
fn list_memories(
    state: State<'_, AppState>,
    filter: MemoryFilter,
    query: Option<String>,
) -> Result<Vec<Memory>, String> {
    let clean_query = validate_optional_text(query.as_deref(), "search box", MAX_QUESTION_CHARS)?;
    let slot = state.slot.lock().map_err(map_lock_err)?;
    let nb = slot.require_ready()?;
    nb.list_memories(filter, clean_query.as_deref())
        .map_err(map_stash_err)
}

#[tauri::command]
fn remember_memory(
    state: State<'_, AppState>,
    text: String,
    source: String,
    replaces_id: Option<String>,
) -> Result<Memory, String> {
    let clean_text = validate_required_text(&text, "memory", MAX_MEMORY_CHARS)?;
    let clean_source =
        validate_required_text(&source, "where this came from", MAX_SHORT_LABEL_CHARS)?;
    let clean_replaces = match replaces_id {
        Some(ref r) if !r.trim().is_empty() => Some(validate_id(r, "memory link")?),
        _ => None,
    };
    let slot = state.slot.lock().map_err(map_lock_err)?;
    let nb = slot.require_ready()?;
    nb.remember(&clean_text, &clean_source, clean_replaces)
        .map_err(map_stash_err)
}

#[tauri::command]
fn confirm_memory(state: State<'_, AppState>, id: String) -> Result<Memory, String> {
    let clean_id = validate_id(&id, "memory")?;
    let slot = state.slot.lock().map_err(map_lock_err)?;
    let nb = slot.require_ready()?;
    nb.confirm(&clean_id).map_err(map_stash_err)
}

#[tauri::command]
fn correct_memory(
    state: State<'_, AppState>,
    id: String,
    new_text: String,
    source: Option<String>,
) -> Result<Memory, String> {
    let clean_id = validate_id(&id, "memory")?;
    let clean_text = validate_required_text(&new_text, "updated memory", MAX_MEMORY_CHARS)?;
    let clean_source =
        validate_optional_text(source.as_deref(), "where this came from", MAX_SHORT_LABEL_CHARS)?;
    let slot = state.slot.lock().map_err(map_lock_err)?;
    let nb = slot.require_ready()?;
    nb.correct(&clean_id, &clean_text, clean_source.as_deref())
        .map_err(map_stash_err)
}

#[tauri::command]
fn forget_memory(state: State<'_, AppState>, id: String) -> Result<bool, String> {
    let clean_id = validate_id(&id, "memory")?;
    let slot = state.slot.lock().map_err(map_lock_err)?;
    let nb = slot.require_ready()?;
    nb.forget(&clean_id).map_err(map_stash_err)
}

#[tauri::command]
fn restore_memory(state: State<'_, AppState>, id: String) -> Result<Memory, String> {
    let clean_id = validate_id(&id, "memory")?;
    let slot = state.slot.lock().map_err(map_lock_err)?;
    let nb = slot.require_ready()?;
    nb.restore(&clean_id).map_err(map_stash_err)
}

#[tauri::command]
fn preview_import_memories(
    state: State<'_, AppState>,
    raw_text: String,
) -> Result<ImportPreview, String> {
    let clean_raw =
        validate_required_text(&raw_text, "pasted memories", MAX_IMPORT_PASTE_CHARS)?;
    let slot = state.slot.lock().map_err(map_lock_err)?;
    let nb = slot.require_ready()?;
    nb.preview_import(&clean_raw).map_err(map_stash_err)
}

#[tauri::command]
fn save_imported_memories(
    state: State<'_, AppState>,
    approved_texts: Vec<String>,
) -> Result<ImportCommitResult, String> {
    if approved_texts.is_empty() {
        return Err("Please keep at least one memory to save.".to_string());
    }
    if approved_texts.len() > MAX_IMPORT_PROPOSALS {
        return Err(format!(
            "Please save at most {MAX_IMPORT_PROPOSALS} imported memories at a time."
        ));
    }
    let mut cleaned = Vec::with_capacity(approved_texts.len());
    for item in &approved_texts {
        cleaned.push(validate_required_text(item, "imported memory", MAX_MEMORY_CHARS)?);
    }
    let slot = state.slot.lock().map_err(map_lock_err)?;
    let nb = slot.require_ready()?;
    nb.save_imported_memories(&cleaned).map_err(map_stash_err)
}

#[tauri::command]
fn ask_librarian(state: State<'_, AppState>, question: String) -> Result<AskResult, String> {
    let clean_question = validate_required_text(&question, "question", MAX_QUESTION_CHARS)?;
    let slot = state.slot.lock().map_err(map_lock_err)?;
    let nb = slot.require_ready()?;
    nb.ask(&clean_question).map_err(map_stash_err)
}

#[tauri::command]
fn get_settings(state: State<'_, AppState>) -> Result<AppSettings, String> {
    let slot = state.slot.lock().map_err(map_lock_err)?;
    let nb = slot.require_ready()?;
    nb.get_settings().map_err(map_stash_err)
}

#[tauri::command]
fn update_ageing_days(state: State<'_, AppState>, days: i64) -> Result<AppSettings, String> {
    let valid_days = validate_ageing_days(days)?;
    let slot = state.slot.lock().map_err(map_lock_err)?;
    let nb = slot.require_ready()?;
    nb.set_ageing_days(valid_days).map_err(map_stash_err)?;
    nb.get_settings().map_err(map_stash_err)
}

#[tauri::command]
fn update_search_mode(state: State<'_, AppState>, mode: SearchMode) -> Result<AppSettings, String> {
    let slot = state.slot.lock().map_err(map_lock_err)?;
    let nb = slot.require_ready()?;
    nb.set_search_mode(mode).map_err(map_stash_err)?;
    nb.get_settings().map_err(map_stash_err)
}

#[tauri::command]
fn update_text_size(
    state: State<'_, AppState>,
    text_size: TextSize,
) -> Result<AppSettings, String> {
    let slot = state.slot.lock().map_err(map_lock_err)?;
    let nb = slot.require_ready()?;
    nb.set_text_size(text_size).map_err(map_stash_err)?;
    nb.get_settings().map_err(map_stash_err)
}

#[tauri::command]
fn update_show_more(
    state: State<'_, AppState>,
    enabled: bool,
) -> Result<AppSettings, String> {
    let slot = state.slot.lock().map_err(map_lock_err)?;
    let nb = slot.require_ready()?;
    nb.set_show_more(enabled).map_err(map_stash_err)?;
    nb.get_settings().map_err(map_stash_err)
}

#[tauri::command]
fn list_notes(
    state: State<'_, AppState>,
    filter: Option<String>,
    folder: Option<String>,
    project: Option<String>,
    query: Option<String>,
) -> Result<Vec<NoteSummary>, String> {
    let parsed_filter = NoteFilter::parse(filter.as_deref());
    let clean_folder = validate_optional_text(folder.as_deref(), "folder", MAX_NOTE_PATH_CHARS)?;
    let clean_project =
        validate_optional_text(project.as_deref(), "project", MAX_SHORT_LABEL_CHARS)?;
    let clean_query = validate_optional_text(query.as_deref(), "search box", MAX_QUESTION_CHARS)?;
    let slot = state.slot.lock().map_err(map_lock_err)?;
    let nb = slot.require_ready()?;
    nb.list_notes(
        parsed_filter,
        clean_folder.as_deref(),
        clean_project.as_deref(),
        clean_query.as_deref(),
    )
    .map_err(map_stash_err)
}

#[tauri::command]
fn list_note_folders(state: State<'_, AppState>) -> Result<Vec<String>, String> {
    let slot = state.slot.lock().map_err(map_lock_err)?;
    let nb = slot.require_ready()?;
    nb.list_note_folders().map_err(map_stash_err)
}

#[tauri::command]
fn get_note(state: State<'_, AppState>, path: String) -> Result<NoteDocument, String> {
    let clean_path = validate_relative_note_path(&path).map_err(map_stash_err)?;
    let slot = state.slot.lock().map_err(map_lock_err)?;
    let nb = slot.require_ready()?;
    nb.get_note(&clean_path)
        .map_err(map_stash_err)?
        .ok_or_else(|| "That note could not be found.".to_string())
}

#[tauri::command]
fn save_note(
    state: State<'_, AppState>,
    path: String,
    title: Option<String>,
    body: String,
    project: Option<String>,
    tags: Option<Vec<String>>,
    trust: Option<String>,
    replaced_by: Option<String>,
) -> Result<NoteDocument, String> {
    let clean_path = validate_relative_note_path(&path).map_err(map_stash_err)?;
    let clean_title = validate_optional_text(title.as_deref(), "note title", MAX_NOTE_TITLE_CHARS)?;
    if has_disallowed_control_chars(&body) {
        return Err("Please remove unsupported control characters from your note.".to_string());
    }
    if body.chars().count() > MAX_NOTE_CHARS {
        return Err(format!(
            "That note is too large. Please keep notes under {MAX_NOTE_CHARS} characters."
        ));
    }
    let clean_project =
        validate_optional_text(project.as_deref(), "project name", MAX_SHORT_LABEL_CHARS)?;
    let clean_tags = match tags {
        Some(list) => {
            if list.len() > 32 {
                return Err("Please use at most 32 tags on a note.".to_string());
            }
            let mut out = Vec::new();
            for item in list {
                if let Some(t) = validate_optional_text(Some(&item), "tag", 60)? {
                    out.push(t);
                }
            }
            Some(out)
        }
        None => None,
    };
    let parsed_trust = trust.as_deref().map(NoteTrust::parse);
    let clean_replaced_by = match replaced_by {
        Some(ref r) if !r.trim().is_empty() => {
            Some(validate_relative_note_path(r).map_err(map_stash_err)?)
        }
        _ => None,
    };

    let slot = state.slot.lock().map_err(map_lock_err)?;
    let nb = slot.require_ready()?;
    nb.save_note(SaveNoteInput {
        path: clean_path,
        title: clean_title,
        body,
        project: clean_project,
        tags: clean_tags,
        source: None,
        trust: parsed_trust,
        replaced_by: clean_replaced_by,
        goal: None,
        status: None,
        next_step: None,
        privacy: None,
    })
    .map_err(map_stash_err)
}

#[tauri::command]
fn set_note_trust(
    state: State<'_, AppState>,
    path: String,
    trust: String,
) -> Result<NoteDocument, String> {
    let clean_path = validate_relative_note_path(&path).map_err(map_stash_err)?;
    let parsed_trust = NoteTrust::parse(&trust);
    let slot = state.slot.lock().map_err(map_lock_err)?;
    let nb = slot.require_ready()?;
    nb.set_note_trust(&clean_path, parsed_trust)
        .map_err(map_stash_err)
}

#[tauri::command]
fn forget_note(state: State<'_, AppState>, path: String) -> Result<ForgottenNoteSummary, String> {
    let clean_path = validate_relative_note_path(&path).map_err(map_stash_err)?;
    let slot = state.slot.lock().map_err(map_lock_err)?;
    let nb = slot.require_ready()?;
    nb.forget_note(&clean_path).map_err(map_stash_err)
}

#[tauri::command]
fn restore_forgotten_note(
    state: State<'_, AppState>,
    trash_id: String,
) -> Result<NoteDocument, String> {
    let clean_id = validate_id(&trash_id, "forgotten note")?;
    let slot = state.slot.lock().map_err(map_lock_err)?;
    let nb = slot.require_ready()?;
    nb.restore_forgotten_note(&clean_id).map_err(map_stash_err)
}

#[tauri::command]
fn list_forgotten_notes(state: State<'_, AppState>) -> Result<Vec<ForgottenNoteSummary>, String> {
    let slot = state.slot.lock().map_err(map_lock_err)?;
    let nb = slot.require_ready()?;
    nb.list_forgotten_notes().map_err(map_stash_err)
}

#[tauri::command]
fn resolve_ai_note_proposal(
    state: State<'_, AppState>,
    path: String,
    accept: bool,
) -> Result<NoteDocument, String> {
    let clean_path = validate_relative_note_path(&path).map_err(map_stash_err)?;
    let slot = state.slot.lock().map_err(map_lock_err)?;
    let nb = slot.require_ready()?;
    nb.resolve_ai_note_proposal_at(&clean_path, accept, Utc::now())
        .map_err(map_stash_err)
}

#[tauri::command]
fn rebuild_notes_index(state: State<'_, AppState>) -> Result<usize, String> {
    let slot = state.slot.lock().map_err(map_lock_err)?;
    let nb = slot.require_ready()?;
    nb.rebuild_notes_index().map_err(map_stash_err)
}

#[tauri::command]
fn list_projects(state: State<'_, AppState>) -> Result<Vec<ProjectSummary>, String> {
    let slot = state.slot.lock().map_err(map_lock_err)?;
    let nb = slot.require_ready()?;
    nb.list_projects().map_err(map_stash_err)
}

#[tauri::command]
fn get_project_detail(
    state: State<'_, AppState>,
    name: String,
    record_view: Option<bool>,
) -> Result<ProjectDetail, String> {
    let clean_name = validate_required_text(&name, "project name", MAX_SHORT_LABEL_CHARS)?;
    let slot = state.slot.lock().map_err(map_lock_err)?;
    let nb = slot.require_ready()?;
    nb.get_project_detail_at(&clean_name, record_view.unwrap_or(true), Utc::now())
        .map_err(map_stash_err)
}

#[tauri::command]
fn save_project_overview(
    state: State<'_, AppState>,
    name: String,
    goal: String,
    status: String,
    next_step: String,
    body: Option<String>,
) -> Result<ProjectDetail, String> {
    let clean_name = validate_required_text(&name, "project name", MAX_SHORT_LABEL_CHARS)?;
    let clean_goal =
        validate_optional_text(Some(&goal), "project goal", MAX_NOTE_FIELD_CHARS)?.unwrap_or_default();
    let clean_status =
        validate_optional_text(Some(&status), "project status", 80)?.unwrap_or_else(|| "active".into());
    let clean_next = validate_optional_text(Some(&next_step), "next step", MAX_NOTE_FIELD_CHARS)?
        .unwrap_or_default();
    if let Some(ref b) = body {
        if has_disallowed_control_chars(b) {
            return Err("Please remove unsupported control characters from your project note.".into());
        }
        if b.chars().count() > MAX_NOTE_CHARS {
            return Err("That project note is too large.".into());
        }
    }
    let slot = state.slot.lock().map_err(map_lock_err)?;
    let nb = slot.require_ready()?;
    nb.save_project_overview_at(
        &clean_name,
        &clean_goal,
        &clean_status,
        &clean_next,
        body.as_deref(),
        Utc::now(),
    )
    .map_err(map_stash_err)
}

#[tauri::command]
async fn pick_notes_folder_dialog(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
) -> Result<Option<FolderImportPreview>, String> {
    let chosen = app
        .dialog()
        .file()
        .set_title("Choose a folder of notes to copy into your library")
        .blocking_pick_folder();

    let Some(folder_path) = chosen else {
        return Ok(None);
    };
    let source_dir = folder_path.into_path().map_err(|_| {
        "Could not read that folder. Please choose a normal folder on your computer.".to_string()
    })?;

    let preview = preview_notes_folder_import(&source_dir).map_err(map_stash_err)?;
    {
        let mut pending = state.pending_import_folder.lock().map_err(map_lock_err)?;
        *pending = Some(source_dir);
    }
    Ok(Some(preview))
}

#[tauri::command]
fn start_notes_folder_import(state: State<'_, AppState>) -> Result<FolderImportProgress, String> {
    {
        let cur = state.folder_import_progress.lock().map_err(map_lock_err)?;
        if cur.running {
            return Ok(cur.clone());
        }
    }

    let source_dir = {
        let pending = state.pending_import_folder.lock().map_err(map_lock_err)?;
        pending.clone().ok_or_else(|| {
            "Please pick a folder of notes to preview before starting the copy.".to_string()
        })?
    };

    let data_dir = {
        let slot = state.slot.lock().map_err(map_lock_err)?;
        let _ = slot.require_ready()?;
        slot.data_dir().to_path_buf()
    };

    state.folder_import_cancel.store(false, Ordering::Relaxed);
    let initial = FolderImportProgress {
        running: true,
        cancelled: false,
        finished: false,
        processed: 0,
        total: 0,
        copied_notes: 0,
        skipped_files: 0,
        current_label: "Starting copy...".to_string(),
        error_message: None,
    };
    {
        let mut prog = state.folder_import_progress.lock().map_err(map_lock_err)?;
        *prog = initial.clone();
    }

    let cancel_arc = Arc::clone(&state.folder_import_cancel);
    let progress_arc = Arc::clone(&state.folder_import_progress);

    std::thread::spawn(move || {
        let outcome = (|| -> stash_core::Result<stash_core::FolderImportResult> {
            let worker_nb = Notebook::open_in_dir(&data_dir)?;
            worker_nb.import_notes_folder_with_progress_at(
                &source_dir,
                Some(cancel_arc.as_ref()),
                Utc::now(),
                |done, total, label| {
                    if let Ok(mut p) = progress_arc.lock() {
                        p.processed = done;
                        p.total = total;
                        p.copied_notes = done;
                        p.current_label = label.to_string();
                    }
                },
            )
        })();

        if let Ok(mut p) = progress_arc.lock() {
            p.running = false;
            p.finished = true;
            match outcome {
                Ok(res) => {
                    p.cancelled = res.cancelled;
                    p.copied_notes = res.copied_notes;
                    p.processed = res.copied_notes;
                    p.skipped_files = res.skipped_files;
                    p.current_label = if res.cancelled {
                        "Import stopped — original folder untouched.".to_string()
                    } else {
                        "Finished copying notes.".to_string()
                    };
                }
                Err(err) => {
                    p.error_message = Some(err.friendly_message());
                    p.current_label = "Could not finish copying notes.".to_string();
                }
            }
        }
    });

    Ok(initial)
}

#[tauri::command]
fn get_notes_folder_import_progress(
    state: State<'_, AppState>,
) -> Result<FolderImportProgress, String> {
    let prog = state.folder_import_progress.lock().map_err(map_lock_err)?;
    Ok(prog.clone())
}

#[tauri::command]
fn cancel_notes_folder_import(state: State<'_, AppState>) -> Result<bool, String> {
    state.folder_import_cancel.store(true, Ordering::Relaxed);
    if let Ok(mut pending) = state.pending_import_folder.lock() {
        let _ = pending.take();
    }
    Ok(true)
}

#[tauri::command]
fn complete_onboarding(state: State<'_, AppState>, load_demo: bool) -> Result<AppSettings, String> {
    let slot = state.slot.lock().map_err(map_lock_err)?;
    let nb = slot.require_ready()?;
    if load_demo
        && nb
            .list_memories(MemoryFilter::All, None)
            .map_err(map_stash_err)?
            .is_empty()
    {
        seed_demo_notebook(nb).map_err(map_stash_err)?;
    }
    nb.set_onboarding_completed(true).map_err(map_stash_err)?;
    nb.get_settings().map_err(map_stash_err)
}

#[tauri::command]
fn dismiss_tip(state: State<'_, AppState>, tip_id: String) -> Result<AppSettings, String> {
    let clean_tip = validate_tip_id(&tip_id)?;
    let slot = state.slot.lock().map_err(map_lock_err)?;
    let nb = slot.require_ready()?;
    nb.dismiss_tip(&clean_tip).map_err(map_stash_err)?;
    nb.get_settings().map_err(map_stash_err)
}

#[tauri::command]
fn load_demo_notebook(state: State<'_, AppState>) -> Result<TodaySummary, String> {
    let slot = state.slot.lock().map_err(map_lock_err)?;
    let nb = slot.require_ready()?;
    seed_demo_notebook(nb).map_err(map_stash_err)?;
    nb.today_summary().map_err(map_stash_err)
}

#[tauri::command]
async fn export_notebook_dialog(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
) -> Result<bool, String> {
    let content = {
        let slot = state.slot.lock().map_err(map_lock_err)?;
        let nb = slot.require_ready()?;
        nb.export_markdown().map_err(map_stash_err)?
    };

    let chosen = app
        .dialog()
        .file()
        .set_title("Save a readable copy of your notebook")
        .set_file_name("my-stash-notebook.md")
        .add_filter("Readable Notebook", &["md", "txt"])
        .blocking_save_file();

    let Some(file_path) = chosen else {
        return Ok(false);
    };
    let mut target = file_path.into_path().map_err(|_| {
        "Could not use that save location. Please pick a regular folder on your computer."
            .to_string()
    })?;

    if target.extension().is_none() {
        target.set_extension("md");
    }
    if !is_safe_export_target(&target) {
        return Err("Please save the copy as a .md or .txt note file.".to_string());
    }

    fs::write(&target, content)
        .map_err(|e| StashError::Io(e).friendly_message())?;
    Ok(true)
}

#[tauri::command]
async fn save_portable_notebook_dialog(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
) -> Result<Option<String>, String> {
    let (suggested_name, bytes) = {
        let slot = state.slot.lock().map_err(map_lock_err)?;
        let nb = slot.require_ready()?;
        nb.export_portable_bundle().map_err(map_stash_err)?
    };

    let chosen = app
        .dialog()
        .file()
        .set_title("Save my notebook to move it")
        .set_file_name(&suggested_name)
        .add_filter("Portable Notebook", &[PORTABLE_FILE_EXTENSION])
        .blocking_save_file();

    let Some(file_path) = chosen else {
        return Ok(None);
    };
    let mut target = file_path.into_path().map_err(|_| {
        "Could not use that save location. Please pick a regular folder on your computer."
            .to_string()
    })?;

    if target.extension().is_none() {
        target.set_extension(PORTABLE_FILE_EXTENSION);
    }
    if !is_safe_portable_target(&target) {
        return Err(format!(
            "Please save your notebook file with the .{PORTABLE_FILE_EXTENSION} ending."
        ));
    }

    fs::write(&target, bytes).map_err(|e| StashError::Io(e).friendly_message())?;
    let clean_name = target
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or(&suggested_name)
        .to_string();
    Ok(Some(clean_name))
}

#[tauri::command]
async fn pick_portable_notebook_dialog(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
) -> Result<Option<PortableNotebookPreview>, String> {
    let chosen = app
        .dialog()
        .file()
        .set_title("Open a notebook from another computer")
        .add_filter("Portable Notebook", &[PORTABLE_FILE_EXTENSION])
        .blocking_pick_file();

    let Some(file_path) = chosen else {
        return Ok(None);
    };
    let source = file_path.into_path().map_err(|_| {
        "Could not read that location. Please choose a notebook file saved on your computer."
            .to_string()
    })?;

    let meta = fs::metadata(&source).map_err(|e| StashError::Io(e).friendly_message())?;
    if !meta.is_file() {
        return Err("Please select a saved notebook file, not a folder.".to_string());
    }
    if meta.len() > MAX_PORTABLE_BUNDLE_BYTES as u64 {
        return Err(
            "That file is too large to open safely. Please choose a notebook file saved by this app."
                .to_string(),
        );
    }

    let raw_bytes = fs::read(&source).map_err(|e| StashError::Io(e).friendly_message())?;
    let safe_label = source
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("Saved notebook");

    let preview = inspect_portable_bundle(&raw_bytes, safe_label).map_err(map_stash_err)?;

    let mut pending = state.pending_portable_bytes.lock().map_err(map_lock_err)?;
    *pending = Some(raw_bytes);
    Ok(Some(preview))
}

fn import_staged_portable(
    notebook: &Notebook,
    pending: &mut Option<Vec<u8>>,
    mode: PortableImportMode,
) -> Result<PortableImportResult, String> {
    let bytes = pending.as_deref().ok_or_else(|| {
        "Please choose a notebook file first before adding or replacing.".to_string()
    })?;
    let imported = notebook.import_portable_bundle(bytes, mode).map_err(map_stash_err)?;
    // A safe refusal must leave the selected file available for another choice.
    *pending = None;
    Ok(imported)
}

#[tauri::command]
fn apply_portable_notebook(
    state: State<'_, AppState>,
    mode: String,
) -> Result<PortableImportResult, String> {
    let parsed_mode = PortableImportMode::parse(&mode).map_err(map_stash_err)?;
    let mut pending = state.pending_portable_bytes.lock().map_err(map_lock_err)?;
    let slot = state.slot.lock().map_err(map_lock_err)?;
    let nb = slot.require_ready()?;
    import_staged_portable(nb, &mut pending, parsed_mode)
}

#[tauri::command]
fn cancel_portable_notebook(state: State<'_, AppState>) -> Result<(), String> {
    let mut pending = state.pending_portable_bytes.lock().map_err(map_lock_err)?;
    *pending = None;
    Ok(())
}

#[tauri::command]
fn delete_everything(state: State<'_, AppState>) -> Result<(), String> {
    let slot = state.slot.lock().map_err(map_lock_err)?;
    let nb = slot.require_ready()?;
    nb.delete_everything().map_err(map_stash_err)
}

#[tauri::command]
fn open_data_folder(state: State<'_, AppState>) -> Result<(), String> {
    let dir = {
        let slot = state.slot.lock().map_err(map_lock_err)?;
        slot.data_dir().to_path_buf()
    };
    if !dir.is_dir() {
        return Err("Your notebook folder is not ready yet.".to_string());
    }

    #[cfg(target_os = "windows")]
    let spawn_res = Command::new("explorer.exe").arg(&dir).spawn();
    #[cfg(target_os = "macos")]
    let spawn_res = Command::new("open").arg(&dir).spawn();
    #[cfg(all(not(target_os = "windows"), not(target_os = "macos")))]
    let spawn_res = Command::new("xdg-open").arg(&dir).spawn();

    spawn_res
        .map(|_| ())
        .map_err(|_| "Could not open your notebook folder right now.".to_string())
}

fn switch_notebook_folder(
    state: &State<'_, AppState>,
    new_dir: Option<&Path>,
) -> Result<AppSettings, String> {
    let mut slot = state.slot.lock().map_err(map_lock_err)?;
    let target_dir = match new_dir {
        Some(dir) => notebook_folder_inside(dir),
        None => Notebook::default_app_data_dir().map_err(map_stash_err)?,
    };
    // The app and the AI connector only move over once the copy is complete and opens cleanly.
    if !target_dir.join(DB_FILENAME).exists() {
        slot.require_ready()?.copy_to_folder(&target_dir).map_err(map_stash_err)?;
    }
    let nb = Notebook::open_in_dir(&target_dir).map_err(map_stash_err)?;
    Notebook::set_custom_data_dir(new_dir.map(|_| target_dir.as_path())).map_err(map_stash_err)?;
    let settings = nb.get_settings().map_err(map_stash_err)?;
    *slot = NotebookSlot::Ready(nb);
    Ok(settings)
}

/// A folder that already holds other files gets its own subfolder, so Stash never treats
/// someone's existing `Notes` folder as its own (and never erases it later).
fn notebook_folder_inside(chosen: &Path) -> PathBuf {
    let is_empty = fs::read_dir(chosen).map(|mut d| d.next().is_none()).unwrap_or(false);
    if is_empty || chosen.join(DB_FILENAME).exists() {
        chosen.to_path_buf()
    } else {
        chosen.join("Stash Notebook")
    }
}

#[tauri::command]
async fn choose_data_folder_dialog(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
) -> Result<Option<AppSettings>, String> {
    let chosen = app
        .dialog()
        .file()
        .set_title("Choose a folder for your notebook")
        .blocking_pick_folder();

    let Some(folder) = chosen else {
        return Ok(None);
    };
    let dir = folder
        .into_path()
        .map_err(|_| "Please pick a regular folder on this computer.".to_string())?;

    if !is_safe_notebook_directory(&dir) {
        return Err(
            "Please pick a dedicated subfolder rather than the top-level drive itself.".to_string(),
        );
    }

    switch_notebook_folder(&state, Some(&dir)).map(Some)
}

#[tauri::command]
fn reset_data_folder(state: State<'_, AppState>) -> Result<AppSettings, String> {
    switch_notebook_folder(&state, None)
}

#[tauri::command]
fn list_handoff_notes(state: State<'_, AppState>) -> Result<Vec<HandoffNote>, String> {
    let slot = state.slot.lock().map_err(map_lock_err)?;
    let nb = slot.require_ready()?;
    nb.list_handoff_notes().map_err(map_stash_err)
}

#[tauri::command]
fn add_handoff_note(
    state: State<'_, AppState>,
    from_helper: String,
    to_helper: String,
    topic: String,
    summary: String,
    next_step: String,
) -> Result<HandoffNote, String> {
    let clean_from = validate_required_text(&from_helper, "sender helper", MAX_NOTE_FIELD_CHARS)?;
    let clean_to = validate_required_text(&to_helper, "receiving helper", MAX_NOTE_FIELD_CHARS)?;
    let clean_topic = validate_required_text(&topic, "topic", MAX_NOTE_FIELD_CHARS)?;
    let clean_summary = validate_required_text(&summary, "handoff summary", MAX_NOTE_FIELD_CHARS)?;
    let clean_next = validate_optional_text(Some(&next_step), "next step", MAX_NOTE_FIELD_CHARS)?
        .unwrap_or_default();

    let slot = state.slot.lock().map_err(map_lock_err)?;
    let nb = slot.require_ready()?;
    nb.add_handoff_note(
        &clean_from,
        &clean_to,
        &clean_topic,
        &clean_summary,
        &clean_next,
    )
    .map_err(map_stash_err)
}

#[tauri::command]
fn delete_handoff_note(state: State<'_, AppState>, id: String) -> Result<bool, String> {
    let clean_id = validate_id(&id, "handoff note")?;
    let slot = state.slot.lock().map_err(map_lock_err)?;
    let nb = slot.require_ready()?;
    nb.delete_handoff_note(&clean_id).map_err(map_stash_err)
}

#[tauri::command]
fn list_mistakes(state: State<'_, AppState>) -> Result<Vec<MistakeEntry>, String> {
    let slot = state.slot.lock().map_err(map_lock_err)?;
    let nb = slot.require_ready()?;
    nb.list_mistakes().map_err(map_stash_err)
}

#[tauri::command]
fn log_mistake(
    state: State<'_, AppState>,
    topic: String,
    helper: String,
    what_happened: String,
    what_to_do_instead: String,
) -> Result<MistakeEntry, String> {
    let clean_topic = validate_required_text(&topic, "topic", MAX_NOTE_FIELD_CHARS)?;
    let clean_helper = validate_optional_text(Some(&helper), "helper", MAX_NOTE_FIELD_CHARS)?
        .unwrap_or_else(|| "AI Helper".into());
    let clean_happened =
        validate_required_text(&what_happened, "what went wrong", MAX_NOTE_FIELD_CHARS)?;
    let clean_instead = validate_required_text(
        &what_to_do_instead,
        "what to do instead",
        MAX_NOTE_FIELD_CHARS,
    )?;

    let slot = state.slot.lock().map_err(map_lock_err)?;
    let nb = slot.require_ready()?;
    nb.log_mistake(&clean_topic, &clean_helper, &clean_happened, &clean_instead)
        .map_err(map_stash_err)
}

#[tauri::command]
fn delete_mistake(state: State<'_, AppState>, id: String) -> Result<bool, String> {
    let clean_id = validate_id(&id, "lesson")?;
    let slot = state.slot.lock().map_err(map_lock_err)?;
    let nb = slot.require_ready()?;
    nb.delete_mistake(&clean_id).map_err(map_stash_err)
}

#[tauri::command]
fn get_claude_status(state: State<'_, AppState>) -> Result<ClaudeConnectionStatus, String> {
    let path = default_claude_config_path().map_err(map_stash_err)?;
    let bin = resolve_mcp_binary_path();
    let data_dir = {
        let slot = state.slot.lock().map_err(map_lock_err)?;
        slot.data_dir().to_path_buf()
    };
    Ok(check_claude_and_helper_status(&path, &bin, &data_dir))
}

#[tauri::command]
fn connect_claude(state: State<'_, AppState>) -> Result<ClaudeConnectionStatus, String> {
    let path = default_claude_config_path().map_err(map_stash_err)?;
    let bin = resolve_mcp_binary_path();
    let data_dir = {
        let slot = state.slot.lock().map_err(map_lock_err)?;
        slot.data_dir().to_path_buf()
    };
    connect_claude_checked_at(&path, &bin, &data_dir)
        .map_err(|e| sanitize_plain_message(&e.friendly_message()))
}

#[tauri::command]
fn disconnect_claude() -> Result<ClaudeConnectionStatus, String> {
    let path = default_claude_config_path().map_err(map_stash_err)?;
    disconnect_claude_at(&path).map_err(map_stash_err)
}

#[tauri::command]
fn list_ai_app_statuses(state: State<'_, AppState>) -> Result<Vec<AiAppConnectionStatus>, String> {
    let bin = resolve_mcp_binary_path();
    let data_dir = {
        let slot = state.slot.lock().map_err(map_lock_err)?;
        slot.data_dir().to_path_buf()
    };
    let (helper_ready, helper_msg) = match verify_ai_helper_starts(&bin, &data_dir) {
        Ok(()) => (true, Some("AI helper is ready on this computer.".to_string())),
        Err(err) => (false, Some(err.friendly_message())),
    };

    let mut out = Vec::with_capacity(AiAppId::ALL_ONE_CLICK.len());
    for app in AiAppId::ALL_ONE_CLICK {
        let path = default_ai_app_config_path(app).map_err(map_stash_err)?;
        let mut st = check_ai_app_status_at(app, &path);
        st.ai_helper_ready = helper_ready;
        st.ai_helper_message = helper_msg.clone();
        out.push(st);
    }
    Ok(out)
}

#[tauri::command]
fn connect_ai_app(
    state: State<'_, AppState>,
    app_id: String,
) -> Result<AiAppConnectionStatus, String> {
    let parsed_app = AiAppId::parse(&app_id).map_err(map_stash_err)?;
    let path = default_ai_app_config_path(parsed_app).map_err(map_stash_err)?;
    let bin = resolve_mcp_binary_path();
    let data_dir = {
        let slot = state.slot.lock().map_err(map_lock_err)?;
        slot.data_dir().to_path_buf()
    };
    connect_ai_app_checked_at(parsed_app, &path, &bin, &data_dir)
        .map_err(|e| sanitize_plain_message(&e.friendly_message()))
}

#[tauri::command]
fn disconnect_ai_app(app_id: String) -> Result<AiAppConnectionStatus, String> {
    let parsed_app = AiAppId::parse(&app_id).map_err(map_stash_err)?;
    let path = default_ai_app_config_path(parsed_app).map_err(map_stash_err)?;
    disconnect_ai_app_at(parsed_app, &path).map_err(map_stash_err)
}

#[tauri::command]
fn build_manual_ai_settings(target_app: String) -> Result<String, String> {
    let bin = resolve_mcp_binary_path();
    build_manual_ai_settings_snippet(&target_app, &bin).map_err(map_stash_err)
}

#[tauri::command]
fn get_starter_crew() -> Vec<CrewHelper> {
    starter_crew()
}

#[tauri::command]
fn build_chatgpt_starter_note(state: State<'_, AppState>) -> Result<String, String> {
    let slot = state.slot.lock().map_err(map_lock_err)?;
    let nb = slot.require_ready()?;
    let active = nb
        .list_memories(MemoryFilter::Active, None)
        .map_err(map_stash_err)?;
    let mistakes = nb.list_mistakes().map_err(map_stash_err)?;

    let mut out = String::new();
    out.push_str("Here are my personal notes from my Stash notebook.\n");
    out.push_str("Please follow these simple honesty rules:\n");
    out.push_str("- Say \"I know this\" for green notes and \"I think this\" for yellow notes.\n");
    out.push_str(
        "- If something is not listed here, say \"I don't know that yet\" and ask me. Never guess.\n\n",
    );

    if active.is_empty() {
        out.push_str("(No notes saved yet — ask me what I'd like you to remember!)\n");
    } else {
        out.push_str("My Notebook Notes:\n");
        for mem in active.iter().take(20) {
            out.push_str(&format!(
                "- [{}] {} (From: {}, {})\n",
                mem.plain_label, mem.text, mem.source, mem.age_text
            ));
        }
    }

    if !mistakes.is_empty() {
        out.push_str("\nLessons to keep in mind:\n");
        for m in mistakes.iter().take(5) {
            out.push_str(&format!("- {}: {}\n", m.topic, m.what_to_do_instead));
        }
    }

    Ok(out)
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let slot = NotebookSlot::open_default();

    let builder = tauri::Builder::default().plugin(tauri_plugin_dialog::init());
    let builder = updater::attach_updater_if_configured(builder);

    builder
        .setup(|app| {
            if let Some(win) = tauri::Manager::get_webview_window(app, "main") {
                let _ = win.set_title(&stash_core::brand().window_title);
            }
            Ok(())
        })
        .manage(AppState {
            slot: Mutex::new(slot),
            pending_portable_bytes: Mutex::new(None),
            pending_import_folder: Mutex::new(None),
            folder_import_cancel: Arc::new(AtomicBool::new(false)),
            folder_import_progress: Arc::new(Mutex::new(FolderImportProgress {
                running: false,
                cancelled: false,
                finished: false,
                processed: 0,
                total: 0,
                copied_notes: 0,
                skipped_files: 0,
                current_label: String::new(),
                error_message: None,
            })),
        })
        .invoke_handler(tauri::generate_handler![
            team_commands::team_list_helpers,
            team_commands::team_update_helper,
            team_commands::team_list_messages,
            team_commands::team_post_message,
            team_commands::team_mark_thread_read,
            team_commands::team_mark_done,
            team_commands::team_remove_message,
            team_commands::team_restore_message,
            team_commands::proof_list_claims,
            team_commands::proof_add_claim,
            team_commands::proof_set_status,
            team_commands::proof_resolve_verdict,
            team_commands::proof_remove_claim,
            team_commands::proof_restore_claim,
            team_commands::donot_list,
            team_commands::donot_add,
            team_commands::donot_decide,
            team_commands::donot_remove,
            team_commands::donot_restore,
            team_commands::checks_run,
            team_commands::checks_dismiss,
            team_commands::checks_review_list,
            round7_commands::capture_get_settings,
            round7_commands::capture_pick_folder_dialog,
            round7_commands::capture_use_default_folder,
            round7_commands::capture_set_auto,
            round7_commands::capture_file_now,
            round7_commands::capture_file_if_due,
            round7_commands::capture_open_folder,
            round7_commands::skills_list,
            round7_commands::skills_get,
            round7_commands::skills_save,
            round7_commands::skills_approve,
            round7_commands::skills_delete,
            round7_commands::skills_export_dialog,
            round7_commands::set_note_privacy,
            round7_commands::count_secrets_in_text,
            get_notebook_health,
            restore_notebook_backup,
            start_fresh_notebook,
            retry_open_notebook,
            create_daily_backup_now,
            get_today_summary,
            list_memories,
            remember_memory,
            confirm_memory,
            correct_memory,
            forget_memory,
            restore_memory,
            preview_import_memories,
            save_imported_memories,
            ask_librarian,
            get_settings,
            update_ageing_days,
            update_search_mode,
            update_text_size,
            update_show_more,
            list_notes,
            list_note_folders,
            get_note,
            save_note,
            set_note_trust,
            forget_note,
            restore_forgotten_note,
            list_forgotten_notes,
            resolve_ai_note_proposal,
            rebuild_notes_index,
            list_projects,
            get_project_detail,
            save_project_overview,
            pick_notes_folder_dialog,
            start_notes_folder_import,
            get_notes_folder_import_progress,
            cancel_notes_folder_import,
            complete_onboarding,
            dismiss_tip,
            load_demo_notebook,
            export_notebook_dialog,
            save_portable_notebook_dialog,
            pick_portable_notebook_dialog,
            apply_portable_notebook,
            cancel_portable_notebook,
            delete_everything,
            open_data_folder,
            choose_data_folder_dialog,
            reset_data_folder,
            list_handoff_notes,
            add_handoff_note,
            delete_handoff_note,
            list_mistakes,
            log_mistake,
            delete_mistake,
            get_claude_status,
            connect_claude,
            disconnect_claude,
            list_ai_app_statuses,
            connect_ai_app,
            disconnect_ai_app,
            build_manual_ai_settings,
            get_starter_crew,
            build_chatgpt_starter_note,
        ])
        .run(tauri::generate_context!())
        .expect("error while running Stash");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_folder_with_other_files_gets_its_own_notebook_subfolder() {
        let root = std::env::temp_dir().join(format!("stash-folder-choice-{}", std::process::id()));
        fs::create_dir_all(root.join("empty")).unwrap();
        fs::create_dir_all(root.join("used/Notes")).unwrap();
        fs::create_dir_all(root.join("ours")).unwrap();
        fs::write(root.join("ours").join(DB_FILENAME), b"x").unwrap();
        assert_eq!(notebook_folder_inside(&root.join("empty")), root.join("empty"));
        assert_eq!(notebook_folder_inside(&root.join("used")), root.join("used/Stash Notebook"));
        assert_eq!(notebook_folder_inside(&root.join("ours")), root.join("ours"));
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn refused_add_keeps_the_selected_file_for_replace() {
        let root = std::env::temp_dir().join(format!("stash-portable-retry-{}-{}", std::process::id(), std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
        assert!(root.starts_with(std::env::temp_dir()));
        for (folder, content) in [("source", "# Incoming\n\nNew plan."), ("destination", "# Local\n\nKeep this until replacement succeeds.")] {
            fs::create_dir_all(root.join(folder).join("Notes")).unwrap();
            fs::write(root.join(folder).join("Notes/Plan.md"), content).unwrap();
        }
        let source = Notebook::open_in_dir(&root.join("source")).unwrap();
        let destination = Notebook::open_in_dir(&root.join("destination")).unwrap();
        let mut pending = Some(source.export_portable_bundle().unwrap().1);
        assert!(import_staged_portable(&destination, &mut pending, PortableImportMode::Add).is_err());
        assert!(pending.is_some());
        assert!(fs::read_to_string(destination.notes_dir().join("Plan.md")).unwrap().contains("Keep this"));
        assert!(import_staged_portable(&destination, &mut pending, PortableImportMode::Replace).is_ok());
        assert!(pending.is_none());
        assert!(fs::read_to_string(destination.notes_dir().join("Plan.md")).unwrap().contains("New plan"));
        drop(source); drop(destination);
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn command_validators_reject_malformed_and_oversized_inputs() {
        assert!(validate_id("550e8400-e29b-41d4-a716-446655440000", "memory").is_ok());
        assert!(validate_id("", "memory").is_err());
        assert!(validate_id("../etc/passwd", "memory").is_err());
        assert!(validate_id(&"a".repeat(80), "memory").is_err());

        assert!(validate_required_text("Hello garden", "memory", MAX_MEMORY_CHARS).is_ok());
        assert!(validate_required_text("bad\0nul", "memory", MAX_MEMORY_CHARS).is_err());
        assert!(
            validate_required_text(&"x".repeat(MAX_MEMORY_CHARS + 1), "memory", MAX_MEMORY_CHARS)
                .is_err()
        );
        assert!(validate_required_text(
            &"q".repeat(MAX_QUESTION_CHARS + 1),
            "question",
            MAX_QUESTION_CHARS
        )
        .is_err());

        assert!(validate_tip_id("today-ask-tip").is_ok());
        assert!(validate_tip_id("BAD_TIP!").is_err());
        assert!(validate_ageing_days(90).is_ok());
        assert!(validate_ageing_days(0).is_err());
        assert!(validate_ageing_days(5000).is_err());

        assert!(is_safe_export_target(Path::new("notes.md")));
        assert!(is_safe_export_target(Path::new("notes.txt")));
        assert!(!is_safe_export_target(Path::new("script.exe")));
        assert!(!is_safe_export_target(Path::new("script.bat")));
    }
}
