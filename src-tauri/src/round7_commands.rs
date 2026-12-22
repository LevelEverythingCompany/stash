//! Round 7 app commands: the capture inbox, skills, and note privacy labels.
//! Everything here is the user acting in the app, so it may approve skills and change privacy.

use chrono::Utc;
use stash_core::{CaptureReport, CaptureSettings, NoteDocument, NotePrivacy, SkillDocument, SkillSummary};
use tauri::State;
use tauri_plugin_dialog::DialogExt;

use crate::{map_lock_err, map_stash_err, AppState};

const MAX_SECRET_CHECK_CHARS: usize = 400_000;

macro_rules! with_nb {
    ($state:expr, |$nb:ident| $body:expr) => {{
        let slot = $state.slot.lock().map_err(map_lock_err)?;
        let $nb = slot.require_ready()?;
        $body.map_err(map_stash_err)
    }};
}

fn parse_privacy(raw: &str) -> Result<NotePrivacy, String> {
    match raw.trim() {
        "normal" => Ok(NotePrivacy::Normal),
        "private" => Ok(NotePrivacy::Private),
        "needs-redaction" => Ok(NotePrivacy::NeedsRedaction),
        _ => Err("That privacy choice isn't valid.".into()),
    }
}

// --- Capture inbox ---

#[tauri::command]
pub fn capture_get_settings(state: State<'_, AppState>) -> Result<CaptureSettings, String> {
    with_nb!(state, |nb| nb.capture_settings())
}

#[tauri::command]
pub async fn capture_pick_folder_dialog(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
) -> Result<Option<CaptureSettings>, String> {
    let chosen = app
        .dialog()
        .file()
        .set_title("Choose the folder Stash should file notes from")
        .blocking_pick_folder();
    let Some(folder) = chosen else {
        return Ok(None);
    };
    let path = folder
        .into_path()
        .map_err(|_| "Could not read that folder. Please choose a normal folder on your computer.".to_string())?;
    with_nb!(state, |nb| nb.set_capture_folder(&path.display().to_string()).map(Some))
}

#[tauri::command]
pub fn capture_use_default_folder(state: State<'_, AppState>) -> Result<CaptureSettings, String> {
    with_nb!(state, |nb| nb.set_capture_folder(""))
}

#[tauri::command]
pub fn capture_set_auto(state: State<'_, AppState>, on: bool) -> Result<CaptureSettings, String> {
    with_nb!(state, |nb| nb.set_capture_auto(on).and_then(|_| nb.capture_settings()))
}

#[tauri::command]
pub fn capture_file_now(state: State<'_, AppState>) -> Result<CaptureReport, String> {
    with_nb!(state, |nb| nb.file_capture_inbox_at(Utc::now()))
}

/// Called when the app opens and once a minute while it's open; files at most every 5 minutes.
#[tauri::command]
pub fn capture_file_if_due(state: State<'_, AppState>) -> Result<Option<CaptureReport>, String> {
    let slot = state.slot.lock().map_err(map_lock_err)?;
    let Ok(nb) = slot.require_ready() else {
        return Ok(None);
    };
    // A missing folder shouldn't pop up an error every minute: the Capture screen shows it.
    Ok(nb.file_capture_inbox_if_due_at(Utc::now()).unwrap_or(None))
}

#[tauri::command]
pub fn capture_open_folder(state: State<'_, AppState>) -> Result<(), String> {
    let folder = with_nb!(state, |nb| nb.capture_folder())?.0;
    std::fs::create_dir_all(&folder).map_err(|e| format!("Couldn't open the folder: {e}"))?;
    #[cfg(windows)]
    {
        std::process::Command::new("explorer")
            .arg(&folder)
            .spawn()
            .map_err(|e| format!("Couldn't open the folder: {e}"))?;
    }
    Ok(())
}

// --- Skills ---

#[tauri::command]
pub fn skills_list(state: State<'_, AppState>) -> Result<Vec<SkillSummary>, String> {
    with_nb!(state, |nb| nb.list_skills())
}

#[tauri::command]
pub fn skills_get(state: State<'_, AppState>, name: String) -> Result<SkillDocument, String> {
    with_nb!(state, |nb| nb.get_skill(&name, false))
}

#[tauri::command]
pub fn skills_save(
    state: State<'_, AppState>,
    name: String,
    description: String,
    instructions: String,
) -> Result<SkillDocument, String> {
    with_nb!(state, |nb| nb.save_skill_at(&name, &description, &instructions, Utc::now()))
}

#[tauri::command]
pub fn skills_approve(state: State<'_, AppState>, name: String) -> Result<SkillDocument, String> {
    with_nb!(state, |nb| nb.approve_skill_at(&name, Utc::now()))
}

#[tauri::command]
pub fn skills_delete(state: State<'_, AppState>, name: String) -> Result<(), String> {
    with_nb!(state, |nb| nb.delete_skill(&name))
}

#[tauri::command]
pub async fn skills_export_dialog(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
) -> Result<Option<Vec<String>>, String> {
    let chosen = app
        .dialog()
        .file()
        .set_title("Choose where to save the skills pack")
        .blocking_pick_folder();
    let Some(folder) = chosen else {
        return Ok(None);
    };
    let path = folder
        .into_path()
        .map_err(|_| "Could not read that folder. Please choose a normal folder on your computer.".to_string())?;
    with_nb!(state, |nb| nb.export_skills_pack(&path).map(Some))
}

// --- Note privacy ---

#[tauri::command]
pub fn set_note_privacy(state: State<'_, AppState>, path: String, privacy: String) -> Result<NoteDocument, String> {
    let p = parse_privacy(&privacy)?;
    with_nb!(state, |nb| nb.set_note_privacy_at(&path, p, Utc::now()))
}

/// How many secret-looking things a note's text has (for "Mark it 'Has secrets'?").
#[tauri::command]
pub fn count_secrets_in_text(text: String) -> Result<usize, String> {
    if text.len() > MAX_SECRET_CHECK_CHARS {
        return Ok(0);
    }
    Ok(stash_core::secrets::mask_secrets(&text).1)
}
