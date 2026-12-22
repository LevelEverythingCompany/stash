//! Lossless, bounded snapshots of the notebook's own Notes tree.
//! Paths are portable and links/junctions are never followed.
use crate::{
    error::{Result, StashError},
    notes::is_symlink_or_reparse,
};
use rusqlite::{params, Connection};
use serde::{Deserialize, Serialize};
use std::{
    collections::HashSet,
    fs,
    io::{Read, Write},
    path::{Path, PathBuf},
    time::{Duration, UNIX_EPOCH},
};

const MAX_FILES: usize = 50_000;
/// Room for well over 10,000 long notes.
const MAX_BYTES: usize = 200 * 1024 * 1024;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(try_from = "NoteFileWire", into = "NoteFileWire")]
pub struct NoteFileEntry {
    pub path: String,
    pub bytes: Vec<u8>,
    /// Notes without their own dates take them from the file, so the file's date moves too.
    pub modified_ms: Option<i64>,
}

/// How a file is written in a move file: readable text whenever it is text. (An array with one
/// number per byte made the file about 13 times bigger than the notes themselves.)
#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct NoteFileWire {
    path: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    text: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    hex: Option<String>,
    /// How early test builds stored contents. Still read, never written.
    #[serde(default, skip_serializing)]
    bytes: Option<Vec<u8>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    modified_ms: Option<i64>,
}

impl From<NoteFileEntry> for NoteFileWire {
    fn from(entry: NoteFileEntry) -> Self {
        let (text, hex) = match String::from_utf8(entry.bytes) {
            Ok(text) => (Some(text), None),
            Err(e) => (
                None,
                Some(e.as_bytes().iter().map(|b| format!("{b:02x}")).collect()),
            ),
        };
        Self { path: entry.path, text, hex, bytes: None, modified_ms: entry.modified_ms }
    }
}

impl TryFrom<NoteFileWire> for NoteFileEntry {
    type Error = String;
    fn try_from(wire: NoteFileWire) -> std::result::Result<Self, String> {
        let bytes = match (wire.text, wire.hex, wire.bytes) {
            (Some(text), None, None) => text.into_bytes(),
            (None, None, Some(bytes)) => bytes,
            (None, Some(hex), None) if hex.len() % 2 == 0 && hex.is_ascii() => (0..hex.len())
                .step_by(2)
                .map(|i| u8::from_str_radix(&hex[i..i + 2], 16).map_err(|e| e.to_string()))
                .collect::<std::result::Result<_, _>>()?,
            _ => return Err("a note file needs exactly one kind of contents".into()),
        };
        Ok(Self { path: wire.path, bytes, modified_ms: wire.modified_ms })
    }
}

fn modified_ms(meta: &fs::Metadata) -> Option<i64> {
    let since = meta.modified().ok()?.duration_since(UNIX_EPOCH).ok()?;
    i64::try_from(since.as_millis()).ok()
}

/// Writes a file that must not exist yet, with its original date.
fn write_new(target: &Path, entry: &NoteFileEntry) -> Result<()> {
    let mut file = fs::OpenOptions::new().write(true).create_new(true).open(target)?;
    let written: std::io::Result<()> = (|| {
        file.write_all(&entry.bytes)?;
        if let Some(ms) = entry.modified_ms.and_then(|ms| u64::try_from(ms).ok()) {
            if let Some(date) = UNIX_EPOCH.checked_add(Duration::from_millis(ms)) {
                let _ = file.set_modified(date);
            }
        }
        file.sync_all()
    })();
    if written.is_err() {
        drop(file);
        let _ = fs::remove_file(target);
    }
    Ok(written?)
}

fn invalid() -> StashError {
    StashError::InvalidInput("The notebook's note files could not be copied safely. Your current notebook was left untouched. Check for linked folders, conflicting names, or an oversized notebook.".into())
}

pub(crate) fn validate(files: &[NoteFileEntry]) -> Result<()> {
    if files.len() > MAX_FILES {
        return Err(invalid());
    }
    let mut names = HashSet::new();
    let mut total = 0usize;
    for file in files {
        total = total.checked_add(file.bytes.len()).ok_or_else(invalid)?;
        if total > MAX_BYTES
            || file.path.is_empty()
            || file.path.len() > 1000
            || file.path.contains('\\')
        {
            return Err(invalid());
        }
        for part in file.path.split('/') {
            let stem = part.split('.').next().unwrap_or("").to_ascii_uppercase();
            if part.is_empty()
                || part == "."
                || part == ".."
                || part.ends_with(['.', ' '])
                || part
                    .chars()
                    .any(|c| c.is_control() || "<>:\"|?*".contains(c))
                || matches!(
                    stem.as_str(),
                    "CON"
                        | "PRN"
                        | "AUX"
                        | "NUL"
                        | "COM1"
                        | "COM2"
                        | "COM3"
                        | "COM4"
                        | "COM5"
                        | "COM6"
                        | "COM7"
                        | "COM8"
                        | "COM9"
                        | "LPT1"
                        | "LPT2"
                        | "LPT3"
                        | "LPT4"
                        | "LPT5"
                        | "LPT6"
                        | "LPT7"
                        | "LPT8"
                        | "LPT9"
                )
            {
                return Err(invalid());
            }
        }
        if !names.insert(file.path.to_lowercase()) {
            return Err(invalid());
        }
    }
    // Reject file/directory collisions, including on case-insensitive Windows disks.
    for name in &names {
        for (i, _) in name.match_indices('/') {
            if names.contains(&name[..i]) {
                return Err(invalid());
            }
        }
    }
    Ok(())
}

pub(crate) fn capture(root: &Path) -> Result<Vec<NoteFileEntry>> {
    fn walk(
        root: &Path,
        dir: &Path,
        files: &mut Vec<NoteFileEntry>,
        total: &mut u64,
    ) -> Result<()> {
        let meta = fs::symlink_metadata(dir)?;
        if is_symlink_or_reparse(&meta) || !meta.is_dir() {
            return Err(invalid());
        }
        for entry in fs::read_dir(dir)? {
            let path = entry?.path();
            let meta = fs::symlink_metadata(&path)?;
            if is_symlink_or_reparse(&meta) {
                return Err(invalid());
            }
            if meta.is_dir() {
                walk(root, &path, files, total)?;
            } else if meta.is_file() {
                *total = total.checked_add(meta.len()).ok_or_else(invalid)?;
                if *total > MAX_BYTES as u64 || files.len() >= MAX_FILES {
                    return Err(invalid());
                }
                let path_name = path
                    .strip_prefix(root)
                    .map_err(|_| invalid())?
                    .to_str()
                    .ok_or_else(invalid)?
                    .replace('\\', "/");
                let mut bytes = Vec::new();
                fs::File::open(&path)?
                    .take(MAX_BYTES as u64 + 1)
                    .read_to_end(&mut bytes)?;
                files.push(NoteFileEntry {
                    path: path_name,
                    bytes,
                    modified_ms: modified_ms(&meta),
                });
            } else {
                return Err(invalid());
            }
        }
        Ok(())
    }
    let mut files = Vec::new();
    match fs::symlink_metadata(root) {
        Ok(_) => walk(root, root, &mut files, &mut 0)?,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
        Err(e) => return Err(e.into()),
    }
    files.sort_by(|a, b| a.path.cmp(&b.path));
    validate(&files)?;
    Ok(files)
}

const NOTE_TABLE: &str = "backup_note_files";
const SKILL_TABLE: &str = "backup_skill_files";

/// Files kept inside a backup, beside the database they belong to.
pub(crate) struct BackupFiles {
    pub notes: Vec<NoteFileEntry>,
    pub skills: Vec<NoteFileEntry>,
}

pub(crate) const DROP_BACKUP_TABLES: &str = "DROP TABLE IF EXISTS backup_note_files;
    DROP TABLE IF EXISTS backup_skill_files; DROP TABLE IF EXISTS backup_note_snapshot;";

pub(crate) fn write_to_backup(conn: &mut Connection, files: &BackupFiles) -> Result<()> {
    validate(&files.notes)?;
    validate(&files.skills)?;
    let tx = conn.transaction()?;
    tx.execute_batch(DROP_BACKUP_TABLES)?;
    tx.execute_batch(
        "CREATE TABLE backup_note_snapshot (version INTEGER NOT NULL);
        INSERT INTO backup_note_snapshot VALUES (2);",
    )?;
    for (table, entries) in [(NOTE_TABLE, &files.notes), (SKILL_TABLE, &files.skills)] {
        tx.execute_batch(&format!(
            "CREATE TABLE {table} (path TEXT PRIMARY KEY, content BLOB NOT NULL, modified_ms INTEGER NULL);"
        ))?;
        let mut insert = tx.prepare(&format!("INSERT INTO {table} VALUES (?1, ?2, ?3)"))?;
        for file in entries {
            insert.execute(params![file.path, file.bytes, file.modified_ms])?;
        }
    }
    tx.commit()?;
    Ok(())
}

fn read_table(conn: &Connection, table: &str, dates: bool) -> Result<Vec<NoteFileEntry>> {
    let (count, total): (i64, i64) = conn.query_row(
        &format!("SELECT COUNT(*), COALESCE(SUM(length(content)), 0) FROM {table}"),
        [],
        |r| Ok((r.get(0)?, r.get(1)?)),
    )?;
    if count > MAX_FILES as i64 || total > MAX_BYTES as i64 {
        return Err(invalid());
    }
    let date = if dates { "modified_ms" } else { "NULL" };
    let mut stmt = conn.prepare(&format!("SELECT path, content, {date} FROM {table} ORDER BY path"))?;
    let files = stmt
        .query_map([], |r| {
            Ok(NoteFileEntry { path: r.get(0)?, bytes: r.get(1)?, modified_ms: r.get(2)? })
        })?
        .collect::<std::result::Result<Vec<_>, _>>()?;
    validate(&files)?;
    Ok(files)
}

pub(crate) fn read_from_backup(conn: &Connection) -> Result<Option<BackupFiles>> {
    let has: i64 = conn.query_row(
        "SELECT COUNT(*) FROM sqlite_master WHERE type='table' AND name='backup_note_snapshot'",
        [],
        |r| r.get(0),
    )?;
    if has == 0 {
        return Ok(None);
    } // Database-only backup: leave the files on disk alone.
    let version: i64 =
        conn.query_row("SELECT version FROM backup_note_snapshot", [], |r| r.get(0))?;
    match version {
        1 => Ok(Some(BackupFiles { notes: read_table(conn, NOTE_TABLE, false)?, skills: Vec::new() })),
        2 => Ok(Some(BackupFiles {
            notes: read_table(conn, NOTE_TABLE, true)?,
            skills: read_table(conn, SKILL_TABLE, true)?,
        })),
        _ => Err(invalid()),
    }
}

/// Adds files to a tree without touching the ones already there. Everything it did is undone
/// unless `commit` is called.
pub(crate) struct FileMerge {
    created: Vec<PathBuf>,
    created_dirs: Vec<PathBuf>,
    set_aside: Vec<(PathBuf, PathBuf)>,
    active: bool,
}

impl FileMerge {
    /// Add import: a file with the same name must have the same contents, or nothing changes.
    pub(crate) fn add(root: &Path, incoming: &[NoteFileEntry]) -> Result<(Self, usize)> {
        validate(incoming)?;
        let mut missing = Vec::new();
        for entry in incoming {
            let target = Self::checked_target(root, &entry.path)?.ok_or_else(invalid)?;
            match fs::symlink_metadata(&target) {
                Ok(meta) if !meta.is_file() => return Err(invalid()),
                Ok(meta) => {
                    if meta.len() != entry.bytes.len() as u64 || fs::read(&target)? != entry.bytes {
                        return Err(StashError::InvalidInput("A note from the other computer has the same name but different contents. Nothing was imported. Rename that note first, or choose Replace my notebook (which saves a safety backup).".into()));
                    }
                }
                Err(_) => missing.push((target, entry)),
            }
        }
        let mut merge = Self::new();
        for (target, entry) in missing {
            merge.write(root, &target, entry)?;
        }
        let added = merge.created.len();
        Ok((merge, added))
    }

    /// Recovery: the files on disk are newer than the backup, so they stay. Only missing files,
    /// and Markdown files that were emptied or filled with zeros by a crash, come back.
    /// `aside` receives a copy of any damaged file that is replaced.
    pub(crate) fn recover(root: &Path, aside: &Path, snapshot: &[NoteFileEntry], skip: &HashSet<String>) -> Result<Self> {
        validate(snapshot)?;
        let mut merge = Self::new();
        for entry in snapshot {
            if skip.contains(&entry.path.to_lowercase()) {
                continue;
            }
            // Something else now sits in the way (a link, or a file where a folder was).
            let Some(target) = Self::checked_target(root, &entry.path)? else {
                continue;
            };
            if let Ok(meta) = fs::symlink_metadata(&target) {
                let damaged = meta.is_file()
                    && entry.path.to_ascii_lowercase().ends_with(".md")
                    && !looks_damaged(&entry.bytes)
                    && looks_damaged(&fs::read(&target)?);
                if !damaged {
                    continue;
                }
                let saved = aside.join(&entry.path);
                if let Some(parent) = saved.parent() {
                    fs::create_dir_all(parent)?;
                }
                fs::rename(&target, &saved)?;
                merge.set_aside.push((target.clone(), saved));
            }
            merge.write(root, &target, entry)?;
        }
        Ok(merge)
    }

    fn new() -> Self {
        Self { created: Vec::new(), created_dirs: Vec::new(), set_aside: Vec::new(), active: true }
    }

    /// The disk path for a file, or None when a link or a file blocks one of its folders.
    fn checked_target(root: &Path, relative: &str) -> Result<Option<PathBuf>> {
        let mut path = root.to_path_buf();
        for part in std::iter::once(None).chain(relative.split('/').map(Some)) {
            if let Some(part) = part {
                match fs::symlink_metadata(&path) {
                    Ok(meta) if is_symlink_or_reparse(&meta) || !meta.is_dir() => return Ok(None),
                    Err(e) if e.kind() != std::io::ErrorKind::NotFound => return Err(e.into()),
                    _ => {}
                }
                path.push(part);
            }
        }
        match fs::symlink_metadata(&path) {
            Ok(meta) if is_symlink_or_reparse(&meta) => Ok(None),
            _ => Ok(Some(path)),
        }
    }

    fn write(&mut self, root: &Path, target: &Path, entry: &NoteFileEntry) -> Result<()> {
        let mut new_dirs = Vec::new();
        let mut dir = target.parent();
        while let Some(d) = dir {
            if d.exists() {
                break;
            }
            new_dirs.push(d.to_path_buf());
            if d == root {
                break;
            }
            dir = d.parent();
        }
        new_dirs.reverse();
        self.created_dirs.extend(new_dirs);
        if let Some(parent) = target.parent() {
            fs::create_dir_all(parent)?;
        }
        write_new(target, entry)?;
        self.created.push(target.to_path_buf());
        Ok(())
    }

    pub(crate) fn commit(mut self) {
        self.active = false;
    }
}

impl Drop for FileMerge {
    fn drop(&mut self) {
        if self.active {
            for file in &self.created {
                let _ = fs::remove_file(file);
            }
            for (original, saved) in &self.set_aside {
                let _ = fs::rename(saved, original);
            }
            for dir in self.created_dirs.iter().rev() {
                let _ = fs::remove_dir(dir); // only if empty
            }
        }
    }
}

fn looks_damaged(bytes: &[u8]) -> bool {
    bytes.is_empty() || bytes.contains(&0)
}

/// A same-volume tree swap. Ordinary write/SQL failures restore the original tree.
/// A killed process leaves the original tree in a uniquely named sibling for recovery.
pub(crate) struct NotesSwap {
    root: PathBuf,
    previous: PathBuf,
    active: bool,
    had_previous: bool,
}

impl NotesSwap {
    /// Puts `files` in place of the whole Notes tree.
    pub(crate) fn prepare(data: &Path, files: &[NoteFileEntry]) -> Result<Self> {
        validate(files)?;
        let root = data.join("Notes");
        fs::create_dir_all(data)?;
        let token = uuid::Uuid::new_v4();
        let staged = data.join(format!(".notes-incoming-{token}"));
        let previous = data.join(format!(".notes-previous-{token}"));
        fs::create_dir(&staged)?;
        let result: Result<()> = (|| {
            for entry in files {
                let target = staged.join(&entry.path);
                if let Some(parent) = target.parent() {
                    fs::create_dir_all(parent)?;
                }
                write_new(&target, entry)?;
            }
            Ok(())
        })();
        if let Err(err) = result {
            let _ = fs::remove_dir_all(&staged);
            return Err(err);
        }
        let had_previous = root.exists();
        if had_previous {
            if let Err(err) = fs::rename(&root, &previous) {
                let _ = fs::remove_dir_all(&staged);
                return Err(err.into());
            }
        }
        if let Err(err) = fs::rename(&staged, &root) {
            if had_previous {
                let _ = fs::rename(&previous, &root);
            }
            let _ = fs::remove_dir_all(&staged);
            return Err(err.into());
        }
        Ok(Self {
            root,
            previous,
            active: true,
            had_previous,
        })
    }

    pub(crate) fn commit(mut self) {
        self.active = false;
        if self.had_previous {
            let _ = fs::remove_dir_all(&self.previous);
        }
    }
}

impl Drop for NotesSwap {
    fn drop(&mut self) {
        if self.active {
            // Rename rather than delete if rollback cannot restore immediately.
            let failed = self
                .root
                .with_file_name(format!(".notes-interrupted-{}", uuid::Uuid::new_v4()));
            if fs::rename(&self.root, &failed).is_ok() {
                if !self.had_previous || fs::rename(&self.previous, &self.root).is_ok() {
                    let _ = fs::remove_dir_all(failed);
                }
            }
        }
    }
}
