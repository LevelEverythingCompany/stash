use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::UNIX_EPOCH;

use chrono::{DateTime, TimeZone, Utc};
use serde::{Deserialize, Serialize};

use crate::error::{Result, StashError};
use crate::notes::{
    convert_wikilinks_to_markdown, is_hidden_or_system_entry, is_shortcut_extension,
    is_symlink_or_reparse, parse_note_metadata, sanitize_segment_for_note_name,
    serialize_frontmatter_and_body, validate_relative_note_path, write_bytes_atomic, NoteSource,
    NoteTrust, MAX_NOTE_CHARS,
};
use crate::storage::Notebook;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SkippedFileEntry {
    pub relative_name: String,
    pub reason: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FolderImportPreview {
    pub folder_name: String,
    pub note_count: usize,
    pub subfolder_count: usize,
    pub total_bytes: u64,
    pub total_size_label: String,
    pub skipped_total: usize,
    pub skipped_hidden_or_system: usize,
    pub skipped_shortcuts_or_links: usize,
    pub skipped_other_formats: usize,
    pub skipped_oversized_or_binary: usize,
    pub skipped_examples: Vec<SkippedFileEntry>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FolderImportProgress {
    pub running: bool,
    pub cancelled: bool,
    pub finished: bool,
    pub processed: usize,
    pub total: usize,
    pub copied_notes: usize,
    pub skipped_files: usize,
    pub current_label: String,
    pub error_message: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FolderImportResult {
    pub folder_name: String,
    pub copied_notes: usize,
    pub skipped_files: usize,
    pub cancelled: bool,
}

struct DiscoveredNoteCandidate {
    source_path: PathBuf,
    dest_rel_path: String,
    bytes_len: u64,
}

pub fn format_plain_byte_size(bytes: u64) -> String {
    if bytes < 1024 {
        format!("{bytes} B")
    } else if bytes < 1024 * 1024 {
        format!("{:.1} KB", bytes as f64 / 1024.0)
    } else {
        format!("{:.1} MB", bytes as f64 / (1024.0 * 1024.0))
    }
}

fn sanitize_relative_dest_path(rel_segments: &[String], file_name: &str) -> Result<String> {
    let mut parts: Vec<String> = rel_segments
        .iter()
        .map(|s| sanitize_segment_for_note_name(s))
        .filter(|s| !s.is_empty())
        .collect();

    let lower = file_name.to_ascii_lowercase();
    let stem = if lower.ends_with(".md") {
        &file_name[..file_name.len() - 3]
    } else if lower.ends_with(".markdown") {
        &file_name[..file_name.len() - 9]
    } else if lower.ends_with(".txt") {
        &file_name[..file_name.len() - 4]
    } else {
        file_name
    };
    let safe_stem = sanitize_segment_for_note_name(stem);
    parts.push(format!("{safe_stem}.md"));

    validate_relative_note_path(&parts.join("/"))
}

struct ScanAccumulator {
    candidates: Vec<DiscoveredNoteCandidate>,
    subfolders: HashSet<String>,
    total_bytes: u64,
    skipped_hidden_or_system: usize,
    skipped_shortcuts_or_links: usize,
    skipped_other_formats: usize,
    skipped_oversized_or_binary: usize,
    skipped_examples: Vec<SkippedFileEntry>,
}

impl ScanAccumulator {
    fn record_skip(&mut self, rel_display: String, reason: &str) {
        if self.skipped_examples.len() < 40 {
            self.skipped_examples.push(SkippedFileEntry {
                relative_name: rel_display,
                reason: reason.to_string(),
            });
        }
    }
}

fn scan_external_notes_folder(source_root: &Path) -> Result<(String, ScanAccumulator)> {
    let meta = fs::symlink_metadata(source_root).map_err(|_| {
        StashError::NotFound("That folder could not be opened. Please pick an existing folder.".into())
    })?;
    if is_symlink_or_reparse(&meta) {
        return Err(StashError::InvalidInput(
            "For your safety, Stash does not follow shortcut or linked folders. Please pick the real notes folder directly."
                .into(),
        ));
    }
    if !meta.is_dir() {
        return Err(StashError::InvalidInput(
            "Please pick a folder of notes rather than a single file.".into(),
        ));
    }

    let folder_name = source_root
        .file_name()
        .and_then(|n| n.to_str())
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "Imported Notes".to_string());

    let mut acc = ScanAccumulator {
        candidates: Vec::new(),
        subfolders: HashSet::new(),
        total_bytes: 0,
        skipped_hidden_or_system: 0,
        skipped_shortcuts_or_links: 0,
        skipped_other_formats: 0,
        skipped_oversized_or_binary: 0,
        skipped_examples: Vec::new(),
    };

    let mut seg_stack: Vec<String> = Vec::new();
    walk_source_dir(source_root, &mut seg_stack, &mut acc)?;
    acc.candidates
        .sort_by(|a, b| a.dest_rel_path.cmp(&b.dest_rel_path));

    Ok((folder_name, acc))
}

fn walk_source_dir(
    dir: &Path,
    seg_stack: &mut Vec<String>,
    acc: &mut ScanAccumulator,
) -> Result<()> {
    let Ok(entries) = fs::read_dir(dir) else {
        return Ok(());
    };
    let mut sorted_entries: Vec<_> = entries.flatten().collect();
    sorted_entries.sort_by_key(|e| e.file_name());

    for entry in sorted_entries {
        let path = entry.path();
        let Some(name) = path.file_name().and_then(|n| n.to_str()) else {
            continue;
        };
        let rel_display = if seg_stack.is_empty() {
            name.to_string()
        } else {
            format!("{}/{name}", seg_stack.join("/"))
        };

        let Ok(meta) = fs::symlink_metadata(&path) else {
            continue;
        };

        if is_symlink_or_reparse(&meta) || is_shortcut_extension(name) {
            acc.skipped_shortcuts_or_links += 1;
            acc.record_skip(
                rel_display,
                "Skipped shortcut or linked folder (stays strictly inside chosen folder)",
            );
            continue;
        }

        if is_hidden_or_system_entry(name, &meta) {
            acc.skipped_hidden_or_system += 1;
            acc.record_skip(
                rel_display,
                "Skipped hidden or app-settings item (for example .obsidian)",
            );
            continue;
        }

        if meta.is_dir() {
            seg_stack.push(name.to_string());
            acc.subfolders.insert(seg_stack.join("/"));
            walk_source_dir(&path, seg_stack, acc)?;
            seg_stack.pop();
            continue;
        }

        if !meta.is_file() {
            continue;
        }

        let lower = name.to_ascii_lowercase();
        let is_note_ext =
            lower.ends_with(".md") || lower.ends_with(".markdown") || lower.ends_with(".txt");
        if !is_note_ext {
            acc.skipped_other_formats += 1;
            acc.record_skip(
                rel_display,
                "Skipped non-note file (only .md and .txt notes are copied)",
            );
            continue;
        }

        let len = meta.len();
        if len > (MAX_NOTE_CHARS as u64) * 4 {
            acc.skipped_oversized_or_binary += 1;
            acc.record_skip(
                rel_display,
                "Skipped oversized file (over 500,000 characters)",
            );
            continue;
        }

        // Fast binary / UTF-8 / character-limit check during preview so the preview counts are 100% honest
        let Ok(raw_bytes) = fs::read(&path) else {
            acc.skipped_oversized_or_binary += 1;
            acc.record_skip(rel_display, "Skipped unreadable file");
            continue;
        };
        if raw_bytes.contains(&0) {
            acc.skipped_oversized_or_binary += 1;
            acc.record_skip(rel_display, "Skipped binary file (not plain text)");
            continue;
        }
        let Ok(text) = std::str::from_utf8(&raw_bytes) else {
            acc.skipped_oversized_or_binary += 1;
            acc.record_skip(rel_display, "Skipped non-UTF-8 file (not readable text)");
            continue;
        };
        if text.chars().count() > MAX_NOTE_CHARS {
            acc.skipped_oversized_or_binary += 1;
            acc.record_skip(
                rel_display,
                "Skipped oversized note (over 500,000 characters)",
            );
            continue;
        }

        match sanitize_relative_dest_path(seg_stack, name) {
            Ok(dest_rel) => {
                acc.total_bytes += len;
                acc.candidates.push(DiscoveredNoteCandidate {
                    source_path: path,
                    dest_rel_path: dest_rel,
                    bytes_len: len,
                });
            }
            Err(_) => {
                acc.skipped_other_formats += 1;
                acc.record_skip(rel_display, "Skipped unsupported file path");
            }
        }
    }
    Ok(())
}

/// Scans an external folder of `.md`/`.txt` notes (such as an Obsidian folder) without writing
/// or changing anything anywhere, returning a clear beginner-friendly preview summary.
pub fn preview_notes_folder_import(source_root: &Path) -> Result<FolderImportPreview> {
    let (folder_name, acc) = scan_external_notes_folder(source_root)?;
    let skipped_total = acc.skipped_hidden_or_system
        + acc.skipped_shortcuts_or_links
        + acc.skipped_other_formats
        + acc.skipped_oversized_or_binary;

    Ok(FolderImportPreview {
        folder_name,
        note_count: acc.candidates.len(),
        subfolder_count: acc.subfolders.len(),
        total_bytes: acc.total_bytes,
        total_size_label: format_plain_byte_size(acc.total_bytes),
        skipped_total,
        skipped_hidden_or_system: acc.skipped_hidden_or_system,
        skipped_shortcuts_or_links: acc.skipped_shortcuts_or_links,
        skipped_other_formats: acc.skipped_other_formats,
        skipped_oversized_or_binary: acc.skipped_oversized_or_binary,
        skipped_examples: acc.skipped_examples,
    })
}

fn unique_dest_rel_path(notes_root: &Path, desired_rel: &str, used_in_run: &mut HashSet<String>) -> Result<String> {
    let mut candidate = desired_rel.to_string();
    let stem = desired_rel.strip_suffix(".md").unwrap_or(desired_rel);
    let mut suffix = 2usize;

    loop {
        let key = candidate.to_ascii_lowercase();
        let disk_exists = {
            let mut p = notes_root.to_path_buf();
            for seg in candidate.split('/') {
                p.push(seg);
            }
            p.exists()
        };
        if !used_in_run.contains(&key) && !disk_exists {
            used_in_run.insert(key);
            return Ok(candidate);
        }
        candidate = validate_relative_note_path(&format!("{stem} ({suffix}).md"))?;
        suffix += 1;
    }
}

impl Notebook {
    /// Copies `.md` and `.txt` notes from `source_root` into `<data_dir>/Notes/`:
    /// - NEVER modifies, moves, or deletes anything in `source_root`.
    /// - Refuses if `source_root` overlaps `<data_dir>`.
    /// - Preserves folder structure and existing frontmatter (title, tags, project, dates),
    ///   converts `[[wiki links]]` cleanly, and marks every imported note `source: imported`,
    ///   `trust: unconfirmed` until the user checks it.
    /// - Batches SQLite indexing in chunks of 250 notes so 10,000 notes import smoothly with
    ///   live progress callbacks and immediate cancellation support.
    pub fn import_notes_folder_with_progress_at<F>(
        &self,
        source_root: &Path,
        cancel_flag: Option<&AtomicBool>,
        now: DateTime<Utc>,
        mut on_progress: F,
    ) -> Result<FolderImportResult>
    where
        F: FnMut(usize, usize, &str),
    {
        if self.data_dir() == Path::new(":memory:") {
            return Err(StashError::InvalidInput(
                "Bringing in a notes folder requires a folder-backed notebook.".into(),
            ));
        }

        // Prevent importing our own active Notes directory into itself
        if let (Ok(src_canon), Ok(data_canon)) =
            (source_root.canonicalize(), self.data_dir().canonicalize())
        {
            if src_canon.starts_with(&data_canon) {
                return Err(StashError::InvalidInput(
                    "That folder is already inside your active Stash notebook folder. Please pick an outside folder of notes to copy in."
                        .into(),
                ));
            }
        }

        let (folder_name, acc) = scan_external_notes_folder(source_root)?;
        let skipped_base = acc.skipped_hidden_or_system
            + acc.skipped_shortcuts_or_links
            + acc.skipped_other_formats
            + acc.skipped_oversized_or_binary;
        let total = acc.candidates.len();

        on_progress(0, total, "Preparing to copy notes...");

        if total == 0 {
            return Ok(FolderImportResult {
                folder_name,
                copied_notes: 0,
                skipped_files: skipped_base,
                cancelled: false,
            });
        }

        let notes_root = self.notes_dir();
        fs::create_dir_all(&notes_root)?;
        let mut used_paths: HashSet<String> = HashSet::with_capacity(total);
        let mut copied_notes = 0usize;
        let mut extra_skipped = 0usize;
        let mut cancelled = false;

        const BATCH_SIZE: usize = 250;
        for (chunk_idx, batch) in acc.candidates.chunks(BATCH_SIZE).enumerate() {
            if cancel_flag
                .map(|f| f.load(Ordering::Relaxed))
                .unwrap_or(false)
            {
                cancelled = true;
                break;
            }

            let own_tx = self.conn.is_autocommit();
            if own_tx {
                self.conn.execute_batch("BEGIN IMMEDIATE;")?;
            }

            let batch_res: Result<()> = (|| {
                for (offset, item) in batch.iter().enumerate() {
                    let global_idx = chunk_idx * BATCH_SIZE + offset;
                    if cancel_flag
                        .map(|f| f.load(Ordering::Relaxed))
                        .unwrap_or(false)
                    {
                        cancelled = true;
                        break;
                    }

                    let _ = item.bytes_len;
                    let Ok(src_meta) = fs::symlink_metadata(&item.source_path) else {
                        extra_skipped += 1;
                        continue;
                    };
                    if is_symlink_or_reparse(&src_meta) {
                        extra_skipped += 1;
                        continue;
                    }
                    let Ok(raw_bytes) = fs::read(&item.source_path) else {
                        extra_skipped += 1;
                        continue;
                    };
                    if raw_bytes.contains(&0) || raw_bytes.len() > MAX_NOTE_CHARS * 4 {
                        extra_skipped += 1;
                        continue;
                    }
                    let Ok(raw_text) = String::from_utf8(raw_bytes) else {
                        extra_skipped += 1;
                        continue;
                    };
                    if raw_text.chars().count() > MAX_NOTE_CHARS {
                        extra_skipped += 1;
                        continue;
                    }

                    let src_mtime_ms = src_meta
                        .modified()
                        .ok()
                        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
                        .map(|d| d.as_millis() as i64)
                        .unwrap_or_else(|| now.timestamp_millis());
                    let fallback_dt = Utc
                        .timestamp_millis_opt(src_mtime_ms)
                        .single()
                        .unwrap_or(now);

                    let final_rel =
                        unique_dest_rel_path(&notes_root, &item.dest_rel_path, &mut used_paths)?;
                    let (mut fm, raw_body) = parse_note_metadata(
                        &final_rel,
                        &raw_text,
                        fallback_dt,
                        NoteSource::Imported,
                        NoteTrust::Unconfirmed,
                    );
                    // Imported notes always start as "Imported" + "Unconfirmed" ("I think this") until checked!
                    fm.source = NoteSource::Imported;
                    fm.trust = NoteTrust::Unconfirmed;
                    fm.verified_at = None;

                    let converted_body = convert_wikilinks_to_markdown(&raw_body);
                    let serialized = serialize_frontmatter_and_body(&fm, &converted_body);
                    if serialized.chars().count() > MAX_NOTE_CHARS {
                        extra_skipped += 1;
                        continue;
                    }

                    let (_, dest_disk_path) = self.resolve_safe_note_disk_path(&final_rel)?;
                    write_bytes_atomic(&dest_disk_path, serialized.as_bytes())?;
                    let dest_meta = fs::symlink_metadata(&dest_disk_path)?;
                    let dest_mtime_ms = dest_meta
                        .modified()
                        .ok()
                        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
                        .map(|d| d.as_millis() as i64)
                        .unwrap_or_else(|| now.timestamp_millis());

                    self.index_note_content_in_tx(
                        &final_rel,
                        &serialized,
                        dest_meta.len() as i64,
                        dest_mtime_ms,
                        NoteSource::Imported,
                        NoteTrust::Unconfirmed,
                        false,
                        now,
                    )?;
                    copied_notes += 1;

                    if (global_idx + 1) % 25 == 0 || global_idx + 1 == total {
                        on_progress(global_idx + 1, total, &fm.title);
                    }
                }
                Ok(())
            })();

            match batch_res {
                Ok(()) => {
                    if own_tx {
                        self.conn.execute_batch("COMMIT;")?;
                    }
                    self.bump_write_gen();
                }
                Err(e) => {
                    if own_tx {
                        let _ = self.conn.execute_batch("ROLLBACK;");
                    }
                    return Err(e);
                }
            }

            if cancelled {
                break;
            }
        }

        let _ = self.sync_notes_index_incremental();
        on_progress(
            copied_notes,
            total,
            if cancelled {
                "Stopped import (copied notes kept safely)"
            } else {
                "Finished copying notes"
            },
        );

        Ok(FolderImportResult {
            folder_name,
            copied_notes,
            skipped_files: skipped_base + extra_skipped,
            cancelled,
        })
    }
}
