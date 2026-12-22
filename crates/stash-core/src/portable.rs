use std::collections::{BTreeMap, HashMap, HashSet};
use std::fs;
use std::path::Path;

use chrono::{DateTime, Utc};
use rusqlite::types::{Value, ValueRef};
use rusqlite::{params, params_from_iter};
use serde::{Deserialize, Serialize};

use crate::brand::brand;
use crate::embedding::{compute_embedding, encode_embedding, word_count};
use crate::error::{Result, StashError};
use crate::import::normalize_memory_key;
use crate::models::{SearchMode, TextSize, TrustLabel};
use crate::note_archive::{FileMerge, NotesSwap};
use crate::storage::{
    check_max_chars, Notebook, StoredMemoryRow, MAX_MEMORY_CHARS, MAX_NOTE_FIELD_CHARS,
    MAX_SOURCE_CHARS,
};

pub const PORTABLE_FORMAT_V1: &str = "stash-portable-notebook-v1";
pub const PORTABLE_FORMAT_V2: &str = "stash-portable-notebook-v2";
pub const PORTABLE_FILE_EXTENSION: &str = "stashbook";
/// Holds 50,000 memories plus more than 10,000 long notes while rejecting unrelated oversized files.
pub const MAX_PORTABLE_BUNDLE_BYTES: usize = 256 * 1024 * 1024;

/// Skills and the AI team's boards: everything else the user wrote or approved that lives in the
/// database. Column names are fixed here; nothing from a file is ever used as SQL.
const LIBRARY_TABLES: &[(&str, &[&str])] = &[
    ("skills", &["name", "description", "status", "source", "proposed_by", "proposed_instructions", "updated_at"]),
    ("helpers", &["key", "reported_name", "display_name", "confirmed", "muted", "first_seen", "last_seen", "working_project", "working_on", "working_set_at"]),
    ("team_messages", &["id", "thread_id", "reply_to", "from_helper", "to_target", "subject", "body", "project", "needs_reply", "created_at", "done_at", "removed_at"]),
    ("team_message_reads", &["message_id", "reader", "read_at"]),
    ("claims", &["id", "text", "project", "note_path", "status", "evidence", "decided_at", "pending_status", "pending_evidence", "pending_by", "pending_at", "created_by", "created_at", "removed_at"]),
    ("do_nots", &["id", "project", "rule", "reason", "status", "proposed_by", "created_at", "decided_at", "removed_at"]),
    ("fact_check_dismissals", &["finding_key", "dismissed_at"]),
];
/// Columns that may be empty, columns that hold numbers, and the values a decision column may take.
/// Anything else in a file means it was damaged or altered.
const OPTIONAL_COLUMNS: &[&str] = &[
    "proposed_by", "proposed_instructions", "display_name", "working_project", "working_on", "working_set_at",
    "reply_to", "from_helper", "project", "note_path", "evidence", "decided_at", "pending_status",
    "pending_evidence", "pending_by", "pending_at", "created_by", "done_at", "removed_at",
];
const NUMBER_COLUMNS: &[&str] = &["confirmed", "muted", "needs_reply"];

fn is_expected_value(table: &str, column: &str, value: &serde_json::Value) -> bool {
    if NUMBER_COLUMNS.contains(&column) {
        return matches!(value.as_i64(), Some(0 | 1));
    }
    // A do-not always belongs to a project; for claims and messages it is optional.
    if value.is_null() {
        return OPTIONAL_COLUMNS.contains(&column) && (table, column) != ("do_nots", "project");
    }
    let Some(text) = value.as_str() else {
        return false;
    };
    match (table, column) {
        ("skills", "name") => crate::skills::normalize_skill_name(text).is_ok_and(|n| n == text),
        ("skills", "status") => matches!(text, "active" | "proposed"),
        ("do_nots", "status") => matches!(text, "active" | "proposed" | "rejected"),
        ("claims", "status") => matches!(text, "needs_proof" | "proven" | "disproved"),
        ("claims", "pending_status") => matches!(text, "proven" | "disproved"),
        (_, "id" | "key" | "message_id" | "reader" | "finding_key") => !text.trim().is_empty(),
        _ => true,
    }
}

const MAX_LIBRARY_ROWS: usize = 200_000;

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PortableLibrary {
    /// Table name -> rows, each row in the column order of `LIBRARY_TABLES`.
    pub tables: BTreeMap<String, Vec<Vec<serde_json::Value>>>,
    /// Instructions of each active skill, which live in files rather than the database.
    pub skill_instructions: BTreeMap<String, String>,
    #[serde(default)]
    pub show_more: bool,
}

fn validate_library(library: &PortableLibrary) -> Result<()> {
    let damaged = || {
        StashError::InvalidInput(
            "That notebook file has damaged skills or team items, so your current notebook was left untouched."
                .into(),
        )
    };
    for (table, rows) in &library.tables {
        let columns = LIBRARY_TABLES
            .iter()
            .find(|(name, _)| name == table)
            .map(|(_, columns)| *columns)
            .ok_or_else(damaged)?;
        let sound = |row: &Vec<serde_json::Value>| {
            row.len() == columns.len()
                && columns.iter().zip(row).all(|(c, v)| is_expected_value(table, c, v))
        };
        if rows.len() > MAX_LIBRARY_ROWS || !rows.iter().all(sound) {
            return Err(damaged());
        }
    }
    for (name, instructions) in &library.skill_instructions {
        // The name becomes a folder name, so it must already be in its safe form.
        if crate::skills::normalize_skill_name(name)? != *name
            || instructions.chars().count() > crate::skills::MAX_SKILL_INSTRUCTIONS_CHARS
        {
            return Err(damaged());
        }
    }
    Ok(())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PortableImportMode {
    Add,
    Replace,
}

impl PortableImportMode {
    pub fn parse(raw: &str) -> Result<Self> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "add" | "merge" => Ok(Self::Add),
            "replace" => Ok(Self::Replace),
            _ => Err(StashError::InvalidInput(
                "Please choose either Add to my notebook or Replace my notebook.".into(),
            )),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PortableMemoryEntry {
    pub id: String,
    pub text: String,
    pub source: String,
    pub created_at: String,
    pub updated_at: String,
    pub confirmed_at: String,
    pub stored_label: String,
    pub replaces_id: Option<String>,
    pub replaced_by_id: Option<String>,
    pub deleted_at: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PortableHandoffEntry {
    pub id: String,
    pub from_helper: String,
    pub to_helper: String,
    pub topic: String,
    pub summary: String,
    pub next_step: String,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PortableMistakeEntry {
    pub id: String,
    pub topic: String,
    pub helper: String,
    pub what_happened: String,
    pub what_to_do_instead: String,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PortableNotebookBundle {
    pub format: String,
    pub app_name: String,
    pub exported_at: String,
    pub exported_date_label: String,
    pub ageing_days: i64,
    pub search_mode: String,
    pub text_size: String,
    pub memories: Vec<PortableMemoryEntry>,
    pub handoff_notes: Vec<PortableHandoffEntry>,
    pub mistakes: Vec<PortableMistakeEntry>,
    /// V1 imports have no file snapshot. V2 preserves the complete Notes tree, including trash.
    #[serde(default)]
    pub note_files: Vec<crate::note_archive::NoteFileEntry>,
    #[serde(default)]
    pub library: Option<PortableLibrary>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PortableNotebookPreview {
    /// Skills, do-nots, claims and team messages.
    pub library_item_count: usize,
    /// Skills, rules, decided claims and confirmed helpers that Add would hold for the user's approval.
    pub approval_count: usize,
    pub note_file_count: usize,
    pub file_label: String,
    pub exported_date_label: String,
    pub oldest_note_date: Option<String>,
    pub newest_note_date: Option<String>,
    pub active_memory_count: usize,
    pub replaced_history_count: usize,
    pub forgotten_bin_count: usize,
    pub handoff_count: usize,
    pub mistake_count: usize,
    pub crew_note_count: usize,
    pub total_memory_count: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PortableImportResult {
    pub added_note_files: usize,
    pub mode: PortableImportMode,
    pub added_memories: usize,
    pub skipped_duplicates: usize,
    pub kept_newer_corrections: usize,
    pub added_crew_notes: usize,
    pub backup_created: bool,
    /// Added skills, rules, decided claims and confirmed helpers that wait for the user's approval.
    pub waiting_for_approval: usize,
}

fn table_column(table: &str, column: &str) -> Option<usize> {
    let (_, columns) = LIBRARY_TABLES.iter().find(|(name, _)| *name == table)?;
    columns.iter().position(|c| *c == column)
}

fn was_approved(table: &str, row: &[serde_json::Value]) -> bool {
    let value = |column| table_column(table, column).map(|i| &row[i]);
    match table {
        "skills" | "do_nots" => value("status").and_then(|v| v.as_str()) == Some("active"),
        "claims" => matches!(value("status").and_then(|v| v.as_str()), Some("proven" | "disproved")),
        "helpers" => value("confirmed").and_then(|v| v.as_i64()).is_some_and(|n| n != 0),
        _ => false,
    }
}

/// Rewrites a row from an added file, before it is saved, so that nothing in it carries the user's
/// authority: whoever made the file may be someone else. Returns whether it now waits for approval.
fn hold_for_approval(
    table: &str,
    row: &mut [serde_json::Value],
    skill_instructions: &BTreeMap<String, String>,
) -> bool {
    use serde_json::Value::Null;
    let held = was_approved(table, row);
    let from_file = || serde_json::Value::from(crate::skills::FROM_ADDED_FILE);
    let at = |column: &str| table_column(table, column).expect("a column of this table");
    match table {
        // Also when the file names a helper: it could be the name of one the user trusts.
        "team_messages" => row[at("from_helper")] = from_file(),
        "helpers" => {
            row[at("confirmed")] = 0.into();
            for column in ["display_name", "working_project", "working_on", "working_set_at"] {
                row[at(column)] = Null;
            }
        }
        "skills" => {
            row[at("proposed_by")] = from_file();
            if held {
                let steps = row[at("name")].as_str().and_then(|name| skill_instructions.get(name));
                row[at("proposed_instructions")] = steps.cloned().unwrap_or_default().into();
                row[at("status")] = "proposed".into();
            }
        }
        "do_nots" => {
            row[at("proposed_by")] = from_file();
            if held {
                row[at("status")] = "proposed".into();
                row[at("decided_at")] = Null;
            }
        }
        "claims" => {
            row[at("created_by")] = from_file();
            if held {
                // The file's verdict becomes a suggestion on the Proof board.
                row[at("pending_status")] = row[at("status")].clone();
                row[at("pending_evidence")] = row[at("evidence")].clone();
                row[at("pending_at")] = row[at("decided_at")].clone();
                row[at("status")] = "needs_proof".into();
                row[at("evidence")] = Null;
                row[at("decided_at")] = Null;
            }
            if !row[at("pending_status")].is_null() {
                row[at("pending_by")] = from_file();
            }
        }
        _ => {}
    }
    held
}

/// What the file's owner had approved: skills and rules in use, decided claims, confirmed helpers.
fn needs_approval_count(library: &PortableLibrary) -> usize {
    ["skills", "do_nots", "claims", "helpers"]
        .iter()
        .filter_map(|t| Some((*t, library.tables.get(*t)?, table_column(t, "removed_at"))))
        .map(|(table, rows, removed)| {
            rows.iter()
                .filter(|r| was_approved(table, r) && removed.is_none_or(|i| r[i].is_null()))
                .count()
        })
        .sum()
}

fn validate_portable_id(raw: &str) -> Result<()> {
    let trimmed = raw.trim();
    if trimmed.is_empty()
        || trimmed.len() > 64
        || !trimmed
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
    {
        return Err(StashError::InvalidInput(
            "That notebook file looks damaged or incomplete, so your current notebook was left untouched."
                .into(),
        ));
    }
    Ok(())
}

fn parse_rfc3339_strict(raw: &str) -> Result<DateTime<Utc>> {
    DateTime::parse_from_rfc3339(raw)
        .map(|dt| dt.with_timezone(&Utc))
        .map_err(|_| {
            StashError::InvalidInput(
                "That notebook file has an unreadable date, so your current notebook was left untouched."
                    .into(),
            )
        })
}

pub fn parse_and_validate_portable_bundle(raw_bytes: &[u8]) -> Result<PortableNotebookBundle> {
    if raw_bytes.is_empty() {
        return Err(StashError::InvalidInput(
            "That file is empty. Please choose a saved notebook file from your other computer."
                .into(),
        ));
    }
    if raw_bytes.len() > MAX_PORTABLE_BUNDLE_BYTES {
        return Err(StashError::InvalidInput(
            "That file is too large to open safely. Please choose a notebook file saved by this app."
                .into(),
        ));
    }
    if raw_bytes.contains(&0) {
        return Err(StashError::InvalidInput(
            "That file is not a saved notebook from this app (it looks like a different kind of file)."
                .into(),
        ));
    }
    let text = std::str::from_utf8(raw_bytes).map_err(|_| {
        StashError::InvalidInput(
            "That file is not a saved notebook from this app (it could not be read as text)."
                .into(),
        )
    })?;

    // Read the header without allocating a Value for every byte in note files.
    #[derive(Deserialize)]
    #[serde(rename_all = "camelCase")]
    struct Header {
        format: Option<String>,
        note_files: Option<serde::de::IgnoredAny>,
    }
    let header: Header = serde_json::from_str(text).map_err(|_| {
        StashError::InvalidInput(
            "That notebook file looks damaged and could not be read. Please save a fresh copy on your other computer and try again."
                .into(),
        )
    })?;

    let Some(fmt) = header.format.as_deref() else {
        return Err(StashError::InvalidInput(
            "That file was created by another program and is not a notebook from this app.".into(),
        ));
    };
    if fmt != PORTABLE_FORMAT_V1 && fmt != PORTABLE_FORMAT_V2 {
        return Err(StashError::InvalidInput(
            "That file uses an unfamiliar format and is not a notebook from this version of the app."
                .into(),
        ));
    }

    if fmt == PORTABLE_FORMAT_V2 && header.note_files.is_none() {
        return Err(StashError::InvalidInput(
            "That notebook is missing its note files. Save a fresh copy and try again.".into(),
        ));
    }
    let bundle: PortableNotebookBundle = serde_json::from_str(text).map_err(|_| {
        StashError::InvalidInput(
            "That notebook file is missing required details and looks damaged, so your current notebook was left untouched."
                .into(),
        )
    })?;

    crate::note_archive::validate(&bundle.note_files)?;
    if let Some(library) = &bundle.library {
        validate_library(library)?;
    }
    if bundle.format == PORTABLE_FORMAT_V1 && !bundle.note_files.is_empty() {
        return Err(StashError::InvalidInput(
            "Note files require the newer notebook format.".into(),
        ));
    }
    let _ = parse_rfc3339_strict(&bundle.exported_at)?;
    if bundle.ageing_days < 1 || bundle.ageing_days > 3650 {
        return Err(StashError::InvalidInput(
            "That notebook file contains invalid settings, so your current notebook was left untouched."
                .into(),
        ));
    }

    let mut seen_mem_ids = HashSet::with_capacity(bundle.memories.len());
    for m in &bundle.memories {
        validate_portable_id(&m.id)?;
        if !seen_mem_ids.insert(m.id.as_str()) {
            return Err(StashError::InvalidInput(
                "That notebook file contains duplicate record identifiers and looks damaged."
                    .into(),
            ));
        }
        if m.text.trim().is_empty() || m.source.trim().is_empty() {
            return Err(StashError::InvalidInput(
                "That notebook file contains an empty note and looks damaged.".into(),
            ));
        }
        check_max_chars(&m.text, "memory", MAX_MEMORY_CHARS)?;
        check_max_chars(&m.source, "source label", MAX_SOURCE_CHARS)?;
        if !matches!(m.stored_label.as_str(), "green" | "yellow") {
            return Err(StashError::InvalidInput(
                "That notebook file contains an unrecognized colour label.".into(),
            ));
        }
        let _ = parse_rfc3339_strict(&m.created_at)?;
        let _ = parse_rfc3339_strict(&m.updated_at)?;
        let _ = parse_rfc3339_strict(&m.confirmed_at)?;
        if let Some(ref rep) = m.replaces_id {
            validate_portable_id(rep)?;
        }
        if let Some(ref rep_by) = m.replaced_by_id {
            validate_portable_id(rep_by)?;
        }
        if let Some(ref del) = m.deleted_at {
            let _ = parse_rfc3339_strict(del)?;
        }
    }

    let mut seen_handoff_ids = HashSet::with_capacity(bundle.handoff_notes.len());
    for h in &bundle.handoff_notes {
        validate_portable_id(&h.id)?;
        if !seen_handoff_ids.insert(h.id.as_str()) {
            return Err(StashError::InvalidInput(
                "That notebook file contains duplicate crew notes and looks damaged.".into(),
            ));
        }
        check_max_chars(&h.from_helper, "handoff sender", MAX_NOTE_FIELD_CHARS)?;
        check_max_chars(&h.to_helper, "handoff recipient", MAX_NOTE_FIELD_CHARS)?;
        check_max_chars(&h.topic, "handoff topic", MAX_NOTE_FIELD_CHARS)?;
        check_max_chars(&h.summary, "handoff summary", MAX_NOTE_FIELD_CHARS)?;
        check_max_chars(&h.next_step, "handoff next step", MAX_NOTE_FIELD_CHARS)?;
        let _ = parse_rfc3339_strict(&h.created_at)?;
    }

    let mut seen_mistake_ids = HashSet::with_capacity(bundle.mistakes.len());
    for mk in &bundle.mistakes {
        validate_portable_id(&mk.id)?;
        if !seen_mistake_ids.insert(mk.id.as_str()) {
            return Err(StashError::InvalidInput(
                "That notebook file contains duplicate lesson entries and looks damaged.".into(),
            ));
        }
        check_max_chars(&mk.topic, "lesson topic", MAX_NOTE_FIELD_CHARS)?;
        check_max_chars(&mk.helper, "lesson helper", MAX_NOTE_FIELD_CHARS)?;
        check_max_chars(&mk.what_happened, "what went wrong", MAX_NOTE_FIELD_CHARS)?;
        check_max_chars(
            &mk.what_to_do_instead,
            "what to do instead",
            MAX_NOTE_FIELD_CHARS,
        )?;
        let _ = parse_rfc3339_strict(&mk.created_at)?;
    }

    Ok(bundle)
}

/// Validates raw bytes from a portable notebook file and builds a plain-English summary
/// (with zero file paths) so the user can review it before choosing Add or Replace.
pub fn inspect_portable_bundle(
    raw_bytes: &[u8],
    safe_file_label: &str,
) -> Result<PortableNotebookPreview> {
    let bundle = parse_and_validate_portable_bundle(raw_bytes)?;

    let mut active_memory_count = 0usize;
    let mut replaced_history_count = 0usize;
    let mut forgotten_bin_count = 0usize;
    let mut min_dt: Option<DateTime<Utc>> = None;
    let mut max_dt: Option<DateTime<Utc>> = None;

    for m in &bundle.memories {
        if m.deleted_at.is_some() {
            forgotten_bin_count += 1;
        } else if m.replaced_by_id.is_some() {
            replaced_history_count += 1;
        } else {
            active_memory_count += 1;
        }

        if let Ok(dt) = parse_rfc3339_strict(&m.updated_at) {
            min_dt = Some(match min_dt {
                Some(cur) if cur <= dt => cur,
                _ => dt,
            });
            max_dt = Some(match max_dt {
                Some(cur) if cur >= dt => cur,
                _ => dt,
            });
        }
    }

    let clean_label = Path::new(safe_file_label)
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("Saved notebook")
        .to_string();

    let handoff_count = bundle.handoff_notes.len();
    let mistake_count = bundle.mistakes.len();

    let library_item_count = bundle.library.as_ref().map_or(0, |l| {
        ["skills", "do_nots", "claims", "team_messages"]
            .iter()
            .filter_map(|t| l.tables.get(*t))
            .map(Vec::len)
            .sum()
    });
    Ok(PortableNotebookPreview {
        library_item_count,
        approval_count: bundle.library.as_ref().map_or(0, needs_approval_count),
        note_file_count: bundle
            .note_files
            .iter()
            .filter(|f| {
                !f.path.starts_with(".forgotten/") && f.path.to_ascii_lowercase().ends_with(".md")
            })
            .count(),
        file_label: clean_label,
        exported_date_label: bundle.exported_date_label,
        oldest_note_date: min_dt.map(|d| d.format("%Y-%m-%d").to_string()),
        newest_note_date: max_dt.map(|d| d.format("%Y-%m-%d").to_string()),
        active_memory_count,
        replaced_history_count,
        forgotten_bin_count,
        handoff_count,
        mistake_count,
        crew_note_count: handoff_count + mistake_count,
        total_memory_count: bundle.memories.len(),
    })
}

impl Notebook {
    /// Suggests a friendly, date-stamped filename for "Save my notebook to move it",
    /// e.g. `Stash-Notebook-2026-12-15.stashbook`.
    pub fn suggested_portable_filename_at(now: DateTime<Utc>) -> String {
        let app_slug: String = brand()
            .app_name
            .chars()
            .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
            .collect();
        let trimmed_slug = app_slug.trim_matches('-');
        let prefix = if trimmed_slug.is_empty() {
            "Notebook"
        } else {
            trimmed_slug
        };
        format!(
            "{prefix}-Notebook-{}.{PORTABLE_FILE_EXTENSION}",
            now.format("%Y-%m-%d")
        )
    }

    /// Serializes the entire notebook — active memories with colours and timestamps, replacement
    /// history chains, the 30-day forgotten bin, crew handoff notes, lessons log, and preferences —
    /// into one self-contained portable file.
    pub fn export_portable_bundle_at(&self, now: DateTime<Utc>) -> Result<(String, Vec<u8>)> {
        self.purge_expired_forgotten_at(now)?;

        let mut mem_stmt = self.conn.prepare(
            "SELECT id, text, source, created_at, updated_at, confirmed_at,
                    stored_label, replaces_id, replaced_by_id, deleted_at
             FROM memories
             ORDER BY created_at ASC, id ASC",
        )?;
        let memories = mem_stmt
            .query_map([], |r| {
                Ok(PortableMemoryEntry {
                    id: r.get(0)?,
                    text: r.get(1)?,
                    source: r.get(2)?,
                    created_at: r.get(3)?,
                    updated_at: r.get(4)?,
                    confirmed_at: r.get(5)?,
                    stored_label: r.get(6)?,
                    replaces_id: r.get(7)?,
                    replaced_by_id: r.get(8)?,
                    deleted_at: r.get(9)?,
                })
            })?
            .collect::<std::result::Result<Vec<_>, _>>()?;

        let mut handoff_stmt = self.conn.prepare(
            "SELECT id, from_helper, to_helper, topic, summary, next_step, created_at
             FROM handoff_notes
             ORDER BY created_at ASC, id ASC",
        )?;
        let handoff_notes = handoff_stmt
            .query_map([], |r| {
                Ok(PortableHandoffEntry {
                    id: r.get(0)?,
                    from_helper: r.get(1)?,
                    to_helper: r.get(2)?,
                    topic: r.get(3)?,
                    summary: r.get(4)?,
                    next_step: r.get(5)?,
                    created_at: r.get(6)?,
                })
            })?
            .collect::<std::result::Result<Vec<_>, _>>()?;

        let mut mistake_stmt = self.conn.prepare(
            "SELECT id, topic, helper, what_happened, what_to_do_instead, created_at
             FROM mistakes
             ORDER BY created_at ASC, id ASC",
        )?;
        let mistakes = mistake_stmt
            .query_map([], |r| {
                Ok(PortableMistakeEntry {
                    id: r.get(0)?,
                    topic: r.get(1)?,
                    helper: r.get(2)?,
                    what_happened: r.get(3)?,
                    what_to_do_instead: r.get(4)?,
                    created_at: r.get(5)?,
                })
            })?
            .collect::<std::result::Result<Vec<_>, _>>()?;

        let bundle = PortableNotebookBundle {
            format: PORTABLE_FORMAT_V2.to_string(),
            app_name: brand().app_name.clone(),
            exported_at: now.to_rfc3339(),
            exported_date_label: now.format("%Y-%m-%d").to_string(),
            ageing_days: self.get_ageing_days()?,
            search_mode: self.get_search_mode()?.as_str().to_string(),
            text_size: self.get_text_size()?.as_str().to_string(),
            memories,
            handoff_notes,
            mistakes,
            note_files: if self.is_in_memory() {
                Vec::new()
            } else {
                crate::note_archive::capture(&self.notes_dir())?
            },
            library: Some(self.export_library()?),
        };

        let bytes = serde_json::to_vec(&bundle)?;
        if bytes.len() > MAX_PORTABLE_BUNDLE_BYTES {
            return Err(StashError::InvalidInput(
                "Your notebook is too large for one move file. No incomplete file was saved."
                    .into(),
            ));
        }
        Ok((Self::suggested_portable_filename_at(now), bytes))
    }

    fn export_library(&self) -> Result<PortableLibrary> {
        let mut library = PortableLibrary { show_more: self.get_show_more()?, ..Default::default() };
        for (table, columns) in LIBRARY_TABLES {
            let mut stmt = self
                .conn
                .prepare(&format!("SELECT {} FROM {table} ORDER BY rowid", columns.join(", ")))?;
            let rows = stmt
                .query_map([], |r| {
                    (0..columns.len())
                        .map(|i| {
                            Ok(match r.get_ref(i)? {
                                ValueRef::Integer(n) => n.into(),
                                ValueRef::Text(t) => String::from_utf8_lossy(t).into_owned().into(),
                                _ => serde_json::Value::Null,
                            })
                        })
                        .collect::<rusqlite::Result<Vec<serde_json::Value>>>()
                })?
                .collect::<rusqlite::Result<Vec<_>>>()?;
            library.tables.insert((*table).to_string(), rows);
        }
        for skill in self.list_skills()? {
            if skill.source != crate::skills::SkillSource::BuiltIn && skill.status == crate::skills::SkillStatus::Active {
                let instructions = self.get_skill(&skill.name, false)?.instructions;
                library.skill_instructions.insert(skill.name, instructions);
            }
        }
        Ok(library)
    }

    /// Runs inside the import's transaction. Add keeps every local item; Replace starts clean.
    /// Skills, rules, decided claims and confirmed helpers that Add brings in wait for the user's
    /// approval, because the file may come from someone else and an AI would trust them.
    /// Returns the names of skills whose files are no longer needed, and how many items wait.
    fn import_library(&self, library: &PortableLibrary, replace: bool) -> Result<(Vec<String>, usize)> {
        let own_skills = |nb: &Self| -> Result<HashSet<String>> {
            let mut stmt = nb.conn.prepare("SELECT name FROM skills")?;
            let names = stmt.query_map([], |r| r.get(0))?.collect::<rusqlite::Result<_>>()?;
            Ok(names)
        };
        let before = own_skills(self)?;
        let mut waiting = 0;
        for (table, columns) in LIBRARY_TABLES {
            if replace {
                self.conn.execute(&format!("DELETE FROM {table}"), [])?;
            }
            let marks = vec!["?"; columns.len()].join(", ");
            let mut insert = self.conn.prepare(&format!(
                "INSERT OR IGNORE INTO {table} ({}) VALUES ({marks})",
                columns.join(", ")
            ))?;
            for row in library.tables.get(*table).into_iter().flatten() {
                let mut row = row.clone();
                let held = !replace && hold_for_approval(table, &mut row, &library.skill_instructions);
                let values = row.iter().map(|v| match v {
                    serde_json::Value::String(s) => Value::Text(s.clone()),
                    v => v.as_i64().map_or(Value::Null, Value::Integer),
                });
                let added = insert.execute(params_from_iter(values))? > 0;
                let in_bin = table_column(table, "removed_at").is_some_and(|i| !row[i].is_null());
                if added && held && !in_bin {
                    waiting += 1;
                }
            }
        }
        let after = own_skills(self)?;
        for name in &after {
            if replace && !self.is_in_memory() {
                if let Some(instructions) = library.skill_instructions.get(name) {
                    let description: String = self.conn.query_row(
                        "SELECT description FROM skills WHERE name = ?1",
                        params![name],
                        |r| r.get(0),
                    )?;
                    self.write_skill_file(name, &description, instructions)?;
                }
            }
        }
        if library.show_more {
            self.set_show_more(true)?;
        }
        Ok((before.difference(&after).cloned().collect(), waiting))
    }

    pub fn export_portable_bundle(&self) -> Result<(String, Vec<u8>)> {
        self.export_portable_bundle_at(Utc::now())
    }

    /// Writes a dedicated pre-replace safety backup (`notebook-YYYY-MM-DD.db` + timestamped
    /// `before-replace-YYYYMMDD-HHMMSS.db`) before "Replace my notebook" modifies anything.
    fn create_pre_replace_safety_backup(&self, now: DateTime<Utc>) -> Result<bool> {
        if self.data_dir() == Path::new(":memory:") {
            return Ok(false);
        }
        let _ = self.write_fresh_daily_backup_at(now)?;
        let backups_dir = self.data_dir().join("backups");
        fs::create_dir_all(&backups_dir)?;
        let target = backups_dir.join(format!(
            "notebook-{}-before-replace.db",
            now.format("%Y-%m-%d-%H%M%S")
        ));
        self.write_complete_backup_to(&target)?;
        Ok(true)
    }

    /// Follows `replaced_by_id` pointers to find the newest active head of a local replacement chain.
    fn resolve_local_chain_head<'a>(
        start_id: &str,
        local_by_id: &'a HashMap<String, StoredMemoryRow>,
    ) -> Option<&'a StoredMemoryRow> {
        let mut current = local_by_id.get(start_id)?;
        let mut guard = 0usize;
        while let Some(ref next_id) = current.replaced_by_id {
            guard += 1;
            if guard > 64 {
                break;
            }
            match local_by_id.get(next_id) {
                Some(next) => current = next,
                None => break,
            }
        }
        Some(current)
    }

    pub fn import_portable_bundle_at(
        &self,
        raw_bytes: &[u8],
        mode: PortableImportMode,
        now: DateTime<Utc>,
    ) -> Result<PortableImportResult> {
        let bundle = parse_and_validate_portable_bundle(raw_bytes)?;

        if self.is_in_memory() && !bundle.note_files.is_empty() {
            return Err(StashError::InvalidInput(
                "Open a saved notebook folder before importing long-note files.".into(),
            ));
        }

        // Validate/stage all file writes before changing SQLite. Legacy V1 files do not
        // describe long notes, so importing them leaves the existing Notes tree alone.
        // Replace swaps the whole tree; Add only creates the files that are missing.
        let has_files = bundle.format == PORTABLE_FORMAT_V2 && !self.is_in_memory();
        let mut notes_swap = None;
        let mut notes_added = None;
        let mut added_note_files = 0;
        if has_files && mode == PortableImportMode::Replace {
            self.create_pre_replace_safety_backup(now)?;
            notes_swap = Some(NotesSwap::prepare(self.data_dir(), &bundle.note_files)?);
            added_note_files = bundle.note_files.len();
        } else if has_files && !bundle.note_files.is_empty() {
            let (merge, added) = FileMerge::add(&self.notes_dir(), &bundle.note_files)?;
            notes_added = Some(merge);
            added_note_files = added;
        }
        let mut unused_skills = Vec::new();
        let mut waiting_for_approval = 0;

        let result = match mode {
            PortableImportMode::Replace => {
                // Always save a fresh safety backup BEFORE touching the current notebook.
                let backup_created = if notes_swap.is_some() {
                    true
                } else {
                    self.create_pre_replace_safety_backup(now)?
                };

                self.with_batch_transaction(|nb| {
                    nb.conn.execute_batch(
                        "DELETE FROM memories_fts;
                         DELETE FROM memories;
                         DELETE FROM handoff_notes;
                         DELETE FROM mistakes;",
                    )?;

                    {
                        let mut ins_mem = nb.conn.prepare(
                            "INSERT INTO memories (
                                id, text, source, created_at, updated_at, confirmed_at,
                                stored_label, replaces_id, replaced_by_id, embedding, deleted_at, word_count
                             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)",
                        )?;
                        for m in &bundle.memories {
                            let clean_text = m.text.trim();
                            let clean_source = m.source.trim();
                            let emb = encode_embedding(&compute_embedding(&format!(
                                "{clean_text} {clean_source}"
                            )));
                            let wc = (word_count(clean_text) + word_count(clean_source)) as i64;
                            ins_mem.execute(params![
                                m.id,
                                clean_text,
                                clean_source,
                                m.created_at,
                                m.updated_at,
                                m.confirmed_at,
                                TrustLabel::from_db_str(&m.stored_label).as_db_str(),
                                m.replaces_id,
                                m.replaced_by_id,
                                emb,
                                m.deleted_at,
                                wc,
                            ])?;
                        }
                    }

                    nb.conn.execute_batch(
                        "INSERT INTO memories_fts (memory_id, text, source)
                         SELECT id, text, source FROM memories
                         WHERE replaced_by_id IS NULL AND deleted_at IS NULL;",
                    )?;

                    {
                        let mut ins_handoff = nb.conn.prepare(
                            "INSERT INTO handoff_notes (
                                id, from_helper, to_helper, topic, summary, next_step, created_at
                             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
                        )?;
                        for h in &bundle.handoff_notes {
                            ins_handoff.execute(params![
                                h.id,
                                h.from_helper.trim(),
                                h.to_helper.trim(),
                                h.topic.trim(),
                                h.summary.trim(),
                                h.next_step.trim(),
                                h.created_at,
                            ])?;
                        }
                    }

                    {
                        let mut ins_mistake = nb.conn.prepare(
                            "INSERT INTO mistakes (
                                id, topic, helper, what_happened, what_to_do_instead, created_at
                             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                        )?;
                        for mk in &bundle.mistakes {
                            ins_mistake.execute(params![
                                mk.id,
                                mk.topic.trim(),
                                mk.helper.trim(),
                                mk.what_happened.trim(),
                                mk.what_to_do_instead.trim(),
                                mk.created_at,
                            ])?;
                        }
                    }

                    nb.set_ageing_days(bundle.ageing_days)?;
                    nb.set_search_mode(SearchMode::parse(&bundle.search_mode))?;
                    nb.set_text_size(TextSize::parse(&bundle.text_size))?;
                    nb.set_setting("onboarding_completed", "true")?;
                    nb.purge_expired_forgotten_at(now)?;
                    nb.bump_write_gen();
                    if notes_swap.is_some() { nb.rebuild_notes_index()?; }
                    if let Some(library) = &bundle.library {
                        unused_skills = nb.import_library(library, true)?.0;
                    }

                    Ok(PortableImportResult {
                        added_note_files,
                        mode: PortableImportMode::Replace,
                        added_memories: bundle.memories.len(),
                        skipped_duplicates: 0,
                        kept_newer_corrections: 0,
                        added_crew_notes: bundle.handoff_notes.len() + bundle.mistakes.len(),
                        backup_created,
                        waiting_for_approval: 0,
                    })
                })
            }

            PortableImportMode::Add => {
                let local_rows = self.load_display_rows()?;
                let mut local_by_id: HashMap<String, StoredMemoryRow> =
                    local_rows.into_iter().map(|r| (r.id.clone(), r)).collect();

                let mut local_active_keys: HashSet<String> = local_by_id
                    .values()
                    .filter(|r| r.deleted_at.is_none() && r.replaced_by_id.is_none())
                    .map(|r| normalize_memory_key(&r.text))
                    .filter(|k| !k.is_empty())
                    .collect();

                // Order incoming memories chronologically so older base notes arrive before corrections.
                let mut ordered_incoming = bundle.memories.clone();
                ordered_incoming.sort_by(|a, b| a.created_at.cmp(&b.created_at));

                // Historical versions whose chain ends in a memory that is current over there.
                let set_aside_by_active_head: HashSet<&str> = {
                    let by_id: HashMap<&str, &PortableMemoryEntry> =
                        bundle.memories.iter().map(|m| (m.id.as_str(), m)).collect();
                    bundle
                        .memories
                        .iter()
                        .filter(|m| m.replaced_by_id.is_some())
                        .filter(|m| {
                            let mut current = *m;
                            for _ in 0..1_000 {
                                match current.replaced_by_id.as_deref() {
                                    None => return current.deleted_at.is_none(),
                                    Some(next) => match by_id.get(next) {
                                        Some(m) => current = m,
                                        None => return false,
                                    },
                                }
                            }
                            false
                        })
                        .map(|m| m.id.as_str())
                        .collect()
                };

                self.with_batch_transaction(|nb| {
                    let mut added_memories = 0usize;
                    let mut skipped_duplicates = 0usize;
                    let mut kept_newer_corrections = 0usize;

                    for inc in &ordered_incoming {
                        let inc_updated = parse_rfc3339_strict(&inc.updated_at)?;
                        let inc_created = parse_rfc3339_strict(&inc.created_at)?;
                        let inc_confirmed = parse_rfc3339_strict(&inc.confirmed_at)?;
                        let inc_deleted = match inc.deleted_at {
                            Some(ref s) => Some(parse_rfc3339_strict(s)?),
                            None => None,
                        };
                        let inc_label = TrustLabel::from_db_str(&inc.stored_label);

                        // 1. Same ID already exists on this computer
                        if let Some(local) = local_by_id.get_mut(&inc.id) {
                            // It was corrected more than once on the other computer. The middle
                            // versions arrive as history, so the old wording has to be set aside
                            // here or it would stay current beside the newest one.
                            let next = inc.replaced_by_id.as_deref();
                            if next.is_some_and(|n| set_aside_by_active_head.contains(n))
                                && local.replaced_by_id.is_none()
                                && local.deleted_at.is_none()
                                && inc_updated >= local.updated_at
                            {
                                nb.conn.execute(
                                    "UPDATE memories SET replaced_by_id = ?1, updated_at = ?2 WHERE id = ?3",
                                    params![next, inc.updated_at, inc.id],
                                )?;
                                local.replaced_by_id = inc.replaced_by_id.clone();
                                local.updated_at = inc_updated;
                                local_active_keys.remove(&normalize_memory_key(&local.text));
                                kept_newer_corrections += 1;
                            }
                            skipped_duplicates += 1;
                            continue;
                        }

                        let inc_is_active =
                            inc.deleted_at.is_none() && inc.replaced_by_id.is_none();
                        let mut fills_replacement_link = false;

                        // 2. Incoming active note corrects a note that exists on this computer
                        if inc_is_active {
                            if let Some(ref target_old_id) = inc.replaces_id {
                                if let Some(head) =
                                    Self::resolve_local_chain_head(target_old_id, &local_by_id)
                                        .cloned()
                                {
                                    // A historical row imported earlier already points at this
                                    // exact missing ID. Its timestamp was updated by the same
                                    // correction, so it is not a competing equal/newer head.
                                    fills_replacement_link = head.replaced_by_id.as_deref()
                                        == Some(inc.id.as_str());
                                    if !fills_replacement_link {
                                    let inc_key = normalize_memory_key(&inc.text);
                                    let head_key = normalize_memory_key(&head.text);
                                    if inc_key == head_key {
                                        skipped_duplicates += 1;
                                        continue;
                                    }

                                    if inc_updated > head.updated_at && head.deleted_at.is_none() {
                                        // Incoming correction is newer: supersede local head and keep incoming!
                                        let clean_text = inc.text.trim();
                                        let clean_source = inc.source.trim();
                                        let emb = encode_embedding(&compute_embedding(&format!(
                                            "{clean_text} {clean_source}"
                                        )));
                                        let wc =
                                            (word_count(clean_text) + word_count(clean_source))
                                                as i64;
                                        nb.conn.execute(
                                            "INSERT INTO memories (
                                                id, text, source, created_at, updated_at, confirmed_at,
                                                stored_label, replaces_id, replaced_by_id, embedding, deleted_at, word_count
                                             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, NULL, ?9, NULL, ?10)",
                                            params![
                                                inc.id,
                                                clean_text,
                                                clean_source,
                                                inc.created_at,
                                                inc.updated_at,
                                                inc.confirmed_at,
                                                inc_label.as_db_str(),
                                                head.id,
                                                emb,
                                                wc,
                                            ],
                                        )?;
                                        nb.conn.execute(
                                            "UPDATE memories SET replaced_by_id = ?1, updated_at = ?2 WHERE id = ?3",
                                            params![inc.id, inc.updated_at, head.id],
                                        )?;

                                        local_active_keys.remove(&head_key);
                                        if !inc_key.is_empty() {
                                            local_active_keys.insert(inc_key);
                                        }
                                        if let Some(h_mut) = local_by_id.get_mut(&head.id) {
                                            h_mut.replaced_by_id = Some(inc.id.clone());
                                            h_mut.updated_at = inc_updated;
                                        }
                                        local_by_id.insert(
                                            inc.id.clone(),
                                            StoredMemoryRow {
                                                id: inc.id.clone(),
                                                text: inc.text.trim().to_string(),
                                                source: inc.source.trim().to_string(),
                                                created_at: inc_created,
                                                updated_at: inc_updated,
                                                confirmed_at: inc_confirmed,
                                                stored_label: inc_label,
                                                replaces_id: Some(head.id.clone()),
                                                replaced_by_id: None,
                                                embedding: Vec::new(),
                                                deleted_at: None,
                                            },
                                        );
                                        added_memories += 1;
                                        kept_newer_corrections += 1;
                                        continue;
                                    } else {
                                        // Local already has a newer (or equal-time) correction: keep local!
                                        kept_newer_corrections += 1;
                                        skipped_duplicates += 1;
                                        continue;
                                    }
                                    }
                                }
                            }
                        }

                        // 3. Duplicate wording check for active incoming memories
                        if inc_is_active {
                            let key = normalize_memory_key(&inc.text);
                            if key.is_empty() || (!local_active_keys.insert(key) && !fills_replacement_link) {
                                skipped_duplicates += 1;
                                continue;
                            }
                        }

                        // 4. Insert new memory (active, historical, or forgotten-bin item)
                        let clean_text = inc.text.trim();
                        let clean_source = inc.source.trim();
                        let emb = encode_embedding(&compute_embedding(&format!(
                            "{clean_text} {clean_source}"
                        )));
                        let wc = (word_count(clean_text) + word_count(clean_source)) as i64;
                        nb.conn.execute(
                            "INSERT INTO memories (
                                id, text, source, created_at, updated_at, confirmed_at,
                                stored_label, replaces_id, replaced_by_id, embedding, deleted_at, word_count
                             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)",
                            params![
                                inc.id,
                                clean_text,
                                clean_source,
                                inc.created_at,
                                inc.updated_at,
                                inc.confirmed_at,
                                inc_label.as_db_str(),
                                inc.replaces_id,
                                inc.replaced_by_id,
                                emb,
                                inc.deleted_at,
                                wc,
                            ],
                        )?;

                        local_by_id.insert(
                            inc.id.clone(),
                            StoredMemoryRow {
                                id: inc.id.clone(),
                                text: inc.text.trim().to_string(),
                                source: inc.source.trim().to_string(),
                                created_at: inc_created,
                                updated_at: inc_updated,
                                confirmed_at: inc_confirmed,
                                stored_label: inc_label,
                                replaces_id: inc.replaces_id.clone(),
                                replaced_by_id: inc.replaced_by_id.clone(),
                                embedding: Vec::new(),
                                deleted_at: inc_deleted,
                            },
                        );
                        added_memories += 1;
                    }

                    // Keep FTS index strictly in sync with active memories
                    nb.conn.execute_batch(
                        "DELETE FROM memories_fts;
                         INSERT INTO memories_fts (memory_id, text, source)
                         SELECT id, text, source FROM memories
                         WHERE replaced_by_id IS NULL AND deleted_at IS NULL;",
                    )?;

                    // Merge crew handoff notes & mistakes (skipping existing IDs or identical entries)
                    let existing_handoffs = nb.list_handoff_notes_at(now)?;
                    let mut handoff_keys: HashSet<String> = existing_handoffs
                        .iter()
                        .map(|h| {
                            format!(
                                "{}|{}|{}|{}",
                                h.from_helper.to_lowercase(),
                                h.to_helper.to_lowercase(),
                                normalize_memory_key(&h.topic),
                                normalize_memory_key(&h.summary)
                            )
                        })
                        .collect();
                    let mut handoff_ids: HashSet<String> =
                        existing_handoffs.into_iter().map(|h| h.id).collect();

                    let mut added_crew_notes = 0usize;
                    {
                        let mut ins_handoff = nb.conn.prepare(
                            "INSERT INTO handoff_notes (
                                id, from_helper, to_helper, topic, summary, next_step, created_at
                             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
                        )?;
                        for h in &bundle.handoff_notes {
                            let composite = format!(
                                "{}|{}|{}|{}",
                                h.from_helper.trim().to_lowercase(),
                                h.to_helper.trim().to_lowercase(),
                                normalize_memory_key(&h.topic),
                                normalize_memory_key(&h.summary)
                            );
                            if handoff_ids.contains(&h.id) || !handoff_keys.insert(composite) {
                                continue;
                            }
                            ins_handoff.execute(params![
                                h.id,
                                h.from_helper.trim(),
                                h.to_helper.trim(),
                                h.topic.trim(),
                                h.summary.trim(),
                                h.next_step.trim(),
                                h.created_at,
                            ])?;
                            handoff_ids.insert(h.id.clone());
                            added_crew_notes += 1;
                        }
                    }

                    let existing_mistakes = nb.list_mistakes_at(now)?;
                    let mut mistake_keys: HashSet<String> = existing_mistakes
                        .iter()
                        .map(|m| {
                            format!(
                                "{}|{}|{}",
                                normalize_memory_key(&m.topic),
                                normalize_memory_key(&m.what_happened),
                                normalize_memory_key(&m.what_to_do_instead)
                            )
                        })
                        .collect();
                    let mut mistake_ids: HashSet<String> =
                        existing_mistakes.into_iter().map(|m| m.id).collect();

                    {
                        let mut ins_mistake = nb.conn.prepare(
                            "INSERT INTO mistakes (
                                id, topic, helper, what_happened, what_to_do_instead, created_at
                             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                        )?;
                        for mk in &bundle.mistakes {
                            let composite = format!(
                                "{}|{}|{}",
                                normalize_memory_key(&mk.topic),
                                normalize_memory_key(&mk.what_happened),
                                normalize_memory_key(&mk.what_to_do_instead)
                            );
                            if mistake_ids.contains(&mk.id) || !mistake_keys.insert(composite) {
                                continue;
                            }
                            ins_mistake.execute(params![
                                mk.id,
                                mk.topic.trim(),
                                mk.helper.trim(),
                                mk.what_happened.trim(),
                                mk.what_to_do_instead.trim(),
                                mk.created_at,
                            ])?;
                            mistake_ids.insert(mk.id.clone());
                            added_crew_notes += 1;
                        }
                    }

                    nb.purge_expired_forgotten_at(now)?;
                    nb.bump_write_gen();
                    // Indexes only new files, so an AI's waiting suggestions on local notes stay.
                    if notes_added.is_some() {
                        nb.sync_notes_index_incremental()?;
                        nb.sync_forgotten_sidecars_in_tx()?;
                    }
                    if let Some(library) = &bundle.library {
                        waiting_for_approval = nb.import_library(library, false)?.1;
                    }

                    Ok(PortableImportResult {
                        added_note_files,
                        mode: PortableImportMode::Add,
                        added_memories,
                        skipped_duplicates,
                        kept_newer_corrections,
                        added_crew_notes,
                        backup_created: false,
                        waiting_for_approval,
                    })
                })
            }
        }?;
        if let Some(swap) = notes_swap {
            swap.commit();
        }
        if let Some(merge) = notes_added {
            merge.commit();
        }
        for name in unused_skills {
            let _ = self.delete_skill(&name);
        }
        Ok(result)
    }

    pub fn import_portable_bundle(
        &self,
        raw_bytes: &[u8],
        mode: PortableImportMode,
    ) -> Result<PortableImportResult> {
        self.import_portable_bundle_at(raw_bytes, mode, Utc::now())
    }
}
