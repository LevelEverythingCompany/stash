//! Round 6 app commands: the Team board, the Proof board and Checks.
//! Everything here is the user acting in the app, so it may confirm claims and approve rules.

use chrono::Utc;
use stash_core::{Actor, Claim, DoNot, FactFinding, HelperStatus, ReviewItem, TeamMessage};
use tauri::State;

use crate::{map_lock_err, map_stash_err, validate_id, validate_optional_text, validate_required_text, AppState};

const MAX_TEAM_TEXT: usize = 4_000;
const MAX_TEAM_SHORT: usize = 500;

fn helper_key(raw: &str) -> Result<String, String> {
    let k = raw.trim();
    if k.is_empty() || k.len() > 40 || !k.chars().all(|c| c.is_ascii_alphanumeric() || c == '-') {
        return Err("That helper name isn't valid.".into());
    }
    Ok(k.to_string())
}

macro_rules! with_nb {
    ($state:expr, |$nb:ident| $body:expr) => {{
        let slot = $state.slot.lock().map_err(map_lock_err)?;
        let $nb = slot.require_ready()?;
        $body.map_err(map_stash_err)
    }};
}

#[tauri::command]
pub fn team_list_helpers(state: State<'_, AppState>) -> Result<Vec<HelperStatus>, String> {
    with_nb!(state, |nb| nb.list_helpers_at(Utc::now()))
}

#[tauri::command]
pub fn team_update_helper(
    state: State<'_, AppState>,
    key: String,
    display_name: Option<String>,
    confirmed: Option<bool>,
    muted: Option<bool>,
) -> Result<bool, String> {
    let key = helper_key(&key)?;
    let name = match display_name {
        Some(n) => Some(validate_optional_text(Some(&n), "helper name", 80)?.unwrap_or_default()),
        None => None,
    };
    with_nb!(state, |nb| nb
        .user_update_helper(&key, name.as_deref(), confirmed, muted)
        .map(|_| true))
}

#[tauri::command]
pub fn team_list_messages(
    state: State<'_, AppState>,
    include_removed: Option<bool>,
) -> Result<Vec<TeamMessage>, String> {
    with_nb!(state, |nb| nb.list_team_messages_at(include_removed.unwrap_or(false), Utc::now()))
}

#[tauri::command]
pub fn team_post_message(
    state: State<'_, AppState>,
    to: String,
    subject: Option<String>,
    body: String,
    project: Option<String>,
    reply_to: Option<String>,
) -> Result<TeamMessage, String> {
    let body = validate_required_text(&body, "message", MAX_TEAM_TEXT)?;
    let to = validate_optional_text(Some(&to), "recipient", 80)?.unwrap_or_else(|| "everyone".into());
    let subject = validate_optional_text(subject.as_deref(), "subject", 200)?.unwrap_or_default();
    let project = validate_optional_text(project.as_deref(), "project name", 200)?;
    let reply_to = match reply_to.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        Some(id) => Some(validate_id(id, "message")?),
        None => None,
    };
    let now = Utc::now();
    with_nb!(state, |nb| {
        let to_target = if reply_to.is_some() && to == "everyone" { String::new() } else { to.clone() };
        nb.post_message_at(&Actor::User, &to_target, &subject, &body, project.as_deref(), false, reply_to.as_deref(), now)
            .and_then(|m| nb.mark_thread_read_by_user_at(&m.thread_id, now).map(|_| m))
    })
}

#[tauri::command]
pub fn team_mark_thread_read(state: State<'_, AppState>, thread_id: String) -> Result<bool, String> {
    let id = validate_id(&thread_id, "conversation")?;
    with_nb!(state, |nb| nb.mark_thread_read_by_user_at(&id, Utc::now()).map(|_| true))
}

#[tauri::command]
pub fn team_mark_done(state: State<'_, AppState>, id: String) -> Result<TeamMessage, String> {
    let id = validate_id(&id, "message")?;
    with_nb!(state, |nb| nb.mark_message_done_at(&Actor::User, &id, Utc::now()))
}

#[tauri::command]
pub fn team_remove_message(state: State<'_, AppState>, id: String) -> Result<bool, String> {
    let id = validate_id(&id, "message")?;
    with_nb!(state, |nb| nb.remove_team_message_at(&id, Utc::now()).map(|_| true))
}

#[tauri::command]
pub fn team_restore_message(state: State<'_, AppState>, id: String) -> Result<bool, String> {
    let id = validate_id(&id, "message")?;
    with_nb!(state, |nb| nb.restore_team_message(&id).map(|_| true))
}

#[tauri::command]
pub fn proof_list_claims(state: State<'_, AppState>, include_removed: Option<bool>) -> Result<Vec<Claim>, String> {
    with_nb!(state, |nb| nb.list_claims_at(None, include_removed.unwrap_or(false), Utc::now()))
}

#[tauri::command]
pub fn proof_add_claim(state: State<'_, AppState>, text: String, project: Option<String>) -> Result<Claim, String> {
    let text = validate_required_text(&text, "claim", MAX_TEAM_SHORT)?;
    let project = validate_optional_text(project.as_deref(), "project name", 200)?;
    with_nb!(state, |nb| nb.add_claim_at(&Actor::User, &text, project.as_deref(), None, Utc::now()))
}

#[tauri::command]
pub fn proof_set_status(
    state: State<'_, AppState>,
    id: String,
    status: String,
    evidence: Option<String>,
) -> Result<Claim, String> {
    let id = validate_id(&id, "claim")?;
    let evidence = validate_optional_text(evidence.as_deref(), "evidence", 2_000)?;
    with_nb!(state, |nb| nb.user_set_claim_status_at(&id, &status, evidence.as_deref(), Utc::now()))
}

#[tauri::command]
pub fn proof_resolve_verdict(state: State<'_, AppState>, id: String, accept: bool) -> Result<Claim, String> {
    let id = validate_id(&id, "claim")?;
    with_nb!(state, |nb| nb.user_resolve_claim_verdict_at(&id, accept, Utc::now()))
}

#[tauri::command]
pub fn proof_remove_claim(state: State<'_, AppState>, id: String) -> Result<bool, String> {
    let id = validate_id(&id, "claim")?;
    with_nb!(state, |nb| nb.remove_claim_at(&id, Utc::now()).map(|_| true))
}

#[tauri::command]
pub fn proof_restore_claim(state: State<'_, AppState>, id: String) -> Result<bool, String> {
    let id = validate_id(&id, "claim")?;
    with_nb!(state, |nb| nb.restore_claim(&id).map(|_| true))
}

#[tauri::command]
pub fn donot_list(state: State<'_, AppState>, include_removed: Option<bool>) -> Result<Vec<DoNot>, String> {
    with_nb!(state, |nb| nb.list_do_nots_at(None, include_removed.unwrap_or(false), Utc::now()))
}

#[tauri::command]
pub fn donot_add(state: State<'_, AppState>, project: String, rule: String, reason: Option<String>) -> Result<DoNot, String> {
    let project = validate_required_text(&project, "project name", 200)?;
    let rule = validate_required_text(&rule, "rule", MAX_TEAM_SHORT)?;
    let reason = validate_optional_text(reason.as_deref(), "reason", MAX_TEAM_SHORT)?.unwrap_or_default();
    with_nb!(state, |nb| nb.add_do_not_at(&Actor::User, &project, &rule, &reason, Utc::now()))
}

#[tauri::command]
pub fn donot_decide(state: State<'_, AppState>, id: String, approve: bool) -> Result<bool, String> {
    let id = validate_id(&id, "rule")?;
    with_nb!(state, |nb| nb.user_decide_do_not_at(&id, approve, Utc::now()).map(|_| true))
}

#[tauri::command]
pub fn donot_remove(state: State<'_, AppState>, id: String) -> Result<bool, String> {
    let id = validate_id(&id, "rule")?;
    with_nb!(state, |nb| nb.remove_do_not_at(&id, Utc::now()).map(|_| true))
}

#[tauri::command]
pub fn donot_restore(state: State<'_, AppState>, id: String) -> Result<bool, String> {
    let id = validate_id(&id, "rule")?;
    with_nb!(state, |nb| nb.restore_do_not(&id).map(|_| true))
}

#[tauri::command]
pub fn checks_run(state: State<'_, AppState>, project: Option<String>) -> Result<Vec<FactFinding>, String> {
    let project = validate_optional_text(project.as_deref(), "project name", 200)?;
    with_nb!(state, |nb| nb.check_facts_at(project.as_deref(), None, Utc::now()))
}

#[tauri::command]
pub fn checks_dismiss(state: State<'_, AppState>, key: String) -> Result<bool, String> {
    let key = validate_required_text(&key, "finding", 2_000)?;
    with_nb!(state, |nb| nb.dismiss_fact_finding_at(&key, Utc::now()).map(|_| true))
}

#[tauri::command]
pub fn checks_review_list(state: State<'_, AppState>) -> Result<Vec<ReviewItem>, String> {
    with_nb!(state, |nb| nb.notes_needing_review_at(Utc::now()))
}
