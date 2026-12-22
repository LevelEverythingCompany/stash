use std::collections::{HashMap, HashSet};
use std::fs::{self, File};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::Ordering;
use std::time::{SystemTime, UNIX_EPOCH};

use chrono::{DateTime, Duration, NaiveDate, TimeZone, Utc};
use rusqlite::{params, OptionalExtension};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::embedding::{
    compute_embedding, cosine_similarity_fixed, decode_embedding_fixed, encode_embedding,
    word_count, EMBEDDING_DIM,
};
use crate::error::{Result, StashError};
use crate::models::{format_age, TrustLabel};
use crate::storage::{
    check_max_chars, parse_rfc3339_fast, Notebook, SectionVectorCache, FORGOTTEN_RETENTION_DAYS,
};

pub const NOTES_DIRNAME: &str = "Notes";
pub const FORGOTTEN_NOTES_DIRNAME: &str = ".forgotten";
pub const PROJECTS_SUBDIR: &str = "Projects";
pub const PROJECT_OVERVIEW_FILENAME: &str = "Project.md";

pub const MAX_NOTE_CHARS: usize = 500_000;
pub const MAX_NOTE_PATH_CHARS: usize = 240;
pub const MAX_NOTE_TITLE_CHARS: usize = 200;
pub const MAX_AI_NOTE_WRITE_CHARS: usize = 24_000;
pub const AI_NOTE_WRITE_LIMIT_PER_MINUTE: usize = 20;
pub const DEFAULT_READ_NOTE_FULL_MAX_WORDS: usize = 4_000;

const SECTION_SPLIT_WORD_LIMIT: usize = 260;
const SECTION_CHUNK_TARGET_WORDS: usize = 200;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum NoteTrust {
    Verified,
    Unconfirmed,
    Draft,
}

impl NoteTrust {
    pub fn as_frontmatter_str(self) -> &'static str {
        match self {
            NoteTrust::Verified => "verified",
            NoteTrust::Unconfirmed => "unconfirmed",
            NoteTrust::Draft => "draft",
        }
    }

    pub fn parse(raw: &str) -> Self {
        let lower = raw.trim().to_ascii_lowercase();
        // Also accept a date on the same line ("verified 2026-12-01").
        let word = lower.split_whitespace().next().unwrap_or("");
        match word {
            "verified" | "confirmed" | "green" => NoteTrust::Verified,
            "draft" => NoteTrust::Draft,
            _ => NoteTrust::Unconfirmed,
        }
    }

    pub fn plain_badge(self, aged_to_yellow: bool) -> &'static str {
        match self {
            NoteTrust::Verified => {
                if aged_to_yellow {
                    "I think this (needs a fresh check)"
                } else {
                    "I know this (verified)"
                }
            }
            NoteTrust::Unconfirmed => "I think this (needs a check)",
            NoteTrust::Draft => "I think this (draft)",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum NoteSource {
    #[serde(rename = "you")]
    You,
    #[serde(rename = "your AI")]
    YourAi,
    #[serde(rename = "imported")]
    Imported,
}

impl NoteSource {
    pub fn as_frontmatter_str(self) -> &'static str {
        match self {
            NoteSource::You => "you",
            NoteSource::YourAi => "your AI",
            NoteSource::Imported => "imported",
        }
    }

    pub fn parse(raw: &str) -> Self {
        let lower = raw.trim().to_ascii_lowercase();
        if lower == "your ai" || lower == "ai" || lower.contains("written by your ai") || lower.contains("saved by your ai") {
            NoteSource::YourAi
        } else if lower == "imported" || lower.contains("import") {
            NoteSource::Imported
        } else {
            NoteSource::You
        }
    }

    pub fn plain_label(self) -> &'static str {
        match self {
            NoteSource::You => "Written by you",
            NoteSource::YourAi => "Written by your AI",
            NoteSource::Imported => "Imported",
        }
    }
}

/// Who may see a note (round 7). `NeedsRedaction` ("has secrets") is never shown to an AI.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "kebab-case")]
pub enum NotePrivacy {
    #[default]
    Normal,
    Private,
    NeedsRedaction,
}

impl NotePrivacy {
    pub fn parse(raw: &str) -> Self {
        let lower = raw.trim().trim_matches(['"', '\'']).to_ascii_lowercase();
        match lower.as_str() {
            "private" | "personal" => NotePrivacy::Private,
            "needs-redaction" | "needs redaction" | "needs_redaction" | "secret" | "secrets" | "has secrets"
            | "has-secrets" => NotePrivacy::NeedsRedaction,
            _ => NotePrivacy::Normal,
        }
    }

    pub fn as_frontmatter_str(self) -> &'static str {
        match self {
            NotePrivacy::Normal => "normal",
            NotePrivacy::Private => "private",
            NotePrivacy::NeedsRedaction => "needs-redaction",
        }
    }

    pub fn plain_label(self) -> &'static str {
        match self {
            NotePrivacy::Normal => "Normal",
            NotePrivacy::Private => "Private (keep between me and my AI)",
            NotePrivacy::NeedsRedaction => "Has secrets (never show my AI)",
        }
    }
}

pub const PRIVATE_NOTE_NOTICE: &str = "private: keep it between you and the user";

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NoteFrontmatter {
    pub title: String,
    pub project: Option<String>,
    pub tags: Vec<String>,
    pub created: DateTime<Utc>,
    pub updated: DateTime<Utc>,
    pub source: NoteSource,
    pub trust: NoteTrust,
    pub verified_at: Option<String>,
    pub replaced_by: Option<String>,
    pub goal: Option<String>,
    pub status: Option<String>,
    pub next_step: Option<String>,
    pub privacy: NotePrivacy,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NoteTaskItem {
    pub text: String,
    pub done: bool,
    pub section: String,
    pub line_number: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PendingAiNoteProposal {
    pub proposed_title: Option<String>,
    pub proposed_body: String,
    pub summary: String,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NoteSummary {
    pub path: String,
    pub folder: String,
    pub title: String,
    pub project: Option<String>,
    pub tags: Vec<String>,
    pub source: NoteSource,
    pub source_label: String,
    pub trust: NoteTrust,
    pub effective_trust_label: TrustLabel,
    pub plain_label: String,
    pub aged_to_yellow: bool,
    pub verified_at: Option<String>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
    pub age_text: String,
    pub replaced_by: Option<String>,
    pub is_replaced: bool,
    pub word_count: usize,
    pub open_task_count: usize,
    pub has_pending_proposal: bool,
    pub privacy: NotePrivacy,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NoteSectionOutline {
    pub heading: String,
    pub word_count: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NoteDocument {
    pub summary: NoteSummary,
    pub body: String,
    pub raw_markdown: String,
    pub sections: Vec<NoteSectionOutline>,
    pub open_tasks: Vec<NoteTaskItem>,
    pub outgoing_links: Vec<String>,
    pub goal: Option<String>,
    pub status: Option<String>,
    pub next_step: Option<String>,
    pub pending_proposal: Option<PendingAiNoteProposal>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ForgottenNoteSummary {
    pub trash_id: String,
    pub original_path: String,
    pub title: String,
    pub deleted_at: DateTime<Utc>,
    pub age_text: String,
    pub days_left: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SaveNoteInput {
    pub path: String,
    pub title: Option<String>,
    pub body: String,
    pub project: Option<String>,
    pub tags: Option<Vec<String>>,
    pub source: Option<NoteSource>,
    pub trust: Option<NoteTrust>,
    pub replaced_by: Option<String>,
    pub goal: Option<String>,
    pub status: Option<String>,
    pub next_step: Option<String>,
    /// None keeps the note's current privacy (an AI write never changes it).
    #[serde(default)]
    pub privacy: Option<NotePrivacy>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NoteReadResult {
    pub path: String,
    pub title: String,
    pub source_label: String,
    pub trust: NoteTrust,
    pub effective_trust_label: TrustLabel,
    pub plain_label: String,
    pub age_text: String,
    pub replaced_by: Option<String>,
    pub total_word_count: usize,
    pub returned_section: Option<String>,
    pub content: Option<String>,
    pub outline: Vec<NoteSectionOutline>,
    pub truncated: bool,
    #[serde(default)]
    pub privacy: NotePrivacy,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProjectTaskEntry {
    pub note_path: String,
    pub note_title: String,
    pub section: String,
    pub text: String,
    pub line_number: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProjectSummary {
    pub name: String,
    pub overview_path: String,
    pub goal: String,
    pub status: String,
    pub next_step: String,
    pub note_count: usize,
    pub open_task_count: usize,
    pub changed_since_last_view_count: usize,
    pub updated_at: DateTime<Utc>,
    pub age_text: String,
    pub last_viewed_at: Option<DateTime<Utc>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProjectDetail {
    pub summary: ProjectSummary,
    pub open_tasks: Vec<ProjectTaskEntry>,
    pub changed_since_last_view: Vec<NoteSummary>,
    pub newest_notes: Vec<NoteSummary>,
    pub all_notes: Vec<NoteSummary>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum NoteFilter {
    Active,
    Verified,
    Unconfirmed,
    Draft,
    Replaced,
    All,
}

impl NoteFilter {
    pub fn parse(raw: Option<&str>) -> Self {
        match raw.unwrap_or("active").trim().to_ascii_lowercase().as_str() {
            "verified" | "green" => NoteFilter::Verified,
            "unconfirmed" | "yellow" => NoteFilter::Unconfirmed,
            "draft" => NoteFilter::Draft,
            "replaced" => NoteFilter::Replaced,
            "all" => NoteFilter::All,
            _ => NoteFilter::Active,
        }
    }
}

#[derive(Debug, Clone)]
pub(crate) struct ParsedSectionChunk {
    pub heading: String,
    pub content: String,
    pub word_count: usize,
}

#[derive(Debug, Clone)]
pub(crate) struct ActiveSectionScanRow {
    pub section_id: String,
    pub note_path: String,
    pub note_title: String,
    pub project: Option<String>,
    pub heading: String,
    pub content: String,
    pub source: NoteSource,
    pub trust: NoteTrust,
    pub verified_at: Option<String>,
    pub created_raw: String,
    pub updated_raw: String,
    pub replaced_by: Option<String>,
    pub privacy: NotePrivacy,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct ForgottenNoteSidecar {
    trash_id: String,
    original_path: String,
    title: String,
    deleted_at: String,
}

const WINDOWS_RESERVED_STEMS: &[&str] = &[
    "con", "prn", "aux", "nul", "com1", "com2", "com3", "com4", "com5", "com6", "com7", "com8",
    "com9", "lpt1", "lpt2", "lpt3", "lpt4", "lpt5", "lpt6", "lpt7", "lpt8", "lpt9",
];

const OS_JUNK_FILENAMES: &[&str] = &["thumbs.db", "desktop.ini", ".ds_store"];

pub fn is_symlink_or_reparse(meta: &fs::Metadata) -> bool {
    if meta.file_type().is_symlink() {
        return true;
    }
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        const FILE_ATTRIBUTE_REPARSE_POINT: u32 = 0x0400;
        if (meta.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT) != 0 {
            return true;
        }
    }
    false
}

pub fn is_hidden_or_system_entry(name: &str, meta: &fs::Metadata) -> bool {
    let lower = name.to_ascii_lowercase();
    if name.starts_with('.') || OS_JUNK_FILENAMES.contains(&lower.as_str()) {
        return true;
    }
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        const FILE_ATTRIBUTE_HIDDEN: u32 = 0x0002;
        const FILE_ATTRIBUTE_SYSTEM: u32 = 0x0004;
        if (meta.file_attributes() & (FILE_ATTRIBUTE_HIDDEN | FILE_ATTRIBUTE_SYSTEM)) != 0 {
            return true;
        }
    }
    false
}

pub fn is_shortcut_extension(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    lower.ends_with(".lnk") || lower.ends_with(".url") || lower.ends_with(".webloc")
}

/// Validates and normalizes a relative `.md` path inside `Notes/`, using `/` separators.
/// Rejects parent traversal (`..`), drive prefixes, leading slashes, hidden dot-segments,
/// reserved device names, and invalid filename characters.
pub fn validate_relative_note_path(raw: &str) -> Result<String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err(StashError::InvalidInput(
            "Please give your note a name.".into(),
        ));
    }
    check_max_chars(trimmed, "note location", MAX_NOTE_PATH_CHARS)?;

    if trimmed.starts_with('/') || trimmed.starts_with('\\') || trimmed.contains(':') {
        return Err(StashError::InvalidInput(
            "Note locations stay inside your Notes folder — please use a plain folder and note name."
                .into(),
        ));
    }

    let normalized = trimmed.replace('\\', "/");
    let mut segments: Vec<String> = Vec::new();
    for seg in normalized.split('/') {
        let clean = seg.trim();
        if clean.is_empty() {
            continue;
        }
        if clean == "." || clean == ".." {
            return Err(StashError::InvalidInput(
                "Note locations cannot point outside your Notes folder.".into(),
            ));
        }
        if clean.starts_with('.') {
            return Err(StashError::InvalidInput(
                "Note and folder names cannot start with a dot.".into(),
            ));
        }
        if clean.chars().any(|c| {
            matches!(c, '<' | '>' | ':' | '"' | '|' | '?' | '*') || c.is_control()
        }) {
            return Err(StashError::InvalidInput(
                "Please avoid special symbols like < > : \" | ? * in note names.".into(),
            ));
        }
        let stem_lower = clean
            .split('.')
            .next()
            .unwrap_or("")
            .trim()
            .to_ascii_lowercase();
        if WINDOWS_RESERVED_STEMS.contains(&stem_lower.as_str()) {
            return Err(StashError::InvalidInput(
                "That file name is reserved by Windows. Please pick another name for your note."
                    .into(),
            ));
        }
        segments.push(clean.to_string());
    }

    if segments.is_empty() {
        return Err(StashError::InvalidInput(
            "Please give your note a name.".into(),
        ));
    }

    let last = segments.last_mut().unwrap();
    if is_shortcut_extension(last) {
        return Err(StashError::InvalidInput(
            "Shortcuts are not supported as notes. Please save a plain Markdown note.".into(),
        ));
    }
    let lower_last = last.to_ascii_lowercase();
    if lower_last.ends_with(".txt") {
        let base = &last[..last.len() - 4];
        if base.trim().is_empty() {
            return Err(StashError::InvalidInput("Please give your note a name.".into()));
        }
        *last = format!("{base}.md");
    } else if !lower_last.ends_with(".md") {
        *last = format!("{last}.md");
    }

    Ok(segments.join("/"))
}

pub fn sanitize_segment_for_note_name(raw: &str) -> String {
    let mut out = String::new();
    for ch in raw.trim().chars() {
        if matches!(ch, '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*') || ch.is_control() {
            out.push('-');
        } else {
            out.push(ch);
        }
    }
    let trimmed = out.trim().trim_matches('.').trim();
    if trimmed.is_empty() {
        return "Untitled Note".to_string();
    }
    let stem_lower = trimmed
        .split('.')
        .next()
        .unwrap_or("")
        .trim()
        .to_ascii_lowercase();
    if WINDOWS_RESERVED_STEMS.contains(&stem_lower.as_str()) {
        format!("Note-{trimmed}")
    } else {
        trimmed.to_string()
    }
}

fn file_mtime_ms(meta: &fs::Metadata) -> i64 {
    meta.modified()
        .ok()
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

fn datetime_from_ms(ms: i64, fallback: DateTime<Utc>) -> DateTime<Utc> {
    if ms <= 0 {
        return fallback;
    }
    Utc.timestamp_millis_opt(ms).single().unwrap_or(fallback)
}

fn parse_flexible_datetime(raw: &str) -> Option<DateTime<Utc>> {
    let trimmed = raw.trim().trim_matches('"').trim_matches('\'');
    if trimmed.is_empty() {
        return None;
    }
    if let Some(dt) = parse_rfc3339_fast(trimmed) {
        return Some(dt);
    }
    if let Ok(date) = NaiveDate::parse_from_str(trimmed, "%Y-%m-%d") {
        if let Some(naive_dt) = date.and_hms_opt(0, 0, 0) {
            return Some(Utc.from_utc_datetime(&naive_dt));
        }
    }
    None
}

fn yaml_unquote(raw: &str) -> String {
    let t = raw.trim();
    if t.len() >= 2 && ((t.starts_with('"') && t.ends_with('"')) || (t.starts_with('\'') && t.ends_with('\''))) {
        let inner = &t[1..t.len() - 1];
        inner
            .replace("\\\"", "\"")
            .replace("\\\\", "\\")
            .replace("\\n", "\n")
    } else {
        t.to_string()
    }
}

fn yaml_quote_if_needed(raw: &str) -> String {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return "\"\"".to_string();
    }
    let needs_quotes = trimmed.contains(':')
        || trimmed.contains('#')
        || trimmed.contains('[')
        || trimmed.contains(']')
        || trimmed.contains('"')
        || trimmed.contains('\'')
        || trimmed.contains('\n')
        || trimmed.starts_with('-')
        || trimmed.starts_with('!')
        || trimmed.starts_with('&')
        || trimmed.starts_with('*');
    if needs_quotes {
        let escaped = trimmed
            .replace('\\', "\\\\")
            .replace('"', "\\\"")
            .replace('\n', " ");
        format!("\"{escaped}\"")
    } else {
        trimmed.to_string()
    }
}

fn parse_yaml_tags(raw: &str) -> Vec<String> {
    let t = raw.trim();
    let inner = if t.starts_with('[') && t.ends_with(']') && t.len() >= 2 {
        &t[1..t.len() - 1]
    } else {
        t
    };
    let mut tags = Vec::new();
    for part in inner.split(',') {
        let cleaned = yaml_unquote(part).trim().trim_start_matches('#').trim().to_string();
        if !cleaned.is_empty() && !tags.iter().any(|existing: &String| existing.eq_ignore_ascii_case(&cleaned)) {
            tags.push(cleaned);
        }
    }
    tags
}

#[derive(Debug, Default)]
pub(crate) struct RawFrontmatterFields {
    pub values: HashMap<String, String>,
    pub list_tags: Vec<String>,
}

pub(crate) fn split_frontmatter_and_body(raw_markdown: &str) -> (RawFrontmatterFields, &str) {
    let stripped = raw_markdown.strip_prefix('\u{feff}').unwrap_or(raw_markdown);
    let first_line_end = if stripped.starts_with("---\r\n") {
        Some(5)
    } else if stripped.starts_with("---\n") {
        Some(4)
    } else {
        None
    };

    let Some(fm_start) = first_line_end else {
        return (RawFrontmatterFields::default(), stripped);
    };

    let rest = &stripped[fm_start..];
    let mut offset = 0usize;
    let mut close_span: Option<(usize, usize)> = None;
    for line in rest.split_inclusive('\n') {
        let trimmed = line.trim_end_matches(['\r', '\n']);
        if trimmed == "---" || trimmed == "..." {
            close_span = Some((offset, offset + line.len()));
            break;
        }
        offset += line.len();
    }

    let Some((fm_len, after_close)) = close_span else {
        return (RawFrontmatterFields::default(), stripped);
    };

    let fm_block = &rest[..fm_len];
    let body = &rest[after_close..];
    let mut fields = RawFrontmatterFields {
        values: HashMap::new(),
        list_tags: Vec::new(),
    };

    let mut in_tags_list = false;
    for raw_line in fm_block.lines() {
        let line = raw_line.trim_end();
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        if in_tags_list && (line.starts_with("  -") || line.starts_with("- ")) {
            let item = trimmed.trim_start_matches('-').trim();
            let clean = yaml_unquote(item).trim_start_matches('#').trim().to_string();
            if !clean.is_empty() {
                fields.list_tags.push(clean);
            }
            continue;
        }
        in_tags_list = false;
        if let Some((k, v)) = trimmed.split_once(':') {
            let key = k.trim().to_ascii_lowercase();
            let val = v.trim();
            if key == "tags" && val.is_empty() {
                in_tags_list = true;
            } else {
                fields.values.insert(key, val.to_string());
            }
        }
    }

    (fields, body)
}

pub fn serialize_frontmatter_and_body(fm: &NoteFrontmatter, body: &str) -> String {
    let mut out = String::new();
    out.push_str("---\n");
    out.push_str(&format!("title: {}\n", yaml_quote_if_needed(&fm.title)));
    if let Some(ref proj) = fm.project {
        if !proj.trim().is_empty() {
            out.push_str(&format!("project: {}\n", yaml_quote_if_needed(proj)));
        }
    }
    if fm.tags.is_empty() {
        out.push_str("tags: []\n");
    } else {
        let rendered: Vec<String> = fm.tags.iter().map(|t| yaml_quote_if_needed(t)).collect();
        out.push_str(&format!("tags: [{}]\n", rendered.join(", ")));
    }
    out.push_str(&format!("created: {}\n", fm.created.to_rfc3339()));
    out.push_str(&format!("updated: {}\n", fm.updated.to_rfc3339()));
    out.push_str(&format!("source: {}\n", fm.source.as_frontmatter_str()));
    out.push_str(&format!("trust: {}\n", fm.trust.as_frontmatter_str()));
    if let Some(ref v_at) = fm.verified_at {
        if !v_at.trim().is_empty() {
            out.push_str(&format!("verified_at: {}\n", yaml_quote_if_needed(v_at)));
        }
    }
    if let Some(ref rep) = fm.replaced_by {
        if !rep.trim().is_empty() {
            out.push_str(&format!("replaced_by: {}\n", yaml_quote_if_needed(rep)));
        }
    }
    if let Some(ref goal) = fm.goal {
        if !goal.trim().is_empty() {
            out.push_str(&format!("goal: {}\n", yaml_quote_if_needed(goal)));
        }
    }
    if let Some(ref status) = fm.status {
        if !status.trim().is_empty() {
            out.push_str(&format!("status: {}\n", yaml_quote_if_needed(status)));
        }
    }
    if let Some(ref next_step) = fm.next_step {
        if !next_step.trim().is_empty() {
            out.push_str(&format!("next_step: {}\n", yaml_quote_if_needed(next_step)));
        }
    }
    if fm.privacy != NotePrivacy::Normal {
        out.push_str(&format!("privacy: {}\n", fm.privacy.as_frontmatter_str()));
    }
    out.push_str("---\n\n");
    let clean_body = body.trim_start_matches(['\r', '\n']);
    out.push_str(clean_body);
    if !out.ends_with('\n') {
        out.push('\n');
    }
    out
}

fn infer_folder_and_project(rel_path: &str) -> (String, Option<String>) {
    let parts: Vec<&str> = rel_path.split('/').collect();
    let folder = if parts.len() > 1 {
        parts[..parts.len() - 1].join("/")
    } else {
        String::new()
    };
    let inferred_project = if parts.len() >= 3 && parts[0].eq_ignore_ascii_case(PROJECTS_SUBDIR) {
        Some(parts[1].to_string())
    } else {
        None
    };
    (folder, inferred_project)
}

fn infer_title_from_body_or_path(body: &str, rel_path: &str) -> String {
    for line in body.lines() {
        let trimmed = line.trim();
        if let Some(h1) = trimmed.strip_prefix("# ") {
            let clean = h1.trim();
            if !clean.is_empty() {
                return clean.chars().take(MAX_NOTE_TITLE_CHARS).collect();
            }
        }
    }
    let file_name = rel_path.rsplit('/').next().unwrap_or(rel_path);
    let stem = file_name
        .strip_suffix(".md")
        .or_else(|| file_name.strip_suffix(".MD"))
        .unwrap_or(file_name);
    if stem.eq_ignore_ascii_case("Project") {
        let (_, proj) = infer_folder_and_project(rel_path);
        if let Some(p) = proj {
            return format!("{p} Overview");
        }
    }
    stem.chars().take(MAX_NOTE_TITLE_CHARS).collect()
}

pub(crate) fn parse_note_metadata(
    rel_path: &str,
    raw_markdown: &str,
    fallback_dt: DateTime<Utc>,
    default_source: NoteSource,
    default_trust: NoteTrust,
) -> (NoteFrontmatter, String) {
    let (raw_fm, body_slice) = split_frontmatter_and_body(raw_markdown);
    let (_, inferred_project) = infer_folder_and_project(rel_path);

    let title = raw_fm
        .values
        .get("title")
        .map(|s| yaml_unquote(s))
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| infer_title_from_body_or_path(body_slice, rel_path));

    let project = raw_fm
        .values
        .get("project")
        .map(|s| yaml_unquote(s))
        .filter(|s| !s.trim().is_empty())
        .or(inferred_project);

    let mut tags = if !raw_fm.list_tags.is_empty() {
        raw_fm.list_tags
    } else {
        raw_fm
            .values
            .get("tags")
            .map(|s| parse_yaml_tags(s))
            .unwrap_or_default()
    };
    tags.truncate(32);

    let created = raw_fm
        .values
        .get("created")
        .and_then(|s| parse_flexible_datetime(s))
        .unwrap_or(fallback_dt);

    let fm_updated = raw_fm
        .values
        .get("updated")
        .and_then(|s| parse_flexible_datetime(s))
        .unwrap_or(fallback_dt);
    let updated = if fallback_dt > fm_updated {
        fallback_dt
    } else {
        fm_updated
    };

    let source = raw_fm
        .values
        .get("source")
        .map(|s| NoteSource::parse(&yaml_unquote(s)))
        .unwrap_or(default_source);

    let trust = raw_fm
        .values
        .get("trust")
        .map(|s| NoteTrust::parse(&yaml_unquote(s)))
        .unwrap_or(default_trust);

    let mut verified_at = raw_fm
        .values
        .get("verified_at")
        .map(|s| yaml_unquote(s))
        .filter(|s| !s.trim().is_empty());
    if trust == NoteTrust::Verified && verified_at.is_none() {
        // "trust: verified 2026-12-01" carries its date on the same line.
        verified_at = raw_fm
            .values
            .get("trust")
            .map(|s| yaml_unquote(s))
            .and_then(|s| s.split_whitespace().nth(1).map(str::to_string))
            .filter(|d| parse_flexible_datetime(d).is_some());
    }
    if trust == NoteTrust::Verified && verified_at.is_none() {
        verified_at = Some(updated.format("%Y-%m-%d").to_string());
    }

    let replaced_by = raw_fm
        .values
        .get("replaced_by")
        .map(|s| yaml_unquote(s))
        .filter(|s| !s.trim().is_empty());

    let goal = raw_fm
        .values
        .get("goal")
        .map(|s| yaml_unquote(s))
        .filter(|s| !s.trim().is_empty());
    let status = raw_fm
        .values
        .get("status")
        .map(|s| yaml_unquote(s))
        .filter(|s| !s.trim().is_empty());
    let next_step = raw_fm
        .values
        .get("next_step")
        .map(|s| yaml_unquote(s))
        .filter(|s| !s.trim().is_empty());

    let privacy = raw_fm
        .values
        .get("privacy")
        .or_else(|| raw_fm.values.get("sharing"))
        .map(|s| NotePrivacy::parse(&yaml_unquote(s)))
        .unwrap_or_default();

    let fm = NoteFrontmatter {
        title,
        project,
        tags,
        created,
        updated,
        source,
        trust,
        verified_at,
        replaced_by,
        goal,
        status,
        next_step,
        privacy,
    };

    (fm, body_slice.to_string())
}

/// The marker of a code block that is still open at the end of `body`, counted the same way as
/// `parse_note_structure` does.
fn open_code_fence(body: &str) -> Option<&'static str> {
    let mut open = None;
    for line in body.lines() {
        let line = line.trim_start();
        let marker = if line.starts_with("```") {
            "```"
        } else if line.starts_with("~~~") {
            "~~~"
        } else {
            continue;
        };
        open = if open.is_some() { None } else { Some(marker) };
    }
    open
}

fn parse_markdown_heading(line: &str) -> Option<(usize, String)> {
    let trimmed = line.trim_start();
    let hashes = trimmed.bytes().take_while(|&b| b == b'#').count();
    if (1..=4).contains(&hashes) {
        let rest = &trimmed[hashes..];
        if rest.starts_with(' ') || rest.starts_with('\t') {
            let text = rest.trim().trim_end_matches('#').trim();
            if !text.is_empty() {
                return Some((hashes, text.to_string()));
            }
        }
    }
    None
}

fn chunk_section_paragraphs(heading: &str, raw_text: &str) -> Vec<ParsedSectionChunk> {
    let trimmed = raw_text.trim();
    if trimmed.is_empty() {
        return Vec::new();
    }
    let total_words = word_count(trimmed);
    if total_words == 0 {
        return Vec::new();
    }
    if total_words <= SECTION_SPLIT_WORD_LIMIT {
        return vec![ParsedSectionChunk {
            heading: heading.to_string(),
            content: trimmed.to_string(),
            word_count: total_words,
        }];
    }

    // Split on blank lines into paragraph blocks, packing up to ~SECTION_CHUNK_TARGET_WORDS.
    let mut paragraphs: Vec<String> = Vec::new();
    let mut cur_para = String::new();
    for line in trimmed.lines() {
        if line.trim().is_empty() {
            if !cur_para.trim().is_empty() {
                paragraphs.push(cur_para.trim().to_string());
                cur_para.clear();
            }
        } else {
            if !cur_para.is_empty() {
                cur_para.push('\n');
            }
            cur_para.push_str(line);
        }
    }
    if !cur_para.trim().is_empty() {
        paragraphs.push(cur_para.trim().to_string());
    }

    let mut chunks: Vec<ParsedSectionChunk> = Vec::new();
    let mut acc = String::new();
    let mut acc_words = 0usize;

    for para in paragraphs {
        let pw = word_count(&para);
        if pw > SECTION_SPLIT_WORD_LIMIT {
            if !acc.is_empty() {
                chunks.push(ParsedSectionChunk {
                    heading: heading.to_string(),
                    content: acc.clone(),
                    word_count: acc_words,
                });
                acc.clear();
                acc_words = 0;
            }
            // Oversized single paragraph: split cleanly on sentence or line boundaries.
            let mut sub = String::new();
            let mut sub_words = 0usize;
            for token in para.split_inclusive(['.', '!', '?', '\n']) {
                let tw = word_count(token);
                if sub_words > 0 && sub_words + tw > SECTION_CHUNK_TARGET_WORDS {
                    let clean = sub.trim().to_string();
                    if !clean.is_empty() {
                        chunks.push(ParsedSectionChunk {
                            heading: heading.to_string(),
                            content: clean,
                            word_count: sub_words,
                        });
                    }
                    sub.clear();
                    sub_words = 0;
                }
                sub.push_str(token);
                sub_words += tw;
            }
            let clean = sub.trim().to_string();
            if !clean.is_empty() {
                chunks.push(ParsedSectionChunk {
                    heading: heading.to_string(),
                    content: clean,
                    word_count: sub_words.max(1),
                });
            }
            continue;
        }

        if acc_words > 0 && acc_words + pw > SECTION_CHUNK_TARGET_WORDS {
            chunks.push(ParsedSectionChunk {
                heading: heading.to_string(),
                content: acc.clone(),
                word_count: acc_words,
            });
            acc.clear();
            acc_words = 0;
        }
        if !acc.is_empty() {
            acc.push_str("\n\n");
        }
        acc.push_str(&para);
        acc_words += pw;
    }

    if !acc.trim().is_empty() {
        chunks.push(ParsedSectionChunk {
            heading: heading.to_string(),
            content: acc,
            word_count: acc_words.max(1),
        });
    }

    chunks
}

pub(crate) fn parse_note_structure(
    title: &str,
    body: &str,
) -> (
    Vec<ParsedSectionChunk>,
    Vec<NoteSectionOutline>,
    Vec<NoteTaskItem>,
    Vec<String>,
) {
    let mut heading_stack: Vec<(usize, String)> = Vec::new();
    let mut raw_sections: Vec<(String, String)> = Vec::new();
    let mut cur_heading = "Overview".to_string();
    let mut cur_buf = String::new();
    let mut in_code_fence = false;
    let mut tasks: Vec<NoteTaskItem> = Vec::new();

    for (idx, line) in body.lines().enumerate() {
        let trimmed = line.trim_start();
        if trimmed.starts_with("```") || trimmed.starts_with("~~~") {
            in_code_fence = !in_code_fence;
        }

        if !in_code_fence {
            if let Some((level, h_text)) = parse_markdown_heading(line) {
                if !cur_buf.trim().is_empty() {
                    raw_sections.push((cur_heading.clone(), cur_buf.clone()));
                }
                cur_buf.clear();

                while let Some(&(top_lvl, _)) = heading_stack.last() {
                    if top_lvl >= level {
                        heading_stack.pop();
                    } else {
                        break;
                    }
                }
                // Skip duplicating the note's H1 title if it matches `title`
                if !(level == 1 && h_text.eq_ignore_ascii_case(title) && heading_stack.is_empty()) {
                    heading_stack.push((level, h_text));
                }
                if heading_stack.is_empty() {
                    cur_heading = "Overview".to_string();
                } else {
                    cur_heading = heading_stack
                        .iter()
                        .map(|(_, s)| s.as_str())
                        .collect::<Vec<_>>()
                        .join(" > ");
                }
                continue;
            }

            // Detect Markdown tasks: `- [ ] ...` or `* [ ] ...` or `- [x] ...`
            let list_rest = trimmed
                .strip_prefix("- ")
                .or_else(|| trimmed.strip_prefix("* "))
                .or_else(|| trimmed.strip_prefix("+ "));
            if let Some(after_bullet) = list_rest {
                if let Some(task_text) = after_bullet.strip_prefix("[ ] ") {
                    let clean = task_text.trim();
                    if !clean.is_empty() {
                        tasks.push(NoteTaskItem {
                            text: clean.to_string(),
                            done: false,
                            section: cur_heading.clone(),
                            line_number: idx + 1,
                        });
                    }
                } else if let Some(task_text) = after_bullet
                    .strip_prefix("[x] ")
                    .or_else(|| after_bullet.strip_prefix("[X] "))
                {
                    let clean = task_text.trim();
                    if !clean.is_empty() {
                        tasks.push(NoteTaskItem {
                            text: clean.to_string(),
                            done: true,
                            section: cur_heading.clone(),
                            line_number: idx + 1,
                        });
                    }
                }
            }
        }

        if !cur_buf.is_empty() {
            cur_buf.push('\n');
        }
        cur_buf.push_str(line);
    }

    if !cur_buf.trim().is_empty() {
        raw_sections.push((cur_heading, cur_buf));
    }

    if raw_sections.is_empty() && !title.trim().is_empty() {
        raw_sections.push(("Overview".to_string(), title.trim().to_string()));
    }

    let mut outlines: Vec<NoteSectionOutline> = Vec::new();
    let mut chunks: Vec<ParsedSectionChunk> = Vec::new();
    for (heading, section_body) in &raw_sections {
        let wc = word_count(section_body);
        if wc > 0 {
            outlines.push(NoteSectionOutline {
                heading: heading.clone(),
                word_count: wc,
            });
            chunks.extend(chunk_section_paragraphs(heading, section_body));
        }
    }

    let links = extract_note_links(body);
    (chunks, outlines, tasks, links)
}

pub fn extract_note_links(body: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut push_unique = |target: &str| {
        let clean = target
            .split('#')
            .next()
            .unwrap_or("")
            .trim()
            .trim_matches('/');
        if !clean.is_empty()
            && !clean.starts_with("http://")
            && !clean.starts_with("https://")
            && !clean.starts_with("mailto:")
            && !out.iter().any(|e| e.eq_ignore_ascii_case(clean))
        {
            out.push(clean.to_string());
        }
    };

    // 1. [[Wiki Links]] or [[Target|Display]] (ignoring ![[image.png]])
    let bytes = body.as_bytes();
    let mut i = 0usize;
    while i + 3 < bytes.len() {
        if bytes[i] == b'[' && bytes[i + 1] == b'[' {
            let is_embed = i > 0 && bytes[i - 1] == b'!';
            if let Some(rel_end) = body[i + 2..].find("]]") {
                let inside = &body[i + 2..i + 2 + rel_end];
                if !is_embed && !inside.contains('\n') {
                    let target = inside.split('|').next().unwrap_or(inside).trim();
                    let lower = target.to_ascii_lowercase();
                    let is_media = lower.ends_with(".png")
                        || lower.ends_with(".jpg")
                        || lower.ends_with(".jpeg")
                        || lower.ends_with(".gif")
                        || lower.ends_with(".svg")
                        || lower.ends_with(".pdf");
                    if !is_media {
                        push_unique(target);
                    }
                }
                i += 2 + rel_end + 2;
                continue;
            }
        }
        i += 1;
    }

    // 2. Relative Markdown links: [Label](Some%20Note.md)
    let mut rest = body;
    while let Some(close_bracket) = rest.find("](") {
        let before = &rest[..close_bracket];
        let is_image = before.ends_with('!');
        let after = &rest[close_bracket + 2..];
        if let Some(close_paren) = after.find(')') {
            let url = after[..close_paren].trim();
            if !is_image && !url.contains('\n') {
                let decoded = url.replace("%20", " ");
                let base_url = decoded.split('#').next().unwrap_or(&decoded).trim();
                if base_url.to_ascii_lowercase().ends_with(".md") {
                    push_unique(base_url);
                }
            }
            rest = &after[close_paren + 1..];
        } else {
            break;
        }
    }

    out
}

/// Converts Obsidian-style `[[Target]]` and `[[Target|Alias]]` links into standard readable
/// Markdown links `[Alias](Target.md)` while leaving fenced code blocks and embeds untouched.
pub fn convert_wikilinks_to_markdown(body: &str) -> String {
    let mut out = String::with_capacity(body.len() + 32);
    let mut in_fence = false;

    for (line_idx, line) in body.split_inclusive('\n').enumerate() {
        let _ = line_idx;
        let trimmed = line.trim_start();
        if trimmed.starts_with("```") || trimmed.starts_with("~~~") {
            in_fence = !in_fence;
            out.push_str(line);
            continue;
        }
        if in_fence || !line.contains("[[") {
            out.push_str(line);
            continue;
        }

        let bytes = line.as_bytes();
        let mut cursor = 0usize;
        while cursor < bytes.len() {
            if cursor + 3 < bytes.len() && bytes[cursor] == b'[' && bytes[cursor + 1] == b'[' {
                let is_embed = cursor > 0 && bytes[cursor - 1] == b'!';
                if let Some(rel_end) = line[cursor + 2..].find("]]") {
                    let inside = &line[cursor + 2..cursor + 2 + rel_end];
                    if !is_embed && !inside.trim().is_empty() {
                        let (raw_target, alias) = match inside.split_once('|') {
                            Some((t, a)) => (t.trim(), a.trim()),
                            None => (inside.trim(), inside.trim()),
                        };
                        let (note_part, anchor_part) = match raw_target.split_once('#') {
                            Some((n, a)) => (n.trim(), Some(a.trim())),
                            None => (raw_target, None),
                        };
                        let display = if alias.is_empty() {
                            if !note_part.is_empty() {
                                note_part
                            } else {
                                raw_target
                            }
                        } else {
                            alias
                        };
                        if note_part.is_empty() {
                            if let Some(anc) = anchor_part {
                                out.push_str(&format!("[{display}](#{})", anc.replace(' ', "-")));
                            } else {
                                out.push_str(display);
                            }
                        } else {
                            let target_md = if note_part.to_ascii_lowercase().ends_with(".md") {
                                note_part.to_string()
                            } else {
                                format!("{note_part}.md")
                            };
                            let encoded = target_md.replace(' ', "%20");
                            if let Some(anc) = anchor_part {
                                out.push_str(&format!(
                                    "[{display}]({encoded}#{})",
                                    anc.replace(' ', "-")
                                ));
                            } else {
                                out.push_str(&format!("[{display}]({encoded})"));
                            }
                        }
                        cursor += 2 + rel_end + 2;
                        continue;
                    }
                }
            }
            let ch = line[cursor..].chars().next().unwrap();
            out.push(ch);
            cursor += ch.len_utf8();
        }
    }

    out
}

/// True for a section the AI added with `append_to_note` ("## X (Added by your AI on DATE)" or
/// "## Added by your AI (DATE)"). Such a section is always "needs a check", whatever the note's
/// own label, until the user edits or verifies the note in the app.
pub fn is_ai_added_heading(heading: &str) -> bool {
    heading.contains("(Added by your AI on ") || heading.contains("Added by your AI (")
}

fn label_ai_read(summary: &mut NoteSummary, mixed: bool) {
    summary.trust = NoteTrust::Unconfirmed;
    summary.effective_trust_label = TrustLabel::Yellow;
    summary.plain_label = if mixed { "Includes AI additions (needs a check)" } else { "I think this (added by your AI, needs a check)" }.into();
    summary.source_label = if mixed { "Written by you with AI additions" } else { "Added by your AI" }.into();
}

pub fn effective_note_trust(
    trust: NoteTrust,
    verified_at: Option<&str>,
    updated_at: DateTime<Utc>,
    ageing_days: i64,
    now: DateTime<Utc>,
) -> (TrustLabel, bool, String) {
    match trust {
        NoteTrust::Verified => {
            let ref_dt = verified_at
                .and_then(parse_flexible_datetime)
                .unwrap_or(updated_at);
            let threshold = Duration::days(ageing_days.max(1));
            if now - ref_dt >= threshold {
                (
                    TrustLabel::Yellow,
                    true,
                    NoteTrust::Verified.plain_badge(true).to_string(),
                )
            } else {
                (
                    TrustLabel::Green,
                    false,
                    TrustLabel::Green.plain_text().to_string(),
                )
            }
        }
        NoteTrust::Unconfirmed => (
            TrustLabel::Yellow,
            false,
            NoteTrust::Unconfirmed.plain_badge(false).to_string(),
        ),
        NoteTrust::Draft => (
            TrustLabel::Yellow,
            false,
            NoteTrust::Draft.plain_badge(false).to_string(),
        ),
    }
}

pub(crate) fn write_bytes_atomic(target_path: &Path, bytes: &[u8]) -> Result<()> {
    if let Some(parent) = target_path.parent() {
        fs::create_dir_all(parent)?;
        let parent_meta = fs::symlink_metadata(parent)?;
        if is_symlink_or_reparse(&parent_meta) {
            return Err(StashError::InvalidInput(
                "Cannot save inside a shortcut or linked folder.".into(),
            ));
        }
    }
    if let Ok(existing_meta) = fs::symlink_metadata(target_path) {
        if is_symlink_or_reparse(&existing_meta) {
            return Err(StashError::InvalidInput(
                "Cannot overwrite a shortcut or linked file.".into(),
            ));
        }
    }

    let parent = target_path.parent().unwrap_or_else(|| Path::new("."));
    let tmp_name = format!(".tmp-{}.md.part", Uuid::new_v4());
    let tmp_path = parent.join(tmp_name);

    let write_res: Result<()> = (|| {
        let mut file = File::create(&tmp_path)?;
        file.write_all(bytes)?;
        file.sync_all()?;
        drop(file);
        fs::rename(&tmp_path, target_path)?;
        Ok(())
    })();

    if write_res.is_err() {
        let _ = fs::remove_file(&tmp_path);
    }
    write_res
}

impl Notebook {
    pub fn notes_dir(&self) -> PathBuf {
        self.data_dir().join(NOTES_DIRNAME)
    }

    pub fn forgotten_notes_dir(&self) -> PathBuf {
        self.notes_dir().join(FORGOTTEN_NOTES_DIRNAME)
    }

    pub(crate) fn is_in_memory(&self) -> bool {
        self.data_dir() == Path::new(":memory:")
    }

    pub(crate) fn resolve_safe_note_disk_path(&self, rel_path: &str) -> Result<(String, PathBuf)> {
        let clean_rel = validate_relative_note_path(rel_path)?;
        let notes_root = self.notes_dir();
        let mut cur = notes_root.clone();
        if notes_root.exists() {
            let root_meta = fs::symlink_metadata(&notes_root)?;
            if is_symlink_or_reparse(&root_meta) {
                return Err(StashError::InvalidInput(
                    "The Notes folder cannot be a shortcut or symbolic link.".into(),
                ));
            }
        }
        for seg in clean_rel.split('/') {
            cur.push(seg);
            if let Ok(meta) = fs::symlink_metadata(&cur) {
                if is_symlink_or_reparse(&meta) {
                    return Err(StashError::InvalidInput(
                        "Shortcuts and linked folders inside Notes are skipped for your safety."
                            .into(),
                    ));
                }
            }
        }
        Ok((clean_rel, cur))
    }

    /// Deletes ONLY files inside `<data_dir>/Notes/` (used by Settings -> Delete everything).
    /// Never follows symlinks or touches anything outside `Notes/`.
    pub(crate) fn clear_notes_dir_only(&self) -> Result<()> {
        if self.is_in_memory() {
            return Ok(());
        }
        let notes_root = self.notes_dir();
        if !notes_root.exists() {
            return Ok(());
        }
        let root_meta = fs::symlink_metadata(&notes_root)?;
        if is_symlink_or_reparse(&root_meta) {
            return Ok(());
        }
        Self::remove_children_safely(&notes_root)
    }

    pub(crate) fn remove_children_safely(dir: &Path) -> Result<()> {
        let Ok(entries) = fs::read_dir(dir) else {
            return Ok(());
        };
        for entry in entries.flatten() {
            let path = entry.path();
            let Ok(meta) = fs::symlink_metadata(&path) else {
                continue;
            };
            if is_symlink_or_reparse(&meta) {
                continue;
            }
            if meta.is_dir() {
                Self::remove_children_safely(&path)?;
                let _ = fs::remove_dir(&path);
            } else if meta.is_file() {
                let _ = fs::remove_file(&path);
            }
        }
        Ok(())
    }

    /// Walks `<data_dir>/Notes/` safely, returning `(rel_path, full_path, file_len, file_mtime_ms)`
    /// for all valid `.md` files while skipping `.forgotten`, hidden/system entries, and symlinks/junctions.
    fn collect_safe_note_files_on_disk(&self) -> Result<Vec<(String, PathBuf, i64, i64)>> {
        if self.is_in_memory() {
            return Ok(Vec::new());
        }
        let root = self.notes_dir();
        if !root.exists() {
            return Ok(Vec::new());
        }
        let root_meta = fs::symlink_metadata(&root)?;
        if is_symlink_or_reparse(&root_meta) || !root_meta.is_dir() {
            return Ok(Vec::new());
        }

        let mut out = Vec::new();
        Self::walk_notes_subdir(&root, "", &mut out)?;
        out.sort_by(|a, b| a.0.cmp(&b.0));
        Ok(out)
    }

    fn walk_notes_subdir(
        dir: &Path,
        rel_prefix: &str,
        out: &mut Vec<(String, PathBuf, i64, i64)>,
    ) -> Result<()> {
        let Ok(entries) = fs::read_dir(dir) else {
            return Ok(());
        };
        for entry in entries.flatten() {
            let path = entry.path();
            let Some(name) = path.file_name().and_then(|n| n.to_str()) else {
                continue;
            };
            let Ok(meta) = fs::symlink_metadata(&path) else {
                continue;
            };
            if is_symlink_or_reparse(&meta)
                || is_hidden_or_system_entry(name, &meta)
                || is_shortcut_extension(name)
            {
                continue;
            }
            let rel = if rel_prefix.is_empty() {
                name.to_string()
            } else {
                format!("{rel_prefix}/{name}")
            };
            if meta.is_dir() {
                Self::walk_notes_subdir(&path, &rel, out)?;
            } else if meta.is_file() && name.to_ascii_lowercase().ends_with(".md") {
                if validate_relative_note_path(&rel).is_ok() {
                    let len = meta.len() as i64;
                    let mtime = file_mtime_ms(&meta);
                    out.push((rel, path, len, mtime));
                }
            }
        }
        Ok(())
    }

    /// Reads and validates a single `.md` file from disk, skipping binary (`\0` or non-UTF8)
    /// or oversized (`> MAX_NOTE_CHARS`) files by returning `Ok(None)`.
    fn read_valid_markdown_file(path: &Path) -> Result<Option<String>> {
        let raw_bytes = match fs::read(path) {
            Ok(b) => b,
            Err(_) => return Ok(None),
        };
        // Quick byte ceiling: 500,000 UTF-8 characters can never exceed 2,000,000 bytes.
        if raw_bytes.len() > MAX_NOTE_CHARS * 4 || raw_bytes.contains(&0) {
            return Ok(None);
        }
        let Ok(text) = String::from_utf8(raw_bytes) else {
            return Ok(None);
        };
        if text.chars().count() > MAX_NOTE_CHARS {
            return Ok(None);
        }
        Ok(Some(text))
    }

    pub(crate) fn index_note_content_in_tx(
        &self,
        rel_path: &str,
        raw_markdown: &str,
        file_len: i64,
        file_mtime_ms_val: i64,
        default_source: NoteSource,
        default_trust: NoteTrust,
        preserve_pending_proposal: bool,
        now: DateTime<Utc>,
    ) -> Result<()> {
        let fallback_dt = datetime_from_ms(file_mtime_ms_val, now);
        let (fm, body) = parse_note_metadata(
            rel_path,
            raw_markdown,
            fallback_dt,
            default_source,
            default_trust,
        );
        let (folder, _) = infer_folder_and_project(rel_path);
        let (chunks, _outlines, tasks, links) = parse_note_structure(&fm.title, &body);

        let existing_proposal: Option<String> = if preserve_pending_proposal {
            self.conn
                .query_row(
                    "SELECT pending_proposal_json FROM notes_index WHERE rel_path = ?1",
                    params![rel_path],
                    |r| r.get::<_, Option<String>>(0),
                )
                .optional()?
                .flatten()
        } else {
            None
        };

        let open_tasks: Vec<NoteTaskItem> = tasks.into_iter().filter(|t| !t.done).collect();
        let open_tasks_json = serde_json::to_string(&open_tasks)?;
        let tags_json = serde_json::to_string(&fm.tags)?;
        let tags_joined = fm.tags.join(" ");
        let project_text = fm.project.clone().unwrap_or_default();
        let total_wc = word_count(&body) + word_count(&fm.title);
        let total_cc = raw_markdown.chars().count();

        self.conn.execute(
            "DELETE FROM note_sections_fts WHERE note_path = ?1",
            params![rel_path],
        )?;
        self.conn.execute(
            "DELETE FROM note_sections WHERE note_path = ?1",
            params![rel_path],
        )?;
        self.conn.execute(
            "DELETE FROM note_links WHERE from_path = ?1",
            params![rel_path],
        )?;

        self.conn.execute(
            "INSERT INTO notes_index (
                rel_path, folder, title, project, tags_json, source, trust, verified_at,
                created_at, updated_at, replaced_by, goal, status, next_step,
                word_count, char_count, file_len, file_mtime_ms, open_tasks_json, pending_proposal_json, privacy
             ) VALUES (
                ?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8,
                ?9, ?10, ?11, ?12, ?13, ?14,
                ?15, ?16, ?17, ?18, ?19, ?20, ?21
             )
             ON CONFLICT(rel_path) DO UPDATE SET
                folder = excluded.folder,
                title = excluded.title,
                project = excluded.project,
                tags_json = excluded.tags_json,
                source = excluded.source,
                trust = excluded.trust,
                verified_at = excluded.verified_at,
                created_at = excluded.created_at,
                updated_at = excluded.updated_at,
                replaced_by = excluded.replaced_by,
                goal = excluded.goal,
                status = excluded.status,
                next_step = excluded.next_step,
                word_count = excluded.word_count,
                char_count = excluded.char_count,
                file_len = excluded.file_len,
                file_mtime_ms = excluded.file_mtime_ms,
                open_tasks_json = excluded.open_tasks_json,
                pending_proposal_json = excluded.pending_proposal_json,
                privacy = excluded.privacy",
            params![
                rel_path,
                folder,
                fm.title,
                fm.project,
                tags_json,
                fm.source.as_frontmatter_str(),
                fm.trust.as_frontmatter_str(),
                fm.verified_at,
                fm.created.to_rfc3339(),
                fm.updated.to_rfc3339(),
                fm.replaced_by,
                fm.goal,
                fm.status,
                fm.next_step,
                total_wc as i64,
                total_cc as i64,
                file_len,
                file_mtime_ms_val,
                open_tasks_json,
                existing_proposal,
                fm.privacy.as_frontmatter_str()
            ],
        )?;

        {
            let mut sec_stmt = self.conn.prepare_cached(
                "INSERT INTO note_sections (id, note_path, section_idx, heading, content, word_count, embedding)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            )?;
            let mut fts_stmt = self.conn.prepare_cached(
                "INSERT INTO note_sections_fts (section_id, note_path, title, heading, project, tags, content)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            )?;

            for (idx, chunk) in chunks.iter().enumerate() {
                let sec_id = format!("{rel_path}::sec::{idx}");
                let embed_input = format!(
                    "{} {} {} {} {}",
                    fm.title, chunk.heading, project_text, tags_joined, chunk.content
                );
                let emb = encode_embedding(&compute_embedding(&embed_input));
                sec_stmt.execute(params![
                    sec_id,
                    rel_path,
                    idx as i64,
                    chunk.heading,
                    chunk.content,
                    chunk.word_count as i64,
                    emb
                ])?;
                fts_stmt.execute(params![
                    sec_id,
                    rel_path,
                    fm.title,
                    chunk.heading,
                    project_text,
                    tags_joined,
                    chunk.content
                ])?;
            }
        }

        if !links.is_empty() {
            let mut link_stmt = self
                .conn
                .prepare_cached("INSERT INTO note_links (from_path, target) VALUES (?1, ?2)")?;
            for target in &links {
                link_stmt.execute(params![rel_path, target])?;
            }
        }

        Ok(())
    }

    pub(crate) fn sync_forgotten_sidecars_in_tx(&self) -> Result<()> {
        if self.is_in_memory() {
            return Ok(());
        }
        self.conn.execute("DELETE FROM notes_forgotten", [])?;
        let f_dir = self.forgotten_notes_dir();
        if !f_dir.exists() {
            return Ok(());
        }
        let Ok(meta) = fs::symlink_metadata(&f_dir) else {
            return Ok(());
        };
        if is_symlink_or_reparse(&meta) || !meta.is_dir() {
            return Ok(());
        }
        let Ok(entries) = fs::read_dir(&f_dir) else {
            return Ok(());
        };
        for entry in entries.flatten() {
            let path = entry.path();
            let Some(name) = path.file_name().and_then(|n| n.to_str()) else {
                continue;
            };
            if !name.ends_with(".json") {
                continue;
            }
            let Ok(emeta) = fs::symlink_metadata(&path) else {
                continue;
            };
            if is_symlink_or_reparse(&emeta) || !emeta.is_file() {
                continue;
            }
            if let Ok(raw) = fs::read_to_string(&path) {
                if let Ok(sidecar) = serde_json::from_str::<ForgottenNoteSidecar>(&raw) {
                    let md_file = f_dir.join(format!("{}.md", sidecar.trash_id));
                    if md_file.exists() {
                        let _ = self.conn.execute(
                            "INSERT OR REPLACE INTO notes_forgotten (trash_id, original_path, title, deleted_at)
                             VALUES (?1, ?2, ?3, ?4)",
                            params![
                                sidecar.trash_id,
                                sidecar.original_path,
                                sidecar.title,
                                sidecar.deleted_at
                            ],
                        );
                    }
                }
            }
        }
        Ok(())
    }

    /// Full rebuild of the entire SQLite note index purely from the `.md` files inside `Notes/`
    /// (and `.forgotten/` sidecars). Reports `(processed, total)` via callback.
    pub fn rebuild_notes_index_with_progress<F>(&self, mut on_progress: F) -> Result<usize>
    where
        F: FnMut(usize, usize),
    {
        if self.is_in_memory() {
            return Ok(0);
        }
        let files = self.collect_safe_note_files_on_disk()?;
        let total = files.len();
        let now = Utc::now();

        let own_tx = self.conn.is_autocommit();
        if own_tx {
            self.conn.execute_batch("BEGIN IMMEDIATE;")?;
        }
        let res: Result<usize> = (|| {
            self.conn.execute_batch(
                "DELETE FROM note_sections_fts;
                 DELETE FROM note_sections;
                 DELETE FROM note_links;
                 DELETE FROM notes_index;",
            )?;
            let mut indexed = 0usize;
            for (idx, (rel_path, disk_path, file_len, file_mtime)) in files.iter().enumerate() {
                if let Some(raw_md) = Self::read_valid_markdown_file(disk_path)? {
                    self.index_note_content_in_tx(
                        rel_path,
                        &raw_md,
                        *file_len,
                        *file_mtime,
                        NoteSource::You,
                        NoteTrust::Verified,
                        false,
                        now,
                    )?;
                    indexed += 1;
                }
                if (idx + 1) % 25 == 0 || idx + 1 == total {
                    on_progress(idx + 1, total);
                }
            }
            self.sync_forgotten_sidecars_in_tx()?;
            Ok(indexed)
        })();

        match res {
            Ok(count) => {
                if own_tx {
                    self.conn.execute_batch("COMMIT;")?;
                    let _ = self.ensure_daily_backup_at(Utc::now());
                }
                self.bump_write_gen();
                self.mark_notes_synced_now();
                Ok(count)
            }
            Err(e) => {
                if own_tx {
                    let _ = self.conn.execute_batch("ROLLBACK;");
                }
                Err(e)
            }
        }
    }

    pub fn rebuild_notes_index(&self) -> Result<usize> {
        self.rebuild_notes_index_with_progress(|_, _| {})
    }

    fn mark_notes_synced_now(&self) {
        let now_ms = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_millis() as u64)
            .unwrap_or(0);
        self.last_notes_sync_ms.store(now_ms, Ordering::Relaxed);
    }

    /// Incrementally syncs outside file edits in `<data_dir>/Notes/` by comparing `(file_len, file_mtime_ms)`.
    /// Unchanged files are never reopened; externally added or edited files are indexed in place
    /// without altering the user's `.md` file; externally deleted files are pruned from the index.
    pub fn sync_notes_index_incremental(&self) -> Result<usize> {
        if self.is_in_memory() {
            return Ok(0);
        }
        let disk_files = self.collect_safe_note_files_on_disk()?;
        let existing: HashMap<String, (i64, i64)> = {
            let mut stmt = self
                .conn
                .prepare("SELECT rel_path, file_len, file_mtime_ms FROM notes_index")?;
            let rows = stmt
                .query_map([], |r| {
                    Ok((
                        r.get::<_, String>(0)?,
                        (r.get::<_, i64>(1)?, r.get::<_, i64>(2)?),
                    ))
                })?
                .collect::<std::result::Result<HashMap<_, _>, _>>()?;
            rows
        };

        let mut to_upsert: Vec<(String, PathBuf, i64, i64)> = Vec::new();
        let mut seen_on_disk: HashSet<String> = HashSet::with_capacity(disk_files.len());

        for (rel, path, len, mtime) in disk_files {
            seen_on_disk.insert(rel.clone());
            match existing.get(&rel) {
                Some(&(old_len, old_mtime)) if old_len == len && old_mtime == mtime => {}
                _ => to_upsert.push((rel, path, len, mtime)),
            }
        }

        let to_remove: Vec<String> = existing
            .keys()
            .filter(|k| !seen_on_disk.contains(*k))
            .cloned()
            .collect();

        if to_upsert.is_empty() && to_remove.is_empty() {
            self.mark_notes_synced_now();
            return Ok(0);
        }

        let now = Utc::now();
        let own_tx = self.conn.is_autocommit();
        if own_tx {
            self.conn.execute_batch("BEGIN IMMEDIATE;")?;
        }

        let res: Result<usize> = (|| {
            let mut changed = 0usize;
            for gone in &to_remove {
                self.conn.execute(
                    "DELETE FROM note_sections_fts WHERE note_path = ?1",
                    params![gone],
                )?;
                self.conn.execute(
                    "DELETE FROM note_sections WHERE note_path = ?1",
                    params![gone],
                )?;
                self.conn.execute(
                    "DELETE FROM note_links WHERE from_path = ?1",
                    params![gone],
                )?;
                self.conn
                    .execute("DELETE FROM notes_index WHERE rel_path = ?1", params![gone])?;
                changed += 1;
            }

            for (rel, path, len, mtime) in &to_upsert {
                if let Some(raw_md) = Self::read_valid_markdown_file(path)? {
                    self.index_note_content_in_tx(
                        rel,
                        &raw_md,
                        *len,
                        *mtime,
                        NoteSource::You,
                        NoteTrust::Verified,
                        true,
                        now,
                    )?;
                    changed += 1;
                } else if existing.contains_key(rel) {
                    // File became oversized or binary externally: remove from active search index.
                    self.conn.execute(
                        "DELETE FROM note_sections_fts WHERE note_path = ?1",
                        params![rel],
                    )?;
                    self.conn.execute(
                        "DELETE FROM note_sections WHERE note_path = ?1",
                        params![rel],
                    )?;
                    self.conn
                        .execute("DELETE FROM notes_index WHERE rel_path = ?1", params![rel])?;
                    changed += 1;
                }
            }
            Ok(changed)
        })();

        match res {
            Ok(changed) => {
                if own_tx {
                    self.conn.execute_batch("COMMIT;")?;
                    if changed > 0 { let _ = self.ensure_daily_backup_at(Utc::now()); }
                }
                if changed > 0 {
                    self.bump_write_gen();
                }
                self.mark_notes_synced_now();
                Ok(changed)
            }
            Err(e) => {
                if own_tx {
                    let _ = self.conn.execute_batch("ROLLBACK;");
                }
                Err(e)
            }
        }
    }

    /// Throttled incremental sync used during `ask()` so rapid sequential queries on 5,000 notes
    /// do not walk the filesystem 10 times a second, while still catching external edits within 1.5s.
    pub(crate) fn sync_notes_if_due(&self) -> Result<()> {
        if self.is_in_memory() {
            return Ok(());
        }
        let now_ms = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_millis() as u64)
            .unwrap_or(0);
        let last = self.last_notes_sync_ms.load(Ordering::Relaxed);
        if last == 0 || now_ms.saturating_sub(last) >= 1_500 {
            let _ = self.sync_notes_index_incremental()?;
        }
        Ok(())
    }

    /// Atomically writes a note `.md` file inside `<data_dir>/Notes/` (or indexes directly for
    /// in-memory unit-test notebooks) and updates the SQLite index immediately.
    pub fn save_note_at(&self, input: SaveNoteInput, now: DateTime<Utc>) -> Result<NoteDocument> {
        self.save_note_inner_at(input, false, now)
    }

    /// `keep_verified_at`: keep the note's existing verification date instead of stamping today.
    /// Used when the AI only adds a section, which must not re-verify (or un-verify) the user's text.
    fn save_note_inner_at(
        &self,
        input: SaveNoteInput,
        keep_verified_at: bool,
        now: DateTime<Utc>,
    ) -> Result<NoteDocument> {
        let (clean_rel, disk_path) = self.resolve_safe_note_disk_path(&input.path)?;
        check_max_chars(&input.body, "note", MAX_NOTE_CHARS)?;
        if let Some(ref t) = input.title {
            check_max_chars(t, "note title", MAX_NOTE_TITLE_CHARS)?;
        }

        // Preserve `created_at` and existing metadata fields if updating an existing note.
        let existing_meta: Option<(DateTime<Utc>, NoteSource, NoteTrust, Option<String>, Option<String>, Option<String>, Option<String>, Option<String>)> = self
            .conn
            .query_row(
                "SELECT created_at, source, trust, verified_at, project, goal, status, next_step
                 FROM notes_index WHERE rel_path = ?1",
                params![clean_rel],
                |r| {
                    let c_raw: String = r.get(0)?;
                    let src_raw: String = r.get(1)?;
                    let tr_raw: String = r.get(2)?;
                    Ok((
                        parse_rfc3339_fast(&c_raw).unwrap_or(now),
                        NoteSource::parse(&src_raw),
                        NoteTrust::parse(&tr_raw),
                        r.get(3)?,
                        r.get(4)?,
                        r.get(5)?,
                        r.get(6)?,
                        r.get(7)?,
                    ))
                },
            )
            .optional()?;

        let (_, inferred_proj) = infer_folder_and_project(&clean_rel);
        let created = existing_meta.as_ref().map(|m| m.0).unwrap_or(now);
        let source = input
            .source
            .or_else(|| existing_meta.as_ref().map(|m| m.1))
            .unwrap_or(NoteSource::You);
        let trust = input
            .trust
            .or_else(|| existing_meta.as_ref().map(|m| m.2))
            .unwrap_or(match source {
                NoteSource::You => NoteTrust::Verified,
                NoteSource::YourAi | NoteSource::Imported => NoteTrust::Unconfirmed,
            });

        let verified_at = match trust {
            NoteTrust::Verified => {
                let kept = if keep_verified_at {
                    existing_meta.as_ref().and_then(|m| m.3.clone())
                } else {
                    None
                };
                Some(kept.unwrap_or_else(|| now.format("%Y-%m-%d").to_string()))
            }
            _ => None,
        };

        let title = input
            .title
            .map(|t| t.trim().to_string())
            .filter(|t| !t.is_empty())
            .unwrap_or_else(|| infer_title_from_body_or_path(&input.body, &clean_rel));

        let project = input
            .project
            .map(|p| p.trim().to_string())
            .filter(|p| !p.is_empty())
            .or_else(|| existing_meta.as_ref().and_then(|m| m.4.clone()))
            .or(inferred_proj);

        let existing_tags: Vec<String> = self
            .conn
            .query_row(
                "SELECT tags_json FROM notes_index WHERE rel_path = ?1",
                params![clean_rel],
                |r| r.get::<_, String>(0),
            )
            .optional()?
            .and_then(|j| serde_json::from_str(&j).ok())
            .unwrap_or_default();

        let tags = input
            .tags
            .map(|list| {
                list.into_iter()
                    .map(|t| t.trim().trim_start_matches('#').trim().to_string())
                    .filter(|t| !t.is_empty())
                    .collect::<Vec<_>>()
            })
            .unwrap_or(existing_tags);

        let replaced_by = match input.replaced_by {
            Some(ref r) if !r.trim().is_empty() => Some(validate_relative_note_path(r)?),
            _ => None,
        };

        let goal = input
            .goal
            .or_else(|| existing_meta.as_ref().and_then(|m| m.5.clone()));
        let status = input
            .status
            .or_else(|| existing_meta.as_ref().and_then(|m| m.6.clone()));
        let next_step = input
            .next_step
            .or_else(|| existing_meta.as_ref().and_then(|m| m.7.clone()));

        let existing_privacy: Option<NotePrivacy> = self
            .conn
            .query_row(
                "SELECT privacy FROM notes_index WHERE rel_path = ?1",
                params![clean_rel],
                |r| r.get::<_, Option<String>>(0),
            )
            .optional()?
            .flatten()
            .map(|p| NotePrivacy::parse(&p));
        let privacy = input.privacy.or(existing_privacy).unwrap_or_default();

        let fm = NoteFrontmatter {
            privacy,
            title,
            project,
            tags,
            created,
            updated: now,
            source,
            trust,
            verified_at,
            replaced_by,
            goal,
            status,
            next_step,
        };

        let serialized = serialize_frontmatter_and_body(&fm, &input.body);
        check_max_chars(&serialized, "note file", MAX_NOTE_CHARS)?;

        let (file_len, file_mtime) = if self.is_in_memory() {
            (serialized.len() as i64, now.timestamp_millis())
        } else {
            write_bytes_atomic(&disk_path, serialized.as_bytes())?;
            let meta = fs::symlink_metadata(&disk_path)?;
            (meta.len() as i64, file_mtime_ms(&meta))
        };

        let own_tx = self.conn.is_autocommit();
        if own_tx {
            self.conn.execute_batch("BEGIN IMMEDIATE;")?;
        }
        let idx_res = self.index_note_content_in_tx(
            &clean_rel,
            &serialized,
            file_len,
            file_mtime,
            source,
            trust,
            true,
            now,
        );
        match idx_res {
            Ok(()) => {
                if own_tx {
                    self.conn.execute_batch("COMMIT;")?;
                    let _ = self.ensure_daily_backup_at(now);
                }
                self.bump_write_gen();
                self.mark_notes_synced_now();
            }
            Err(e) => {
                if own_tx {
                    let _ = self.conn.execute_batch("ROLLBACK;");
                }
                return Err(e);
            }
        }

        self.get_note_document_from_raw(&clean_rel, &serialized, now)
    }

    pub fn save_note(&self, input: SaveNoteInput) -> Result<NoteDocument> {
        self.save_note_at(input, Utc::now())
    }

    /// Marks an existing note as replaced by a newer note (`replaced_by`), preserving the old `.md`
    /// file transparently while hiding it from default answers.
    pub fn mark_note_replaced_at(
        &self,
        old_path: &str,
        new_path: &str,
        now: DateTime<Utc>,
    ) -> Result<NoteDocument> {
        let clean_old = validate_relative_note_path(old_path)?;
        let clean_new = validate_relative_note_path(new_path)?;
        if clean_old.eq_ignore_ascii_case(&clean_new) {
            return Err(StashError::InvalidInput(
                "A note cannot replace itself.".into(),
            ));
        }
        let doc = self.get_note_at(&clean_old, now)?.ok_or_else(|| {
            StashError::NotFound(format!("Could not find note '{clean_old}'."))
        })?;
        self.save_note_at(
            SaveNoteInput {
                path: clean_old,
                title: Some(doc.summary.title),
                body: doc.body,
                project: doc.summary.project,
                tags: Some(doc.summary.tags),
                source: Some(doc.summary.source),
                trust: Some(doc.summary.trust),
                replaced_by: Some(clean_new),
                goal: doc.goal,
                status: doc.status,
                next_step: doc.next_step,
                privacy: None,
            },
            now,
        )
    }

    /// Updates a note's trust status (`verified`, `unconfirmed`, or `draft`) cleanly in frontmatter & index.
    pub fn set_note_trust_at(
        &self,
        path: &str,
        trust: NoteTrust,
        now: DateTime<Utc>,
    ) -> Result<NoteDocument> {
        let clean = validate_relative_note_path(path)?;
        let doc = self
            .get_note_at(&clean, now)?
            .ok_or_else(|| StashError::NotFound(format!("Note not found ({clean}).")))?;
        self.save_note_at(
            SaveNoteInput {
                path: clean,
                title: Some(doc.summary.title),
                body: doc.body,
                project: doc.summary.project,
                tags: Some(doc.summary.tags),
                source: Some(doc.summary.source),
                trust: Some(trust),
                replaced_by: doc.summary.replaced_by,
                goal: doc.goal,
                status: doc.status,
                next_step: doc.next_step,
                privacy: None,
            },
            now,
        )
    }

    pub fn set_note_trust(&self, path: &str, trust: NoteTrust) -> Result<NoteDocument> {
        self.set_note_trust_at(path, trust, Utc::now())
    }

    /// The user changes who may see a note (app only; no AI tool calls this).
    pub fn set_note_privacy_at(
        &self,
        path: &str,
        privacy: NotePrivacy,
        now: DateTime<Utc>,
    ) -> Result<NoteDocument> {
        let clean = validate_relative_note_path(path)?;
        let doc = self
            .get_note_at(&clean, now)?
            .ok_or_else(|| StashError::NotFound(format!("Note not found ({clean}).")))?;
        self.save_note_at(
            SaveNoteInput {
                path: clean,
                title: Some(doc.summary.title),
                body: doc.body,
                project: doc.summary.project,
                tags: Some(doc.summary.tags),
                source: Some(doc.summary.source),
                trust: Some(doc.summary.trust),
                replaced_by: doc.summary.replaced_by,
                goal: doc.goal,
                status: doc.status,
                next_step: doc.next_step,
                privacy: Some(privacy),
            },
            now,
        )
    }

    fn row_to_note_summary(
        row: &rusqlite::Row<'_>,
        ageing_days: i64,
        now: DateTime<Utc>,
    ) -> rusqlite::Result<NoteSummary> {
        let path: String = row.get(0)?;
        let folder: String = row.get(1)?;
        let title: String = row.get(2)?;
        let project: Option<String> = row.get(3)?;
        let tags_json: String = row.get(4)?;
        let source_raw: String = row.get(5)?;
        let trust_raw: String = row.get(6)?;
        let verified_at: Option<String> = row.get(7)?;
        let created_raw: String = row.get(8)?;
        let updated_raw: String = row.get(9)?;
        let replaced_by: Option<String> = row.get(10)?;
        let word_count_i64: i64 = row.get(11)?;
        let open_tasks_json: String = row.get(12)?;
        let pending_prop: Option<String> = row.get(13)?;
        let privacy = row
            .get::<_, Option<String>>("privacy")
            .ok()
            .flatten()
            .map(|p| NotePrivacy::parse(&p))
            .unwrap_or_default();

        let tags: Vec<String> = serde_json::from_str(&tags_json).unwrap_or_default();
        let open_tasks: Vec<NoteTaskItem> =
            serde_json::from_str(&open_tasks_json).unwrap_or_default();
        let source = NoteSource::parse(&source_raw);
        let trust = NoteTrust::parse(&trust_raw);
        let created_at = parse_rfc3339_fast(&created_raw).unwrap_or(now);
        let updated_at = parse_rfc3339_fast(&updated_raw).unwrap_or(created_at);

        let (effective_trust_label, aged_to_yellow, plain_label) = effective_note_trust(
            trust,
            verified_at.as_deref(),
            updated_at,
            ageing_days,
            now,
        );
        let is_replaced = replaced_by
            .as_ref()
            .map(|s| !s.trim().is_empty())
            .unwrap_or(false);

        Ok(NoteSummary {
            path,
            folder,
            title,
            project,
            tags,
            source,
            source_label: source.plain_label().to_string(),
            trust,
            effective_trust_label,
            plain_label,
            aged_to_yellow,
            verified_at,
            created_at,
            updated_at,
            age_text: format_age(updated_at, now),
            replaced_by,
            is_replaced,
            word_count: word_count_i64.max(0) as usize,
            open_task_count: open_tasks.len(),
            has_pending_proposal: pending_prop.is_some(),
            privacy,
        })
    }

    pub fn list_notes_at(
        &self,
        filter: NoteFilter,
        folder: Option<&str>,
        project: Option<&str>,
        query: Option<&str>,
        now: DateTime<Utc>,
    ) -> Result<Vec<NoteSummary>> {
        let _ = self.sync_notes_index_incremental()?;
        let _ = self.purge_expired_forgotten_notes_at(now)?;
        let ageing_days = self.get_ageing_days()?;

        let mut stmt = self.conn.prepare(
            "SELECT rel_path, folder, title, project, tags_json, source, trust, verified_at,
                    created_at, updated_at, replaced_by, word_count, open_tasks_json, pending_proposal_json, privacy
             FROM notes_index
             ORDER BY updated_at DESC",
        )?;
        let all_rows = stmt
            .query_map([], |r| Self::row_to_note_summary(r, ageing_days, now))?
            .collect::<std::result::Result<Vec<_>, _>>()?;

        let folder_filter = folder.map(|f| f.trim().trim_matches('/').to_string());
        let project_filter = project.map(|p| p.trim().to_string()).filter(|p| !p.is_empty());
        let q = query.map(|s| s.trim().to_ascii_lowercase()).unwrap_or_default();

        // Also check FTS matches if a query is provided so body text matches surface in note search!
        let fts_note_paths: HashSet<String> = if !q.is_empty() {
            self.fts_matching_note_paths(&q)
        } else {
            HashSet::new()
        };

        let hide_secret_notes = self.ai_view();
        let filtered = all_rows
            .into_iter()
            .filter(|n| !(hide_secret_notes && n.privacy == NotePrivacy::NeedsRedaction))
            .filter(|n| match filter {
                NoteFilter::Active => !n.is_replaced,
                NoteFilter::Verified => {
                    !n.is_replaced && n.trust == NoteTrust::Verified && !n.aged_to_yellow
                }
                NoteFilter::Unconfirmed => {
                    !n.is_replaced && (n.trust == NoteTrust::Unconfirmed || n.aged_to_yellow)
                }
                NoteFilter::Draft => !n.is_replaced && n.trust == NoteTrust::Draft,
                NoteFilter::Replaced => n.is_replaced,
                NoteFilter::All => true,
            })
            .filter(|n| {
                if let Some(ref ff) = folder_filter {
                    if !ff.is_empty() {
                        return n.folder.eq_ignore_ascii_case(ff)
                            || n.folder
                                .to_ascii_lowercase()
                                .starts_with(&format!("{}/", ff.to_ascii_lowercase()));
                    }
                }
                true
            })
            .filter(|n| {
                if let Some(ref pf) = project_filter {
                    return n
                        .project
                        .as_ref()
                        .map(|p| p.eq_ignore_ascii_case(pf))
                        .unwrap_or(false);
                }
                true
            })
            .filter(|n| {
                if q.is_empty() {
                    true
                } else {
                    n.title.to_ascii_lowercase().contains(&q)
                        || n.path.to_ascii_lowercase().contains(&q)
                        || n.tags.iter().any(|t| t.to_ascii_lowercase().contains(&q))
                        || n.project
                            .as_ref()
                            .map(|p| p.to_ascii_lowercase().contains(&q))
                            .unwrap_or(false)
                        || fts_note_paths.contains(&n.path)
                }
            })
            .collect();

        Ok(filtered)
    }

    pub fn list_notes(
        &self,
        filter: NoteFilter,
        folder: Option<&str>,
        project: Option<&str>,
        query: Option<&str>,
    ) -> Result<Vec<NoteSummary>> {
        self.list_notes_at(filter, folder, project, query, Utc::now())
    }

    pub fn list_note_folders(&self) -> Result<Vec<String>> {
        let _ = self.sync_notes_index_incremental()?;
        let mut stmt = self
            .conn
            .prepare("SELECT DISTINCT folder FROM notes_index WHERE folder != '' ORDER BY folder ASC")?;
        let rows = stmt
            .query_map([], |r| r.get::<_, String>(0))?
            .collect::<std::result::Result<Vec<_>, _>>()?;
        Ok(rows)
    }

    fn fts_matching_note_paths(&self, q: &str) -> HashSet<String> {
        let tokens: Vec<String> = q
            .split(|c: char| !c.is_alphanumeric())
            .filter(|t| t.len() >= 2)
            .map(|t| format!("\"{t}\"*"))
            .collect();
        if tokens.is_empty() {
            return HashSet::new();
        }
        let expr = tokens.join(" OR ");
        let Ok(mut stmt) = self.conn.prepare(
            "SELECT DISTINCT note_path FROM note_sections_fts WHERE note_sections_fts MATCH ?1 LIMIT 200",
        ) else {
            return HashSet::new();
        };
        let Ok(rows) = stmt.query_map(params![expr], |r| r.get::<_, String>(0)) else {
            return HashSet::new();
        };
        rows.flatten().collect()
    }

    fn get_note_document_from_raw(
        &self,
        clean_rel: &str,
        raw_md: &str,
        now: DateTime<Utc>,
    ) -> Result<NoteDocument> {
        let ageing_days = self.get_ageing_days()?;
        let summary = self
            .conn
            .query_row(
                "SELECT rel_path, folder, title, project, tags_json, source, trust, verified_at,
                        created_at, updated_at, replaced_by, word_count, open_tasks_json, pending_proposal_json, privacy
                 FROM notes_index WHERE rel_path = ?1",
                params![clean_rel],
                |r| Self::row_to_note_summary(r, ageing_days, now),
            )
            .optional()?
            .ok_or_else(|| StashError::NotFound(format!("Note not found ({clean_rel}).")))?;

        let (goal, status, next_step, pending_json): (
            Option<String>,
            Option<String>,
            Option<String>,
            Option<String>,
        ) = self.conn.query_row(
            "SELECT goal, status, next_step, pending_proposal_json FROM notes_index WHERE rel_path = ?1",
            params![clean_rel],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
        )?;

        let (_, body_slice) = split_frontmatter_and_body(raw_md);
        let body = body_slice.trim_start_matches(['\r', '\n']).to_string();
        let (_chunks, sections, tasks, outgoing_links) =
            parse_note_structure(&summary.title, &body);
        let open_tasks: Vec<NoteTaskItem> = tasks.into_iter().filter(|t| !t.done).collect();
        let pending_proposal = pending_json.and_then(|j| serde_json::from_str(&j).ok());

        Ok(NoteDocument {
            summary,
            body,
            raw_markdown: raw_md.to_string(),
            sections,
            open_tasks,
            outgoing_links,
            goal,
            status,
            next_step,
            pending_proposal,
        })
    }

    pub fn get_note_at(&self, rel_path: &str, now: DateTime<Utc>) -> Result<Option<NoteDocument>> {
        let _ = self.sync_notes_index_incremental()?;
        let (clean_rel, disk_path) = self.resolve_safe_note_disk_path(rel_path)?;

        let raw_md = if self.is_in_memory() {
            // Reconstruct from indexed sections for `:memory:` unit tests
            let exists: Option<String> = self
                .conn
                .query_row(
                    "SELECT title FROM notes_index WHERE rel_path = ?1",
                    params![clean_rel],
                    |r| r.get(0),
                )
                .optional()?;
            let Some(title) = exists else {
                return Ok(None);
            };
            let mut stmt = self.conn.prepare(
                "SELECT heading, content FROM note_sections WHERE note_path = ?1 ORDER BY section_idx ASC",
            )?;
            let parts = stmt
                .query_map(params![clean_rel], |r| {
                    Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?))
                })?
                .collect::<std::result::Result<Vec<_>, _>>()?;
            let mut body = String::new();
            let mut last_h = String::new();
            for (h, c) in parts {
                if h != "Overview" && h != last_h {
                    let leaf = h.rsplit(" > ").next().unwrap_or(&h);
                    body.push_str(&format!("## {leaf}\n\n"));
                    last_h = h;
                }
                body.push_str(&c);
                body.push_str("\n\n");
            }
            format!("---\ntitle: {title}\n---\n\n{}", body.trim())
        } else {
            if !disk_path.exists() {
                return Ok(None);
            }
            let Some(text) = Self::read_valid_markdown_file(&disk_path)? else {
                return Ok(None);
            };
            text
        };

        Ok(Some(
            self.get_note_document_from_raw(&clean_rel, &raw_md, now)?,
        ))
    }

    pub fn get_note(&self, rel_path: &str) -> Result<Option<NoteDocument>> {
        self.get_note_at(rel_path, Utc::now())
    }

    /// Reads either a single section of a note, a compact heading outline (default for long notes),
    /// or the full note body (only when `full == true`, capped to `max_full_words`).
    pub fn read_note_section_or_outline_at(
        &self,
        rel_path: &str,
        section_query: Option<&str>,
        full: bool,
        max_full_words: usize,
        now: DateTime<Utc>,
    ) -> Result<NoteReadResult> {
        let mut doc = self.get_note_at(rel_path, now)?.ok_or_else(|| {
            StashError::NotFound(format!(
                "Could not find a note at '{rel_path}'. Try search_notes first to see the exact note path."
            ))
        })?;
        if self.ai_view() && doc.summary.privacy == NotePrivacy::NeedsRedaction {
            return Err(StashError::InvalidInput(
                "That note is marked \"has secrets\", so it isn't shared with AI helpers. Ask the user if you need something from it."
                    .into(),
            ));
        }

        if let Some(sec_q) = section_query.map(str::trim).filter(|s| !s.is_empty()) {
            let lower_q = sec_q.to_ascii_lowercase();
            // Gather matching sections from the body
            let (chunks, _, _, _) = parse_note_structure(&doc.summary.title, &doc.body);
            let matched: Vec<&ParsedSectionChunk> = chunks
                .iter()
                .filter(|c| {
                    let h = c.heading.to_ascii_lowercase();
                    h == lower_q
                        || h.contains(&lower_q)
                        || h.rsplit(" > ")
                            .next()
                            .unwrap_or("")
                            .eq_ignore_ascii_case(sec_q)
                })
                .collect();

            if matched.is_empty() {
                if doc.sections.iter().any(|s| is_ai_added_heading(&s.heading)) {
                    label_ai_read(&mut doc.summary, true);
                }
                return Ok(NoteReadResult {
                    path: doc.summary.path,
                    title: doc.summary.title,
                    source_label: doc.summary.source_label,
                    trust: doc.summary.trust,
                    effective_trust_label: doc.summary.effective_trust_label,
                    plain_label: doc.summary.plain_label,
                    age_text: doc.summary.age_text,
                    replaced_by: doc.summary.replaced_by,
                    total_word_count: doc.summary.word_count,
                    returned_section: None,
                    content: None,
                    outline: doc.sections,
                    truncated: false,
                    privacy: doc.summary.privacy,
                });
            }

            let ai_count = matched.iter().filter(|c| is_ai_added_heading(&c.heading)).count();
            if ai_count > 0 { label_ai_read(&mut doc.summary, ai_count != matched.len()); }
            let heading_name = matched[0].heading.clone();
            let mut combined = String::new();
            let mut used_words = 0usize;
            let cap = max_full_words.clamp(100, DEFAULT_READ_NOTE_FULL_MAX_WORDS);
            let mut truncated = false;
            for c in matched {
                if used_words + c.word_count > cap && !combined.is_empty() {
                    truncated = true;
                    break;
                }
                if !combined.is_empty() {
                    combined.push_str("\n\n");
                }
                combined.push_str(&c.content);
                used_words += c.word_count;
            }

            return Ok(NoteReadResult {
                path: doc.summary.path,
                title: doc.summary.title,
                source_label: doc.summary.source_label,
                trust: doc.summary.trust,
                effective_trust_label: doc.summary.effective_trust_label,
                plain_label: doc.summary.plain_label,
                age_text: doc.summary.age_text,
                replaced_by: doc.summary.replaced_by,
                total_word_count: doc.summary.word_count,
                returned_section: Some(heading_name),
                content: Some(combined),
                outline: doc.sections,
                truncated,
                privacy: doc.summary.privacy,
            });
        }

        // If `full` was explicitly requested (or the note is tiny, <= 220 words with <= 1 section),
        // return body up to `max_full_words`. Otherwise return outline only!
        let auto_short = doc.summary.word_count <= 220 && doc.sections.len() <= 1;
        if doc.sections.iter().any(|s| is_ai_added_heading(&s.heading)) {
            let mixed = doc.sections.iter().any(|s| !is_ai_added_heading(&s.heading));
            label_ai_read(&mut doc.summary, mixed);
        }
        if full || auto_short {
            let cap = max_full_words.clamp(100, DEFAULT_READ_NOTE_FULL_MAX_WORDS);
            let (content, truncated) = truncate_to_words(&doc.body, cap);
            Ok(NoteReadResult {
                path: doc.summary.path,
                title: doc.summary.title,
                source_label: doc.summary.source_label,
                trust: doc.summary.trust,
                effective_trust_label: doc.summary.effective_trust_label,
                plain_label: doc.summary.plain_label,
                age_text: doc.summary.age_text,
                replaced_by: doc.summary.replaced_by,
                total_word_count: doc.summary.word_count,
                returned_section: Some("Full note".to_string()),
                content: Some(content),
                outline: doc.sections,
                truncated,
                privacy: doc.summary.privacy,
            })
        } else {
            Ok(NoteReadResult {
                path: doc.summary.path,
                title: doc.summary.title,
                source_label: doc.summary.source_label,
                trust: doc.summary.trust,
                effective_trust_label: doc.summary.effective_trust_label,
                plain_label: doc.summary.plain_label,
                age_text: doc.summary.age_text,
                replaced_by: doc.summary.replaced_by,
                total_word_count: doc.summary.word_count,
                returned_section: None,
                content: None,
                outline: doc.sections,
                truncated: false,
                privacy: doc.summary.privacy,
            })
        }
    }

    /// Moves a note into `Notes/.forgotten/<trash_id>.md` for 30 days with Undo.
    /// Never deletes anything outside `Notes/`.
    pub fn forget_note_at(&self, rel_path: &str, now: DateTime<Utc>) -> Result<ForgottenNoteSummary> {
        if self.is_in_memory() {
            return Err(StashError::InvalidInput(
                "Note files require a folder-backed notebook.".into(),
            ));
        }
        let _ = self.sync_notes_index_incremental()?;
        let (clean_rel, disk_path) = self.resolve_safe_note_disk_path(rel_path)?;
        if !disk_path.exists() {
            return Err(StashError::NotFound(format!(
                "Could not find note '{clean_rel}'."
            )));
        }
        let title: String = self
            .conn
            .query_row(
                "SELECT title FROM notes_index WHERE rel_path = ?1",
                params![clean_rel],
                |r| r.get(0),
            )
            .optional()?
            .unwrap_or_else(|| infer_title_from_body_or_path("", &clean_rel));

        let f_dir = self.forgotten_notes_dir();
        fs::create_dir_all(&f_dir)?;
        let f_meta = fs::symlink_metadata(&f_dir)?;
        if is_symlink_or_reparse(&f_meta) {
            return Err(StashError::InvalidInput(
                "The forgotten-notes folder cannot be a symbolic link.".into(),
            ));
        }

        let trash_id = Uuid::new_v4().to_string();
        let trash_md = f_dir.join(format!("{trash_id}.md"));
        let trash_json = f_dir.join(format!("{trash_id}.json"));
        let sidecar = ForgottenNoteSidecar {
            trash_id: trash_id.clone(),
            original_path: clean_rel.clone(),
            title: title.clone(),
            deleted_at: now.to_rfc3339(),
        };
        write_bytes_atomic(&trash_json, serde_json::to_string_pretty(&sidecar)?.as_bytes())?;
        fs::rename(&disk_path, &trash_md)?;

        let own_tx = self.conn.is_autocommit();
        if own_tx {
            self.conn.execute_batch("BEGIN IMMEDIATE;")?;
        }
        let db_res: Result<()> = (|| {
            self.conn.execute(
                "DELETE FROM note_sections_fts WHERE note_path = ?1",
                params![clean_rel],
            )?;
            self.conn.execute(
                "DELETE FROM note_sections WHERE note_path = ?1",
                params![clean_rel],
            )?;
            self.conn.execute(
                "DELETE FROM note_links WHERE from_path = ?1",
                params![clean_rel],
            )?;
            self.conn.execute(
                "DELETE FROM notes_index WHERE rel_path = ?1",
                params![clean_rel],
            )?;
            self.conn.execute(
                "INSERT INTO notes_forgotten (trash_id, original_path, title, deleted_at)
                 VALUES (?1, ?2, ?3, ?4)",
                params![trash_id, clean_rel, title, now.to_rfc3339()],
            )?;
            Ok(())
        })();

        match db_res {
            Ok(()) => {
                if own_tx {
                    self.conn.execute_batch("COMMIT;")?;
                }
                self.bump_write_gen();
                self.mark_notes_synced_now();
            }
            Err(e) => {
                if own_tx {
                    let _ = self.conn.execute_batch("ROLLBACK;");
                }
                return Err(e);
            }
        }

        Ok(ForgottenNoteSummary {
            trash_id,
            original_path: clean_rel,
            title,
            deleted_at: now,
            age_text: format_age(now, now),
            days_left: FORGOTTEN_RETENTION_DAYS,
        })
    }

    pub fn forget_note(&self, rel_path: &str) -> Result<ForgottenNoteSummary> {
        self.forget_note_at(rel_path, Utc::now())
    }

    pub fn restore_forgotten_note_at(
        &self,
        trash_id: &str,
        now: DateTime<Utc>,
    ) -> Result<NoteDocument> {
        check_max_chars(trash_id, "forgotten note id", 128)?;
        if !trash_id
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-')
        {
            return Err(StashError::InvalidInput("Invalid forgotten note id.".into()));
        }
        let _ = self.purge_expired_forgotten_notes_at(now)?;

        let row: Option<(String, String)> = self
            .conn
            .query_row(
                "SELECT original_path, title FROM notes_forgotten WHERE trash_id = ?1",
                params![trash_id],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()?;
        let Some((orig_path, _title)) = row else {
            return Err(StashError::NotFound(
                "That forgotten note could not be found (or its 30-day recovery window ended)."
                    .into(),
            ));
        };

        let f_dir = self.forgotten_notes_dir();
        let trash_md = f_dir.join(format!("{trash_id}.md"));
        let trash_json = f_dir.join(format!("{trash_id}.json"));
        if !trash_md.exists() {
            return Err(StashError::NotFound(
                "That forgotten note file is no longer in the 30-day bin.".into(),
            ));
        }

        let (mut target_rel, mut target_disk) = self.resolve_safe_note_disk_path(&orig_path)?;
        if target_disk.exists() {
            let stem = target_rel.strip_suffix(".md").unwrap_or(&target_rel);
            let candidate = format!("{stem} (restored).md");
            let (c_rel, c_disk) = self.resolve_safe_note_disk_path(&candidate)?;
            target_rel = c_rel;
            target_disk = c_disk;
        }

        if let Some(parent) = target_disk.parent() {
            fs::create_dir_all(parent)?;
        }
        fs::rename(&trash_md, &target_disk)?;
        let _ = fs::remove_file(&trash_json);

        let raw_md = Self::read_valid_markdown_file(&target_disk)?.ok_or_else(|| {
            StashError::InvalidInput("Restored note could not be read as plain text.".into())
        })?;
        let meta = fs::symlink_metadata(&target_disk)?;

        let own_tx = self.conn.is_autocommit();
        if own_tx {
            self.conn.execute_batch("BEGIN IMMEDIATE;")?;
        }
        let db_res: Result<()> = (|| {
            self.conn.execute(
                "DELETE FROM notes_forgotten WHERE trash_id = ?1",
                params![trash_id],
            )?;
            self.index_note_content_in_tx(
                &target_rel,
                &raw_md,
                meta.len() as i64,
                file_mtime_ms(&meta),
                NoteSource::You,
                NoteTrust::Verified,
                false,
                now,
            )?;
            Ok(())
        })();

        match db_res {
            Ok(()) => {
                if own_tx {
                    self.conn.execute_batch("COMMIT;")?;
                }
                self.bump_write_gen();
                self.mark_notes_synced_now();
            }
            Err(e) => {
                if own_tx {
                    let _ = self.conn.execute_batch("ROLLBACK;");
                }
                return Err(e);
            }
        }

        self.get_note_document_from_raw(&target_rel, &raw_md, now)
    }

    pub fn restore_forgotten_note(&self, trash_id: &str) -> Result<NoteDocument> {
        self.restore_forgotten_note_at(trash_id, Utc::now())
    }

    pub fn list_forgotten_notes_at(&self, now: DateTime<Utc>) -> Result<Vec<ForgottenNoteSummary>> {
        let _ = self.purge_expired_forgotten_notes_at(now)?;
        let mut stmt = self.conn.prepare(
            "SELECT trash_id, original_path, title, deleted_at
             FROM notes_forgotten
             ORDER BY deleted_at DESC",
        )?;
        let rows = stmt
            .query_map([], |r| {
                let trash_id: String = r.get(0)?;
                let original_path: String = r.get(1)?;
                let title: String = r.get(2)?;
                let del_raw: String = r.get(3)?;
                let deleted_at = parse_rfc3339_fast(&del_raw).unwrap_or(now);
                let elapsed = (now - deleted_at).num_days().max(0);
                let days_left = (FORGOTTEN_RETENTION_DAYS - elapsed).max(0);
                Ok(ForgottenNoteSummary {
                    trash_id,
                    original_path,
                    title,
                    deleted_at,
                    age_text: format_age(deleted_at, now),
                    days_left,
                })
            })?
            .collect::<std::result::Result<Vec<_>, _>>()?;
        Ok(rows)
    }

    pub fn list_forgotten_notes(&self) -> Result<Vec<ForgottenNoteSummary>> {
        self.list_forgotten_notes_at(Utc::now())
    }

    /// Removes ONLY expired files inside `Notes/.forgotten/` older than 30 days.
    pub fn purge_expired_forgotten_notes_at(&self, now: DateTime<Utc>) -> Result<usize> {
        if self.is_in_memory() {
            return Ok(0);
        }
        let rows: Vec<(String, String)> = {
            let mut stmt = self
                .conn
                .prepare("SELECT trash_id, deleted_at FROM notes_forgotten")?;
            let collected = stmt
                .query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))?
                .collect::<std::result::Result<Vec<_>, _>>()?;
            collected
        };

        let mut expired = Vec::new();
        for (tid, del_raw) in rows {
            if let Some(dt) = parse_rfc3339_fast(&del_raw) {
                if now - dt >= Duration::days(FORGOTTEN_RETENTION_DAYS) {
                    expired.push(tid);
                }
            }
        }
        if expired.is_empty() {
            return Ok(0);
        }

        let f_dir = self.forgotten_notes_dir();
        if f_dir.exists() {
            if let Ok(meta) = fs::symlink_metadata(&f_dir) {
                if !is_symlink_or_reparse(&meta) && meta.is_dir() {
                    for tid in &expired {
                        if tid.chars().all(|c| c.is_ascii_alphanumeric() || c == '-') {
                            let _ = fs::remove_file(f_dir.join(format!("{tid}.md")));
                            let _ = fs::remove_file(f_dir.join(format!("{tid}.json")));
                        }
                    }
                }
            }
        }

        for tid in &expired {
            self.conn.execute(
                "DELETE FROM notes_forgotten WHERE trash_id = ?1",
                params![tid],
            )?;
        }
        Ok(expired.len())
    }

    // --- Section vector scan for librarian `ask()` ---

    pub(crate) fn scan_active_note_sections_and_words(
        &self,
        query_vec: Option<&[f32; EMBEDDING_DIM]>,
        fts_scores: &HashMap<String, f32>,
        safety_section_ids: &HashSet<String>,
        include_replaced: bool,
        trimmed_empty: bool,
    ) -> Result<(usize, usize, HashMap<String, f32>)> {
        let local_gen = self.local_write_gen();
        let data_version: i64 = self
            .conn
            .query_row("PRAGMA data_version;", [], |r| r.get(0))
            .unwrap_or(0);

        if include_replaced {
            // Uncached path when historical/replaced notes are explicitly requested
            let mut stmt = self.conn.prepare(
                "SELECT s.id, s.word_count, s.embedding
                 FROM note_sections s
                 JOIN notes_index n ON n.rel_path = s.note_path",
            )?;
            let mut rows = stmt.query([])?;
            let mut count = 0usize;
            let mut words = 0usize;
            let mut scores = HashMap::new();
            while let Some(row) = rows.next()? {
                count += 1;
                let id = row.get_ref(0)?.as_str().unwrap_or("").to_string();
                let wc = row.get_ref(1)?.as_i64().unwrap_or(0).max(0) as usize;
                words += wc;
                if !trimmed_empty {
                    if let Some(qv) = query_vec {
                        let blob = row.get_ref(2)?.as_blob().unwrap_or(&[]);
                        let mv = decode_embedding_fixed(blob).unwrap_or([0.0f32; EMBEDDING_DIM]);
                        let sim = cosine_similarity_fixed(qv, &mv).max(0.0);
                        if sim >= 0.14
                            || fts_scores.contains_key(&id)
                            || safety_section_ids.contains(&id)
                        {
                            scores.insert(id, sim);
                        }
                    } else if fts_scores.contains_key(&id) || safety_section_ids.contains(&id) {
                        scores.insert(id, 0.0);
                    }
                }
            }
            return Ok((count, words, scores));
        }

        let mut guard = self.section_vector_cache.lock().unwrap();
        let needs_rebuild = match guard.as_ref() {
            Some(cache) => cache.local_gen != local_gen || cache.sqlite_data_version != data_version,
            None => true,
        };

        if needs_rebuild {
            let mut stmt = self.conn.prepare(
                "SELECT s.id, s.word_count, s.embedding
                 FROM note_sections s
                 JOIN notes_index n ON n.rel_path = s.note_path
                 WHERE n.replaced_by IS NULL OR n.replaced_by = ''",
            )?;
            let mut rows = stmt.query([])?;
            let mut searched_words = 0usize;
            let mut ids = Vec::new();
            let mut vecs = Vec::new();
            while let Some(row) = rows.next()? {
                let id_str = row.get_ref(0)?.as_str().unwrap_or("").to_string();
                let wc = row.get_ref(1)?.as_i64().unwrap_or(0).max(0) as usize;
                searched_words += wc;
                let blob = row.get_ref(2)?.as_blob().unwrap_or(&[]);
                let fixed = decode_embedding_fixed(blob).unwrap_or([0.0f32; EMBEDDING_DIM]);
                ids.push(id_str);
                vecs.push(fixed);
            }
            *guard = Some(SectionVectorCache {
                local_gen,
                sqlite_data_version: data_version,
                searched_words,
                ids,
                vecs,
            });
        }

        let cache = guard.as_ref().unwrap();
        let active_count = cache.ids.len();
        let searched_words = cache.searched_words;
        let mut candidate_scores: HashMap<String, f32> = HashMap::new();

        if !trimmed_empty && active_count > 0 {
            if let Some(qv) = query_vec {
                for (id, mv) in cache.ids.iter().zip(cache.vecs.iter()) {
                    let sim = cosine_similarity_fixed(qv, mv).max(0.0);
                    if sim >= 0.14
                        || fts_scores.contains_key(id)
                        || safety_section_ids.contains(id)
                    {
                        candidate_scores.insert(id.clone(), sim);
                    }
                }
            } else {
                for id in fts_scores.keys().chain(safety_section_ids.iter()) {
                    candidate_scores.insert(id.clone(), 0.0);
                }
            }
        }

        Ok((active_count, searched_words, candidate_scores))
    }

    pub(crate) fn load_note_sections_by_ids(
        &self,
        ids: &[String],
        include_replaced: bool,
    ) -> Result<Vec<ActiveSectionScanRow>> {
        if ids.is_empty() {
            return Ok(Vec::new());
        }
        let sql = if include_replaced {
            "SELECT s.id, s.note_path, n.title, n.project, s.heading, s.content,
                    n.source, n.trust, n.verified_at, n.created_at, n.updated_at, n.replaced_by, n.privacy
             FROM note_sections s
             JOIN notes_index n ON n.rel_path = s.note_path
             WHERE s.id = ?1"
        } else {
            "SELECT s.id, s.note_path, n.title, n.project, s.heading, s.content,
                    n.source, n.trust, n.verified_at, n.created_at, n.updated_at, n.replaced_by, n.privacy
             FROM note_sections s
             JOIN notes_index n ON n.rel_path = s.note_path
             WHERE s.id = ?1 AND (n.replaced_by IS NULL OR n.replaced_by = '')"
        };
        let mut stmt = self.conn.prepare(sql)?;
        let mut out = Vec::with_capacity(ids.len());
        for id in ids {
            if let Some(row) = stmt
                .query_row(params![id], |r| {
                    let src_raw: String = r.get(6)?;
                    let tr_raw: String = r.get(7)?;
                    Ok(ActiveSectionScanRow {
                        section_id: r.get(0)?,
                        note_path: r.get(1)?,
                        note_title: r.get(2)?,
                        project: r.get(3)?,
                        heading: r.get(4)?,
                        content: r.get(5)?,
                        source: NoteSource::parse(&src_raw),
                        trust: NoteTrust::parse(&tr_raw),
                        verified_at: r.get(8)?,
                        created_raw: r.get(9)?,
                        updated_raw: r.get(10)?,
                        replaced_by: r.get(11)?,
                        privacy: r
                            .get::<_, Option<String>>(12)?
                            .map(|p| NotePrivacy::parse(&p))
                            .unwrap_or_default(),
                    })
                })
                .optional()?
            {
                out.push(row);
            }
        }
        Ok(out)
    }

    // --- Projects ("Pick up where I left off") ---

    pub fn list_projects_at(&self, now: DateTime<Utc>) -> Result<Vec<ProjectSummary>> {
        let _ = self.sync_notes_index_incremental()?;
        let ageing_days = self.get_ageing_days()?;

        let mut stmt = self.conn.prepare(
            "SELECT rel_path, folder, title, project, tags_json, source, trust, verified_at,
                    created_at, updated_at, replaced_by, word_count, open_tasks_json, pending_proposal_json,
                    goal, status, next_step, privacy
             FROM notes_index
             WHERE replaced_by IS NULL OR replaced_by = ''
             ORDER BY updated_at DESC",
        )?;

        struct ProjNoteRow {
            summary: NoteSummary,
            goal: Option<String>,
            status: Option<String>,
            next_step: Option<String>,
        }

        let rows = stmt
            .query_map([], |r| {
                Ok(ProjNoteRow {
                    summary: Self::row_to_note_summary(r, ageing_days, now)?,
                    goal: r.get(14)?,
                    status: r.get(15)?,
                    next_step: r.get(16)?,
                })
            })?
            .collect::<std::result::Result<Vec<_>, _>>()?;

        let last_views: HashMap<String, DateTime<Utc>> = {
            let mut vstmt = self
                .conn
                .prepare("SELECT project_name, last_viewed_at FROM project_views")?;
            let vrows = vstmt
                .query_map([], |r| {
                    let name: String = r.get(0)?;
                    let raw: String = r.get(1)?;
                    Ok((name.to_ascii_lowercase(), parse_rfc3339_fast(&raw).unwrap_or(now)))
                })?
                .collect::<std::result::Result<HashMap<_, _>, _>>()?;
            vrows
        };

        #[derive(Default)]
        struct Acc {
            canonical_name: String,
            overview_path: Option<String>,
            goal: Option<String>,
            status: Option<String>,
            next_step: Option<String>,
            note_count: usize,
            open_task_count: usize,
            changed_count: usize,
            latest_update: Option<DateTime<Utc>>,
            last_viewed: Option<DateTime<Utc>>,
        }

        let mut map: HashMap<String, Acc> = HashMap::new();
        for row in rows {
            // Rule Q: an AI never sees a "has secrets" note, including its goal and next step.
            if self.ai_view() && row.summary.privacy == NotePrivacy::NeedsRedaction {
                continue;
            }
            let Some(ref proj_name) = row.summary.project else {
                continue;
            };
            let trimmed = proj_name.trim();
            if trimmed.is_empty() {
                continue;
            }
            let key = trimmed.to_ascii_lowercase();
            let last_viewed = last_views.get(&key).copied();
            let entry = map.entry(key).or_insert_with(|| Acc {
                canonical_name: trimmed.to_string(),
                last_viewed,
                ..Acc::default()
            });

            entry.note_count += 1;
            entry.open_task_count += row.summary.open_task_count;
            if let Some(lv) = entry.last_viewed {
                if row.summary.updated_at > lv {
                    entry.changed_count += 1;
                }
            }
            if entry
                .latest_update
                .map(|cur| row.summary.updated_at > cur)
                .unwrap_or(true)
            {
                entry.latest_update = Some(row.summary.updated_at);
            }

            let is_overview = row
                .summary
                .path
                .rsplit('/')
                .next()
                .map(|n| n.eq_ignore_ascii_case(PROJECT_OVERVIEW_FILENAME))
                .unwrap_or(false);
            if is_overview {
                entry.overview_path = Some(row.summary.path.clone());
                if row.goal.is_some() {
                    entry.goal = row.goal;
                }
                if row.status.is_some() {
                    entry.status = row.status;
                }
                if row.next_step.is_some() {
                    entry.next_step = row.next_step;
                }
            } else {
                if entry.goal.is_none() && row.goal.is_some() {
                    entry.goal = row.goal;
                }
                if entry.status.is_none() && row.status.is_some() {
                    entry.status = row.status;
                }
                if entry.next_step.is_none() && row.next_step.is_some() {
                    entry.next_step = row.next_step;
                }
            }
        }

        let mut list: Vec<ProjectSummary> = map
            .into_values()
            .map(|acc| {
                let updated_at = acc.latest_update.unwrap_or(now);
                let safe_seg = sanitize_segment_for_note_name(&acc.canonical_name);
                let overview_path = acc.overview_path.unwrap_or_else(|| {
                    format!("{PROJECTS_SUBDIR}/{safe_seg}/{PROJECT_OVERVIEW_FILENAME}")
                });
                ProjectSummary {
                    name: acc.canonical_name,
                    overview_path,
                    goal: acc.goal.unwrap_or_default(),
                    status: acc.status.unwrap_or_else(|| "active".to_string()),
                    next_step: acc.next_step.unwrap_or_default(),
                    note_count: acc.note_count,
                    open_task_count: acc.open_task_count,
                    changed_since_last_view_count: acc.changed_count,
                    updated_at,
                    age_text: format_age(updated_at, now),
                    last_viewed_at: acc.last_viewed,
                }
            })
            .collect();

        list.sort_by(|a, b| b.updated_at.cmp(&a.updated_at));
        Ok(list)
    }

    /// Titles of private notes that `text` cites (by path, or by title the way replies cite notes), plus the private notes that
    /// supply `project`'s goal, status and next step. Replies built from several notes use this to
    /// carry the same "keep it private" notice a direct quote has.
    pub fn private_notes_behind(&self, text: &str, project: Option<&str>) -> Result<Vec<String>> {
        let mut stmt = self.conn.prepare(
            "SELECT title, rel_path, project, goal IS NOT NULL OR status IS NOT NULL OR next_step IS NOT NULL
             FROM notes_index WHERE privacy = 'private' ORDER BY title",
        )?;
        let rows = stmt.query_map([], |r| {
            Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?, r.get::<_, Option<String>>(2)?, r.get::<_, bool>(3)?))
        })?;
        // Replies cite a note as "(in Title)", "(Title)", "Note: Title" or "'Title'". A title that
        // only turns up as an ordinary word, such as "Plan", isn't a citation.
        let cites = |title: &str| {
            !title.is_empty()
                && text.match_indices(title).any(|(at, _)| {
                    let before = &text[..at];
                    ["(in ", "(", "Note: ", "'"].iter().any(|open| before.ends_with(open))
                        && !text[at + title.len()..].starts_with(char::is_alphanumeric)
                })
        };
        let mut titles = Vec::new();
        for row in rows {
            let (title, path, note_project, describes_project) = row?;
            let describes = describes_project
                && match (project, note_project.as_deref()) {
                    (Some(a), Some(b)) => a.trim().eq_ignore_ascii_case(b.trim()),
                    _ => false,
                };
            if describes || text.contains(&path) || cites(title.trim()) {
                titles.push(title);
            }
        }
        titles.dedup();
        Ok(titles)
    }

    pub fn list_projects(&self) -> Result<Vec<ProjectSummary>> {
        self.list_projects_at(Utc::now())
    }

    pub fn get_project_detail_at(
        &self,
        project_name: &str,
        record_view: bool,
        now: DateTime<Utc>,
    ) -> Result<ProjectDetail> {
        let trimmed = project_name.trim();
        if trimmed.is_empty() {
            return Err(StashError::InvalidInput("Please pick a project.".into()));
        }
        let projects = self.list_projects_at(now)?;
        let summary = projects
            .into_iter()
            .find(|p| p.name.eq_ignore_ascii_case(trimmed))
            .ok_or_else(|| {
                StashError::NotFound(format!("Project '{trimmed}' was not found."))
            })?;

        let all_notes = self.list_notes_at(
            NoteFilter::Active,
            None,
            Some(&summary.name),
            None,
            now,
        )?;

        let mut open_tasks: Vec<ProjectTaskEntry> = Vec::new();
        for note in &all_notes {
            let tasks_json: Option<String> = self
                .conn
                .query_row(
                    "SELECT open_tasks_json FROM notes_index WHERE rel_path = ?1",
                    params![note.path],
                    |r| r.get(0),
                )
                .optional()?;
            if let Some(raw_json) = tasks_json {
                let items: Vec<NoteTaskItem> = serde_json::from_str(&raw_json).unwrap_or_default();
                for t in items {
                    open_tasks.push(ProjectTaskEntry {
                        note_path: note.path.clone(),
                        note_title: note.title.clone(),
                        section: t.section,
                        text: t.text,
                        line_number: t.line_number,
                    });
                }
            }
        }

        let changed_since_last_view: Vec<NoteSummary> = match summary.last_viewed_at {
            Some(lv) => all_notes
                .iter()
                .filter(|n| n.updated_at > lv)
                .cloned()
                .collect(),
            None => Vec::new(),
        };

        let newest_notes: Vec<NoteSummary> = all_notes.iter().take(6).cloned().collect();

        if record_view {
            self.conn.execute(
                "INSERT INTO project_views (project_name, last_viewed_at)
                 VALUES (?1, ?2)
                 ON CONFLICT(project_name) DO UPDATE SET last_viewed_at = excluded.last_viewed_at",
                params![summary.name.to_ascii_lowercase(), now.to_rfc3339()],
            )?;
        }

        Ok(ProjectDetail {
            summary,
            open_tasks,
            changed_since_last_view,
            newest_notes,
            all_notes,
        })
    }

    pub fn save_project_overview_at(
        &self,
        name: &str,
        goal: &str,
        status: &str,
        next_step: &str,
        body: Option<&str>,
        now: DateTime<Utc>,
    ) -> Result<ProjectDetail> {
        let trimmed = name.trim();
        if trimmed.is_empty() {
            return Err(StashError::InvalidInput(
                "Please give your project a name.".into(),
            ));
        }
        check_max_chars(trimmed, "project name", 120)?;
        check_max_chars(goal, "project goal", 1_000)?;
        check_max_chars(status, "project status", 80)?;
        check_max_chars(next_step, "project next step", 1_000)?;

        let safe_seg = sanitize_segment_for_note_name(trimmed);
        let default_overview_path =
            format!("{PROJECTS_SUBDIR}/{safe_seg}/{PROJECT_OVERVIEW_FILENAME}");

        let existing = self
            .list_projects_at(now)?
            .into_iter()
            .find(|p| p.name.eq_ignore_ascii_case(trimmed));
        let overview_path = existing
            .as_ref()
            .map(|p| p.overview_path.clone())
            .unwrap_or(default_overview_path);

        let existing_doc = self.get_note_at(&overview_path, now)?;
        let resolved_body = match body {
            Some(b) => b.to_string(),
            None => existing_doc
                .as_ref()
                .map(|d| d.body.clone())
                .unwrap_or_else(|| {
                    format!(
                        "# {trimmed}\n\n## Overview\n\nKeep your notes, checklists, and decisions for **{trimmed}** in this project.\n"
                    )
                }),
        };

        self.save_note_at(
            SaveNoteInput {
                path: overview_path,
                title: Some(format!("{trimmed} Overview")),
                body: resolved_body,
                project: Some(trimmed.to_string()),
                tags: existing_doc.as_ref().map(|d| d.summary.tags.clone()),
                source: Some(NoteSource::You),
                trust: Some(NoteTrust::Verified),
                replaced_by: None,
                goal: Some(goal.trim().to_string()),
                status: Some(if status.trim().is_empty() {
                    "active".to_string()
                } else {
                    status.trim().to_string()
                }),
                next_step: Some(next_step.trim().to_string()),
                privacy: None,
            },
            now,
        )?;

        self.get_project_detail_at(trimmed, true, now)
    }

    // --- Safe AI note creation, appending, and user-note protection ---

    /// AI `write_note`:
    /// - Enforces rate limits (`AI_NOTE_WRITE_LIMIT_PER_MINUTE`) and size caps (`MAX_AI_NOTE_WRITE_CHARS`).
    /// - Stamps `source: your AI` (*"Written by your AI"*) and `trust: unconfirmed`.
    /// - NEVER overwrites or deletes a note written by the user (`source: you`): if the target path
    ///   already belongs to a user-written note, saves a pending replacement proposal for user review
    ///   in the app instead of overwriting the user's `.md` file!
    pub fn ai_write_note_at(
        &self,
        path: &str,
        title: Option<String>,
        content: &str,
        project: Option<String>,
        tags: Option<Vec<String>>,
        now: DateTime<Utc>,
    ) -> Result<(NoteDocument, bool)> {
        check_max_chars(content.trim(), "AI note", MAX_AI_NOTE_WRITE_CHARS)?;
        if content.trim().is_empty() {
            return Err(StashError::InvalidInput(
                "Note content cannot be empty.".into(),
            ));
        }
        self.check_and_record_ai_rate_at(
            "note_write",
            AI_NOTE_WRITE_LIMIT_PER_MINUTE,
            "Slow down a moment — your AI wrote several notes in the last minute. Please wait a minute before writing more notes.",
            now,
        )?;

        let (clean_rel, _) = self.resolve_safe_note_disk_path(path)?;
        if let Some(existing_doc) = self.get_note_at(&clean_rel, now)? {
            if existing_doc.summary.source != NoteSource::YourAi {
                // Protect user-written (or imported) note: store a proposed replacement instead of overwriting!
                let proposal = PendingAiNoteProposal {
                    proposed_title: title,
                    proposed_body: content.trim().to_string(),
                    summary: "Your AI suggested an updated version of this note for you to check."
                        .to_string(),
                    created_at: now,
                };
                self.conn.execute(
                    "UPDATE notes_index SET pending_proposal_json = ?1 WHERE rel_path = ?2",
                    params![serde_json::to_string(&proposal)?, clean_rel],
                )?;
                let refreshed = self.get_note_at(&clean_rel, now)?.unwrap();
                return Ok((refreshed, true));
            }
        }

        let doc = self.save_note_at(
            SaveNoteInput {
                path: clean_rel,
                title,
                body: content.trim().to_string(),
                project,
                tags,
                source: Some(NoteSource::YourAi),
                trust: Some(NoteTrust::Unconfirmed),
                replaced_by: None,
                goal: None,
                status: None,
                next_step: None,
                privacy: None,
            },
            now,
        )?;
        Ok((doc, false))
    }

    /// AI `append_to_note`:
    /// Appends a clearly marked `## Added by your AI (...)` section to the end of an existing note
    /// without altering or deleting any of the user's existing text. The note keeps its own trust
    /// label and verification date: only the AI's section is shown as "needs a check" (see
    /// `is_ai_added_heading`), so an AI can never downgrade a note the user verified.
    pub fn ai_append_to_note_at(
        &self,
        path: &str,
        heading: Option<&str>,
        content: &str,
        now: DateTime<Utc>,
    ) -> Result<NoteDocument> {
        let trimmed = content.trim();
        if trimmed.is_empty() {
            return Err(StashError::InvalidInput(
                "Appended note section cannot be empty.".into(),
            ));
        }
        check_max_chars(trimmed, "AI note addition", MAX_AI_NOTE_WRITE_CHARS)?;
        if let Some(h) = heading {
            check_max_chars(h, "section heading", MAX_NOTE_TITLE_CHARS)?;
            if h.chars().any(|c| c.is_control()) {
                return Err(StashError::InvalidInput("Please use a single line for the AI section heading.".into()));
            }
        }
        self.check_and_record_ai_rate_at(
            "note_write",
            AI_NOTE_WRITE_LIMIT_PER_MINUTE,
            "Slow down a moment — your AI wrote several note updates in the last minute. Please wait a minute before adding more.",
            now,
        )?;

        let (clean_rel, _) = self.resolve_safe_note_disk_path(path)?;
        let existing = self.get_note_at(&clean_rel, now)?.ok_or_else(|| {
            StashError::NotFound(format!(
                "Could not find note '{clean_rel}' to add to. Use write_note to create a new note."
            ))
        })?;

        let date_stamp = now.format("%Y-%m-%d").to_string();
        let section_header = match heading.map(str::trim).filter(|s| !s.is_empty()) {
            Some(custom) => format!("## {custom} (Added by your AI on {date_stamp})"),
            None => format!("## Added by your AI ({date_stamp})"),
        };

        let mut combined_body = existing.body.trim_end().to_string();
        // A code block the user left open would swallow the AI's heading, and the AI's text would
        // then read as the user's own.
        if let Some(fence) = open_code_fence(&combined_body) {
            combined_body.push('\n');
            combined_body.push_str(fence);
        }
        if !combined_body.is_empty() {
            combined_body.push_str("\n\n");
        }
        combined_body.push_str(&section_header);
        combined_body.push_str("\n\n");
        // All headings in the addition must stay under its labelled H2. Otherwise
        // an AI-supplied H1/H2 could escape the provenance marker in section reads.
        let mut in_fence = false;
        for (i, line) in trimmed.lines().enumerate() {
            if i > 0 { combined_body.push('\n'); }
            let fence = line.trim_start().starts_with("```") || line.trim_start().starts_with("~~~");
            if fence { in_fence = !in_fence; }
            if !in_fence && !fence {
                if let Some((level, text)) = parse_markdown_heading(line) {
                    combined_body.push_str(&format!("{} {text}", "#".repeat((level + 2).min(6))));
                    continue;
                }
            }
            combined_body.push_str(line);
        }
        combined_body.push('\n');
        if let Some(fence) = open_code_fence(&combined_body) {
            combined_body.push_str(fence);
            combined_body.push('\n');
        }

        check_max_chars(&combined_body, "note", MAX_NOTE_CHARS)?;

        // Keep `source`, `trust` and `verified_at` exactly as they were: the user's text is
        // unchanged, and the AI section is labelled "needs a check" on its own.
        self.save_note_inner_at(
            SaveNoteInput {
                path: clean_rel,
                title: Some(existing.summary.title),
                body: combined_body,
                project: existing.summary.project,
                tags: Some(existing.summary.tags),
                source: Some(existing.summary.source),
                trust: Some(existing.summary.trust),
                replaced_by: existing.summary.replaced_by,
                goal: existing.goal,
                status: existing.status,
                next_step: existing.next_step,
                privacy: None,
            },
            true,
            now,
        )
    }

    pub fn resolve_ai_note_proposal_at(
        &self,
        path: &str,
        accept: bool,
        now: DateTime<Utc>,
    ) -> Result<NoteDocument> {
        let (clean_rel, _) = self.resolve_safe_note_disk_path(path)?;
        let existing = self.get_note_at(&clean_rel, now)?.ok_or_else(|| {
            StashError::NotFound(format!("Could not find note '{clean_rel}'."))
        })?;

        let Some(proposal) = existing.pending_proposal else {
            return Ok(existing);
        };

        self.conn.execute(
            "UPDATE notes_index SET pending_proposal_json = NULL WHERE rel_path = ?1",
            params![clean_rel],
        )?;

        if !accept {
            return self
                .get_note_at(&clean_rel, now)?
                .ok_or_else(|| StashError::NotFound("Could not reload note.".into()));
        }

        self.save_note_at(
            SaveNoteInput {
                path: clean_rel,
                title: proposal.proposed_title.or(Some(existing.summary.title)),
                body: proposal.proposed_body,
                project: existing.summary.project,
                tags: Some(existing.summary.tags),
                source: Some(NoteSource::You),
                trust: Some(NoteTrust::Verified),
                replaced_by: existing.summary.replaced_by,
                goal: existing.goal,
                status: existing.status,
                next_step: existing.next_step,
                privacy: None,
            },
            now,
        )
    }

    pub fn read_note_section_or_outline(
        &self,
        rel_path: &str,
        section_query: Option<&str>,
        full: bool,
        max_full_words: usize,
    ) -> Result<NoteReadResult> {
        self.read_note_section_or_outline_at(rel_path, section_query, full, max_full_words, Utc::now())
    }

    pub fn get_project_detail(&self, project_name: &str, record_view: bool) -> Result<ProjectDetail> {
        self.get_project_detail_at(project_name, record_view, Utc::now())
    }

    pub fn save_project_overview(
        &self,
        name: &str,
        goal: &str,
        status: &str,
        next_step: &str,
        body: Option<&str>,
    ) -> Result<ProjectDetail> {
        self.save_project_overview_at(name, goal, status, next_step, body, Utc::now())
    }

    pub fn ai_write_note(
        &self,
        path: &str,
        title: Option<String>,
        content: &str,
        project: Option<String>,
        tags: Option<Vec<String>>,
    ) -> Result<(NoteDocument, bool)> {
        self.ai_write_note_at(path, title, content, project, tags, Utc::now())
    }

    pub fn ai_append_to_note(
        &self,
        path: &str,
        heading: Option<&str>,
        content: &str,
    ) -> Result<NoteDocument> {
        self.ai_append_to_note_at(path, heading, content, Utc::now())
    }

    pub fn resolve_ai_note_proposal(&self, path: &str, accept: bool) -> Result<NoteDocument> {
        self.resolve_ai_note_proposal_at(path, accept, Utc::now())
    }
}

fn truncate_to_words(text: &str, max_words: usize) -> (String, bool) {
    let mut count = 0usize;
    let mut in_word = false;

    for (idx, ch) in text.char_indices() {
        if ch.is_alphanumeric() {
            if !in_word {
                if count >= max_words {
                    return (text[..idx].trim_end().to_string(), true);
                }
                in_word = true;
                count += 1;
            }
        } else {
            in_word = false;
        }
    }
    (text.to_string(), false)
}
