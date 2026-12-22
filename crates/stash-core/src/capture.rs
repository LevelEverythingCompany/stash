//! The capture inbox (round 7, rule S): files `.md` and `.txt` notes dropped into one folder
//! (by default `<data_dir>/Inbox`, or a folder the user picks, such as one Google Drive syncs
//! from their phone) into `Notes/Inbox/`.
//!
//! Filing only reads the inbox folder. It never edits, moves or deletes anything there. A changed
//! file is filed as a new version and the older one is marked replaced. Nothing is ever read from
//! the network: a cloud folder only works because the cloud app syncs it to this computer.

use std::fs;
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

use chrono::{DateTime, Utc};
use rusqlite::{params, OptionalExtension};
use serde::{Deserialize, Serialize};

use crate::error::{Result, StashError};
use crate::notes::{
    is_hidden_or_system_entry, is_symlink_or_reparse, sanitize_segment_for_note_name, NotePrivacy,
    NoteSource, NoteTrust, SaveNoteInput,
};
use crate::secrets::has_secrets;
use crate::storage::Notebook;

pub const CAPTURE_DIRNAME: &str = "Inbox";
pub const CAPTURE_NOTES_FOLDER: &str = "Inbox";
pub const MAX_CAPTURE_FILE_BYTES: u64 = 2 * 1024 * 1024;
pub const MAX_CAPTURE_DEPTH: usize = 4;
pub const MAX_CAPTURE_FILES_PER_RUN: usize = 500;
pub const CAPTURE_INTERVAL_MINUTES: i64 = 5;

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CaptureSkip {
    pub file: String,
    pub reason: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CaptureReport {
    pub folder: String,
    pub new_notes: usize,
    pub new_versions: usize,
    pub unchanged: usize,
    pub skipped: usize,
    pub skipped_files: Vec<CaptureSkip>,
    pub filed: Vec<String>,
    pub marked_has_secrets: Vec<String>,
    pub finished_at: Option<DateTime<Utc>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CaptureSettings {
    /// The folder being watched, as a full path.
    pub folder: String,
    /// True when it's the default `Inbox` folder inside the notebook.
    pub is_default: bool,
    pub auto: bool,
    pub last_report: Option<CaptureReport>,
}

/// A 64-bit FNV-1a hash: only used to notice changed content, not for security.
fn content_hash(bytes: &[u8]) -> String {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for b in bytes {
        h ^= *b as u64;
        h = h.wrapping_mul(0x0100_0000_01b3);
    }
    format!("{h:016x}")
}

fn is_temp_name(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    name.starts_with("~$") || name.ends_with('~') || lower.ends_with(".tmp") || lower.ends_with(".part")
        || lower.ends_with(".crdownload")
}

struct Candidate {
    rel: String,
    path: PathBuf,
    size: u64,
    mtime_ms: i64,
}

impl Notebook {
    pub(crate) fn init_capture_schema(&self) -> Result<()> {
        self.conn.execute_batch(
            "
            CREATE TABLE IF NOT EXISTS capture_log (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                source_rel_path TEXT NOT NULL,
                size INTEGER NOT NULL,
                mtime_ms INTEGER NOT NULL,
                content_hash TEXT NOT NULL,
                filed_path TEXT NOT NULL,
                filed_at TEXT NOT NULL
            );
            CREATE INDEX IF NOT EXISTS idx_capture_log_source ON capture_log(source_rel_path, id);
            ",
        )?;
        Ok(())
    }

    /// The folder being watched: the user's chosen folder, or `<data_dir>/Inbox`.
    pub fn capture_folder(&self) -> Result<(PathBuf, bool)> {
        let chosen = self.get_setting("capture_folder")?.unwrap_or_default();
        if chosen.trim().is_empty() {
            Ok((self.data_dir().join(CAPTURE_DIRNAME), true))
        } else {
            Ok((PathBuf::from(chosen.trim()), false))
        }
    }

    pub fn capture_settings(&self) -> Result<CaptureSettings> {
        let (folder, is_default) = self.capture_folder()?;
        let auto = self.get_setting("capture_auto")?.map(|v| v != "false").unwrap_or(true);
        let last_report = self
            .get_setting("capture_last_report")?
            .and_then(|j| serde_json::from_str(&j).ok());
        Ok(CaptureSettings { folder: folder.display().to_string(), is_default, auto, last_report })
    }

    /// Sets the watched folder (empty = the default `Inbox`). The folder must already exist and
    /// must not be inside the notebook's own Notes folder.
    pub fn set_capture_folder(&self, folder: &str) -> Result<CaptureSettings> {
        let trimmed = folder.trim();
        if trimmed.is_empty() {
            self.set_setting("capture_folder", "")?;
            return self.capture_settings();
        }
        crate::storage::check_max_chars(trimmed, "folder", 1_000)?;
        let p = PathBuf::from(trimmed);
        if trimmed.starts_with("\\\\") || trimmed.starts_with("//") {
            return Err(StashError::InvalidInput(
                "Please pick a folder on this computer. Network folders aren't watched.".into(),
            ));
        }
        if !p.is_absolute() || !p.is_dir() {
            return Err(StashError::InvalidInput("Couldn't find that folder. Please pick it again.".into()));
        }
        let canon = fs::canonicalize(&p)?;
        let notes = fs::canonicalize(self.notes_dir()).unwrap_or_else(|_| self.notes_dir());
        if canon.starts_with(&notes) || notes.starts_with(&canon) {
            return Err(StashError::InvalidInput(
                "That folder is part of your notebook. Please pick a different folder.".into(),
            ));
        }
        self.set_setting("capture_folder", &p.display().to_string())?;
        self.capture_settings()
    }

    pub fn set_capture_auto(&self, on: bool) -> Result<()> {
        self.set_setting("capture_auto", if on { "true" } else { "false" })
    }

    fn collect_capture_candidates(&self, root: &Path, report: &mut CaptureReport) -> Vec<Candidate> {
        let mut out = Vec::new();
        let mut stack: Vec<(PathBuf, String, usize)> = vec![(root.to_path_buf(), String::new(), 0)];
        while let Some((dir, rel_dir, depth)) = stack.pop() {
            let Ok(entries) = fs::read_dir(&dir) else { continue };
            let mut entries: Vec<_> = entries.flatten().collect();
            entries.sort_by_key(|e| e.file_name());
            for entry in entries {
                let name = entry.file_name().to_string_lossy().to_string();
                let rel = if rel_dir.is_empty() { name.clone() } else { format!("{rel_dir}/{name}") };
                let Ok(meta) = fs::symlink_metadata(entry.path()) else { continue };
                let mut skip = |reason: &str| {
                    report.skipped += 1;
                    if report.skipped_files.len() < 50 {
                        report.skipped_files.push(CaptureSkip { file: rel.clone(), reason: reason.into() });
                    }
                };
                if is_symlink_or_reparse(&meta) {
                    skip("a shortcut or link");
                    continue;
                }
                if is_hidden_or_system_entry(&name, &meta) {
                    skip("hidden or system file");
                    continue;
                }
                if meta.is_dir() {
                    if depth + 1 > MAX_CAPTURE_DEPTH {
                        skip("folder nested too deep");
                    } else {
                        stack.push((entry.path(), rel, depth + 1));
                    }
                    continue;
                }
                if is_temp_name(&name) {
                    skip("temporary file");
                    continue;
                }
                let lower = name.to_ascii_lowercase();
                if !(lower.ends_with(".md") || lower.ends_with(".txt")) {
                    skip("not a .md or .txt note");
                    continue;
                }
                if meta.len() > MAX_CAPTURE_FILE_BYTES {
                    skip("larger than 2 MB");
                    continue;
                }
                if out.len() >= MAX_CAPTURE_FILES_PER_RUN {
                    skip("more than 500 files at once; the rest are filed next time");
                    continue;
                }
                let mtime_ms = meta
                    .modified()
                    .ok()
                    .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
                    .map(|d| d.as_millis() as i64)
                    .unwrap_or(0);
                out.push(Candidate { rel, path: entry.path(), size: meta.len(), mtime_ms });
            }
        }
        out.sort_by(|a, b| a.rel.cmp(&b.rel));
        out
    }

    fn free_capture_path(&self, base_no_ext: &str) -> Result<String> {
        let first = format!("{base_no_ext}.md");
        // Notes are plain files, so a free file name is a free note path.
        if !self.notes_dir().join(&first).exists() {
            return Ok(first);
        }
        for n in 2..10_000 {
            let candidate = format!("{base_no_ext} ({n}).md");
            if !self.notes_dir().join(&candidate).exists() {
                return Ok(candidate);
            }
        }
        Err(StashError::InvalidInput("Too many versions of that note.".into()))
    }

    /// Files new and changed notes from the inbox folder. Safe to call often.
    pub fn file_capture_inbox_at(&self, now: DateTime<Utc>) -> Result<CaptureReport> {
        let (root, is_default) = self.capture_folder()?;
        if is_default {
            fs::create_dir_all(&root)?;
        }
        let mut report = CaptureReport { folder: root.display().to_string(), ..Default::default() };
        if !root.is_dir() {
            return Err(StashError::InvalidInput(
                "Your capture folder can't be found. Pick it again on the Capture screen.".into(),
            ));
        }
        let candidates = self.collect_capture_candidates(&root, &mut report);
        for c in candidates {
            let last: Option<(i64, i64, String, String)> = self
                .conn
                .query_row(
                    "SELECT size, mtime_ms, content_hash, filed_path FROM capture_log
                     WHERE source_rel_path = ?1 ORDER BY id DESC LIMIT 1",
                    params![c.rel],
                    |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
                )
                .optional()?;
            if let Some((size, mtime, _, _)) = &last {
                if *size == c.size as i64 && *mtime == c.mtime_ms {
                    report.unchanged += 1;
                    continue;
                }
            }
            let bytes = match fs::read(&c.path) {
                Ok(b) => b,
                Err(_) => {
                    report.skipped += 1;
                    report.skipped_files.push(CaptureSkip { file: c.rel.clone(), reason: "couldn't be read".into() });
                    continue;
                }
            };
            let hash = content_hash(&bytes);
            if let Some((_, _, last_hash, filed)) = &last {
                if *last_hash == hash {
                    self.conn.execute(
                        "INSERT INTO capture_log (source_rel_path, size, mtime_ms, content_hash, filed_path, filed_at)
                         VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                        params![c.rel, c.size as i64, c.mtime_ms, hash, filed, now.to_rfc3339()],
                    )?;
                    report.unchanged += 1;
                    continue;
                }
            }
            let Ok(text) = String::from_utf8(bytes) else {
                report.skipped += 1;
                report.skipped_files.push(CaptureSkip { file: c.rel.clone(), reason: "not plain text".into() });
                continue;
            };
            let text = text.trim_start_matches('\u{feff}').replace("\r\n", "\n");

            // Inbox/<sanitized subfolders>/<sanitized stem>
            let segments: Vec<&str> = c.rel.split('/').collect();
            let mut parts: Vec<String> = vec![CAPTURE_NOTES_FOLDER.to_string()];
            for seg in &segments[..segments.len() - 1] {
                parts.push(sanitize_segment_for_note_name(seg));
            }
            let file_name = segments[segments.len() - 1];
            let stem = file_name.rsplit_once('.').map(|(s, _)| s).unwrap_or(file_name);
            parts.push(sanitize_segment_for_note_name(stem));
            let base = parts.join("/");
            let target = self.free_capture_path(&base)?;

            let (fm, body) = crate::notes::parse_note_metadata(&target, &text, now, NoteSource::Imported, NoteTrust::Unconfirmed);
            let has_frontmatter_title = text.starts_with("---\n") && text.contains("\ntitle:");
            let title = if has_frontmatter_title || body.lines().any(|l| l.trim().starts_with("# ")) {
                Some(fm.title.clone())
            } else {
                Some(sanitize_segment_for_note_name(stem))
            };
            let secret = has_secrets(&text);
            let privacy = if secret { NotePrivacy::NeedsRedaction } else { fm.privacy };
            let project = if text.starts_with("---\n") { fm.project.clone() } else { None };
            self.save_note_at(
                SaveNoteInput {
                    path: target.clone(),
                    title,
                    body,
                    project,
                    tags: if fm.tags.is_empty() { None } else { Some(fm.tags.clone()) },
                    source: Some(NoteSource::Imported),
                    trust: Some(NoteTrust::Unconfirmed),
                    replaced_by: None,
                    goal: None,
                    status: None,
                    next_step: None,
                    privacy: Some(privacy),
                },
                now,
            )?;
            if let Some((_, _, _, previous)) = &last {
                if self.get_note_at(previous, now)?.is_some() {
                    let _ = self.mark_note_replaced_at(previous, &target, now);
                }
                report.new_versions += 1;
            } else {
                report.new_notes += 1;
            }
            if secret {
                report.marked_has_secrets.push(target.clone());
            }
            self.conn.execute(
                "INSERT INTO capture_log (source_rel_path, size, mtime_ms, content_hash, filed_path, filed_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                params![c.rel, c.size as i64, c.mtime_ms, hash, target, now.to_rfc3339()],
            )?;
            report.filed.push(target);
        }
        report.finished_at = Some(now);
        if let Ok(j) = serde_json::to_string(&report) {
            let _ = self.set_setting("capture_last_report", &j);
        }
        Ok(report)
    }

    /// Files the inbox if automatic filing is on and it hasn't run in the last 5 minutes.
    pub fn file_capture_inbox_if_due_at(&self, now: DateTime<Utc>) -> Result<Option<CaptureReport>> {
        let settings = self.capture_settings()?;
        if !settings.auto {
            return Ok(None);
        }
        if let Some(last) = settings.last_report.and_then(|r| r.finished_at) {
            if now - last < chrono::Duration::minutes(CAPTURE_INTERVAL_MINUTES) {
                return Ok(None);
            }
        }
        self.file_capture_inbox_at(now).map(Some)
    }
}
