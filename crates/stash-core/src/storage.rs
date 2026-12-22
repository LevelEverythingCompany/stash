use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Mutex;

use chrono::{DateTime, Duration, TimeZone, Utc};
use directories::ProjectDirs;
use rusqlite::{params, Connection, OptionalExtension};
use uuid::Uuid;

use crate::embedding::{
    compute_embedding, cosine_similarity_fixed, decode_embedding_fixed, encode_embedding,
    word_count, EMBEDDING_DIM,
};
use crate::error::{
    ErrorKindTag, Result, StashError, MSG_CORRUPT_NOTEBOOK, MSG_DISK_FULL, MSG_GENERIC_STORAGE,
    MSG_NOTEBOOK_LOCKED,
};
use crate::note_archive::{BackupFiles, FileMerge};
use crate::models::{
    format_age, AppSettings, HandoffNote, Memory, MemoryFilter, MistakeEntry, NotebookHealth,
    NotebookProblemKind, SearchMode, TextSize, TodaySummary, TrustLabel,
};

pub const DEFAULT_AGEING_DAYS: i64 = 90;
pub const FORGOTTEN_RETENTION_DAYS: i64 = 30;
pub const MAX_MEMORY_CHARS: usize = 2_000;
pub const MAX_QUESTION_CHARS: usize = 500;
pub const MAX_NOTE_FIELD_CHARS: usize = 1_000;
pub const MAX_SOURCE_CHARS: usize = 200;
pub const AI_SOURCE_LABEL: &str = "Saved by your AI";
pub const AI_REMEMBER_LIMIT_PER_MINUTE: usize = 30;
pub const AI_FORGET_LIMIT_PER_MINUTE: usize = 5;

pub const DB_FILENAME: &str = "stash-notebook.db";
const POINTER_FILENAME: &str = "data-location.json";
const POINTER_TXT_FILENAME: &str = "data-location.txt";
const BACKUPS_DIRNAME: &str = "backups";
const MAX_DAILY_BACKUPS: usize = 14;

pub(crate) fn check_max_chars(value: &str, label: &str, max_chars: usize) -> Result<()> {
    if value.contains('\0') {
        return Err(StashError::InvalidInput(format!(
            "That {label} contains unreadable null characters. Please use plain text."
        )));
    }
    let count = value.chars().count();
    if count > max_chars {
        return Err(StashError::InvalidInput(format!(
            "That {label} is a little too long ({count} characters). Please keep {label} under {max_chars} characters."
        )));
    }
    Ok(())
}

#[derive(Debug, Clone)]
pub struct NewMemoryInput {
    pub text: String,
    pub source: String,
    pub label: TrustLabel,
    pub replaces_id: Option<String>,
}

#[derive(Debug, Clone)]
pub struct StoredMemoryRow {
    pub id: String,
    pub text: String,
    pub source: String,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
    pub confirmed_at: DateTime<Utc>,
    pub stored_label: TrustLabel,
    pub replaces_id: Option<String>,
    pub replaced_by_id: Option<String>,
    pub embedding: Vec<u8>,
    pub deleted_at: Option<DateTime<Utc>>,
}

/// Lightweight active-only row used during `ask()` prefiltering so we avoid parsing
/// timestamps on thousands of unrelated rows.
pub(crate) struct ActiveScanRow {
    pub id: String,
    pub text: String,
    pub source: String,
    pub created_raw: String,
    pub updated_raw: String,
    pub confirmed_raw: String,
    pub label_raw: String,
    pub replaces_id: Option<String>,
}

pub(crate) struct ActiveVectorCache {
    pub local_gen: u64,
    pub sqlite_data_version: i64,
    pub searched_words: usize,
    pub ids: Vec<String>,
    pub vecs: Vec<[f32; EMBEDDING_DIM]>,
}

/// Fast ASCII RFC3339 parser for standard UTC timestamps (`YYYY-MM-DDTHH:MM:SS...Z` or `+00:00`),
/// falling back cleanly to `DateTime::parse_from_rfc3339` for arbitrary timezone offsets.
#[inline]
pub(crate) fn parse_rfc3339_fast(raw: &str) -> Option<DateTime<Utc>> {
    let b = raw.as_bytes();
    if b.len() >= 20
        && b[4] == b'-'
        && b[7] == b'-'
        && (b[10] == b'T' || b[10] == b' ')
        && b[13] == b':'
        && b[16] == b':'
        && (raw.ends_with('Z') || raw.ends_with("+00:00"))
    {
        let parse_u32 = |slice: &[u8]| -> Option<u32> {
            let mut acc = 0u32;
            for &ch in slice {
                if !ch.is_ascii_digit() {
                    return None;
                }
                acc = acc * 10 + (ch - b'0') as u32;
            }
            Some(acc)
        };
        if let (Some(year), Some(month), Some(day), Some(hour), Some(min), Some(sec)) = (
            parse_u32(&b[0..4]),
            parse_u32(&b[5..7]),
            parse_u32(&b[8..10]),
            parse_u32(&b[11..13]),
            parse_u32(&b[14..16]),
            parse_u32(&b[17..19]),
        ) {
            let tz_start = if raw.ends_with('Z') {
                b.len() - 1
            } else {
                b.len() - 6
            };
            let mut nanos = 0u32;
            let mut frac_ok = true;
            if tz_start > 19 {
                if b[19] == b'.' {
                    let frac = &b[20..tz_start];
                    let mut mult = 100_000_000u32;
                    for &ch in frac.iter().take(9) {
                        if !ch.is_ascii_digit() {
                            frac_ok = false;
                            break;
                        }
                        nanos += (ch - b'0') as u32 * mult;
                        mult /= 10;
                    }
                } else {
                    frac_ok = false;
                }
            }
            if frac_ok {
                if let chrono::LocalResult::Single(dt) =
                    Utc.with_ymd_and_hms(year as i32, month, day, hour, min, sec)
                {
                    if let Some(with_ns) = chrono::Timelike::with_nanosecond(&dt, nanos) {
                        return Some(with_ns);
                    }
                }
            }
        }
    }
    DateTime::parse_from_rfc3339(raw)
        .ok()
        .map(|dt| dt.with_timezone(&Utc))
}

pub(crate) struct SectionVectorCache {
    pub local_gen: u64,
    pub sqlite_data_version: i64,
    pub searched_words: usize,
    pub ids: Vec<String>,
    pub vecs: Vec<[f32; EMBEDDING_DIM]>,
}

pub struct Notebook {
    pub(crate) conn: Connection,
    data_dir: PathBuf,
    local_write_gen: AtomicU64,
    vector_cache: Mutex<Option<ActiveVectorCache>>,
    pub(crate) section_vector_cache: Mutex<Option<SectionVectorCache>>,
    pub(crate) last_notes_sync_ms: AtomicU64,
    /// Set by stash-mcp: hide "has secrets" notes from everything an AI can see.
    ai_view: std::sync::atomic::AtomicBool,
}

impl Notebook {
    /// Turns on the AI view (stash-mcp does this at start): notes marked "has secrets" are
    /// left out of answers, reading, lists, projects, decisions and fact checks.
    pub fn set_ai_view(&self, on: bool) {
        self.ai_view.store(on, Ordering::SeqCst);
    }

    pub fn ai_view(&self) -> bool {
        self.ai_view.load(Ordering::SeqCst)
    }

    /// Discovers the default OS-standard application data directory at runtime from `brand.json`.
    pub fn default_app_data_dir() -> Result<PathBuf> {
        if let Ok(env_dir) = std::env::var("STASH_DATA_DIR") {
            let trimmed = env_dir.trim();
            if !trimmed.is_empty() {
                return Ok(PathBuf::from(trimmed));
            }
        }
        let b = crate::brand::brand();
        let proj = ProjectDirs::from(
            &b.data_dir_qualifier,
            &b.data_dir_organization,
            &b.data_dir_application,
        )
        .ok_or_else(|| {
            StashError::InvalidInput("Could not determine OS application data directory".into())
        })?;
        Ok(proj.data_local_dir().to_path_buf())
    }

    /// Lists previous default OS application data directories from `brand.json` (`legacyDataDirs`)
    /// so a future app rename automatically finds and migrates an existing user's notebook.
    pub fn legacy_app_data_dirs() -> Vec<PathBuf> {
        let b = crate::brand::brand();
        b.legacy_data_dirs
            .iter()
            .filter_map(|spec| {
                ProjectDirs::from(&spec.qualifier, &spec.organization, &spec.application)
                    .map(|p| p.data_local_dir().to_path_buf())
            })
            .collect()
    }

    fn same_dir_path(a: &Path, b: &Path) -> bool {
        if a == b {
            return true;
        }
        match (a.canonicalize(), b.canonicalize()) {
            (Ok(ca), Ok(cb)) => ca == cb,
            _ => false,
        }
    }

    /// Safely migrates an existing notebook if the app's default data folder name ever changes:
    /// 1. Does nothing if `target_dir` already has a notebook or custom folder pointer.
    /// 2. Finds the first `legacy_dir` containing an existing notebook.
    /// 3. Saves and verifies a pre-rename safety backup in `legacy_dir/backups/` FIRST.
    /// 4. Copies daily backups and moves the verified notebook into `target_dir`, so the user
    ///    never starts an empty notebook beside their old one.
    pub fn migrate_from_legacy_dirs_if_needed(
        target_dir: &Path,
        legacy_dirs: &[PathBuf],
    ) -> Result<Option<PathBuf>> {
        if target_dir.join(DB_FILENAME).exists() || target_dir.join(POINTER_FILENAME).exists() {
            return Ok(None);
        }

        for legacy_dir in legacy_dirs {
            if Self::same_dir_path(target_dir, legacy_dir) {
                continue;
            }

            let legacy_db = legacy_dir.join(DB_FILENAME);
            let legacy_pointer = legacy_dir.join(POINTER_FILENAME);

            if !legacy_db.exists() && legacy_pointer.exists() {
                fs::create_dir_all(target_dir)?;
                fs::copy(&legacy_pointer, target_dir.join(POINTER_FILENAME))?;
                let legacy_txt = legacy_dir.join(POINTER_TXT_FILENAME);
                if legacy_txt.exists() {
                    let _ = fs::copy(&legacy_txt, target_dir.join(POINTER_TXT_FILENAME));
                }
                return Ok(Some(legacy_dir.clone()));
            }

            if !legacy_db.exists() {
                continue;
            }

            // 1. Open and verify the legacy database, then write a pre-rename safety backup FIRST.
            let legacy_backups_dir = Self::backups_dir_for(legacy_dir);
            fs::create_dir_all(&legacy_backups_dir)?;
            let stamp = Utc::now().format("%Y-%m-%d");
            let pre_rename_backup =
                legacy_backups_dir.join(format!("pre-rename-backup-{stamp}.db"));
            if pre_rename_backup.exists() {
                let _ = fs::remove_file(&pre_rename_backup);
            }

            {
                let legacy_conn = Connection::open(&legacy_db)?;
                legacy_conn.busy_timeout(std::time::Duration::from_millis(10_000))?;
                let check: String =
                    legacy_conn.query_row("PRAGMA quick_check(1);", [], |r| r.get(0))?;
                if !check.eq_ignore_ascii_case("ok") {
                    return Err(StashError::CorruptNotebook(MSG_CORRUPT_NOTEBOOK.to_string()));
                }
                legacy_conn.execute(
                    "VACUUM INTO ?1",
                    params![pre_rename_backup.to_string_lossy().to_string()],
                )?;
            }

            if !Self::is_backup_file_valid(&pre_rename_backup) {
                return Err(StashError::CorruptNotebook(MSG_CORRUPT_NOTEBOOK.to_string()));
            }

            // 2. Copy existing backups and the verified checkpointed notebook into target_dir.
            fs::create_dir_all(target_dir)?;
            let target_backups_dir = Self::backups_dir_for(target_dir);
            fs::create_dir_all(&target_backups_dir)?;

            if let Ok(entries) = fs::read_dir(&legacy_backups_dir) {
                for entry in entries.flatten() {
                    let path = entry.path();
                    if path.is_file() {
                        if let Some(name) = path.file_name() {
                            let _ = fs::copy(&path, target_backups_dir.join(name));
                        }
                    }
                }
            }

            let target_db = target_dir.join(DB_FILENAME);
            fs::copy(&pre_rename_backup, &target_db)?;
            if !Self::is_backup_file_valid(&target_db) {
                let _ = fs::remove_file(&target_db);
                return Err(StashError::CorruptNotebook(MSG_CORRUPT_NOTEBOOK.to_string()));
            }

            // Carry over custom data-location pointer if it pointed outside legacy_dir.
            if legacy_pointer.exists() {
                if let Ok(raw) = fs::read_to_string(&legacy_pointer) {
                    if let Ok(val) = serde_json::from_str::<serde_json::Value>(&raw) {
                        if let Some(custom) = val.get("dataDir").and_then(|v| v.as_str()) {
                            let custom_path = PathBuf::from(custom);
                            if !custom.trim().is_empty()
                                && !Self::same_dir_path(&custom_path, legacy_dir)
                            {
                                let _ =
                                    fs::copy(&legacy_pointer, target_dir.join(POINTER_FILENAME));
                                let legacy_txt = legacy_dir.join(POINTER_TXT_FILENAME);
                                if legacy_txt.exists() {
                                    let _ = fs::copy(
                                        &legacy_txt,
                                        target_dir.join(POINTER_TXT_FILENAME),
                                    );
                                }
                            }
                        }
                    }
                }
            }

            // 3. Remove the old live DB files now that target_db AND pre_rename_backup are verified.
            for suffix in ["", "-wal", "-shm"] {
                let old_file = legacy_dir.join(format!("{DB_FILENAME}{suffix}"));
                if old_file.exists() {
                    let _ = fs::remove_file(&old_file);
                }
            }

            return Ok(Some(legacy_dir.clone()));
        }

        Ok(None)
    }

    /// Resolves the active notebook directory, honoring any custom folder saved by the user
    /// and migrating from a previous brand's data directory if the app was renamed.
    pub fn resolve_data_dir() -> Result<PathBuf> {
        if let Ok(env_dir) = std::env::var("STASH_DATA_DIR") {
            let trimmed = env_dir.trim();
            if !trimmed.is_empty() {
                return Ok(PathBuf::from(trimmed));
            }
        }
        let base_dir = Self::default_app_data_dir()?;
        let legacy_dirs = Self::legacy_app_data_dirs();
        let _ = Self::migrate_from_legacy_dirs_if_needed(&base_dir, &legacy_dirs)?;
        let pointer_path = base_dir.join(POINTER_FILENAME);
        if pointer_path.exists() {
            if let Ok(raw) = fs::read_to_string(&pointer_path) {
                if let Ok(val) = serde_json::from_str::<serde_json::Value>(&raw) {
                    if let Some(custom) = val.get("dataDir").and_then(|v| v.as_str()) {
                        let custom_path = PathBuf::from(custom);
                        if !custom.trim().is_empty() {
                            return Ok(custom_path);
                        }
                    }
                }
            }
        }
        Ok(base_dir)
    }

    /// Saves a pointer so both the desktop app and AI connector use the chosen folder.
    pub fn set_custom_data_dir(new_dir: Option<&Path>) -> Result<PathBuf> {
        let base_dir = Self::default_app_data_dir()?;
        fs::create_dir_all(&base_dir)?;
        let pointer_path = base_dir.join(POINTER_FILENAME);
        let pointer_txt_path = base_dir.join(POINTER_TXT_FILENAME);
        match new_dir {
            Some(dir) => {
                fs::create_dir_all(dir)?;
                let payload = serde_json::json!({ "dataDir": dir.to_string_lossy() });
                fs::write(&pointer_path, serde_json::to_string_pretty(&payload)?)?;
                // The Windows uninstaller reads this one. UTF-16 keeps names like "Zoë" intact there.
                let text = format!("\u{feff}{}", dir.to_string_lossy());
                let utf16: Vec<u8> = text.encode_utf16().flat_map(u16::to_le_bytes).collect();
                let _ = fs::write(&pointer_txt_path, utf16);
                Ok(dir.to_path_buf())
            }
            None => {
                if pointer_path.exists() {
                    fs::remove_file(&pointer_path)?;
                }
                if pointer_txt_path.exists() {
                    let _ = fs::remove_file(&pointer_txt_path);
                }
                Ok(base_dir)
            }
        }
    }

    pub fn open_default() -> Result<Self> {
        let dir = Self::resolve_data_dir()?;
        Self::open_in_dir(&dir)
    }

    pub fn open_in_dir(dir: &Path) -> Result<Self> {
        fs::create_dir_all(dir)?;
        let db_path = dir.join(DB_FILENAME);
        let existing_len = if db_path.exists() {
            let len = fs::metadata(&db_path).map(|m| m.len()).unwrap_or(0);
            if len > 0 && len < 100 {
                return Err(StashError::CorruptNotebook(MSG_CORRUPT_NOTEBOOK.to_string()));
            }
            len
        } else {
            0
        };
        let conn = Connection::open(&db_path)?;
        conn.busy_timeout(std::time::Duration::from_millis(10_000))?;
        let _ = conn.execute_batch(
            "PRAGMA mmap_size = 268435456;
             PRAGMA cache_size = -65536;
             PRAGMA temp_store = MEMORY;",
        );
        let notebook = Self {
            conn,
            data_dir: dir.to_path_buf(),
            local_write_gen: AtomicU64::new(1),
            vector_cache: Mutex::new(None),
            section_vector_cache: Mutex::new(None),
            last_notes_sync_ms: AtomicU64::new(0),

            ai_view: std::sync::atomic::AtomicBool::new(false),
        };
        notebook.verify_integrity(existing_len)?;
        notebook.init_schema()?;
        let _ = notebook.ensure_daily_backup_at(Utc::now());
        Ok(notebook)
    }

    pub(crate) fn bump_write_gen(&self) {
        self.local_write_gen.fetch_add(1, Ordering::Relaxed);
    }

    pub(crate) fn local_write_gen(&self) -> u64 {
        self.local_write_gen.load(Ordering::Relaxed)
    }

    fn verify_integrity(&self, existing_len: u64) -> Result<()> {
        // For notebooks under 4 MB, run SQLite's full B-tree quick_check(1).
        // For massive multi-tens-of-megabytes notebooks (e.g. 50,000 memories = ~86 MB),
        // probing sqlite_master + root & tail B-tree pages verifies header, WAL, and schema
        // integrity in < 1 ms instead of scanning 22,000 4KB pages twice on cold startup.
        if existing_len < 4 * 1024 * 1024 {
            let check: String = self
                .conn
                .query_row("PRAGMA quick_check(1);", [], |r| r.get(0))
                .map_err(|e| {
                    let err = StashError::Database(e);
                    if err.kind_tag() == ErrorKindTag::NotebookLocked {
                        err
                    } else {
                        StashError::CorruptNotebook(MSG_CORRUPT_NOTEBOOK.to_string())
                    }
                })?;
            if !check.eq_ignore_ascii_case("ok") {
                return Err(StashError::CorruptNotebook(MSG_CORRUPT_NOTEBOOK.to_string()));
            }
            return Ok(());
        }

        let map_probe_err = |e: rusqlite::Error| {
            let err = StashError::Database(e);
            if err.kind_tag() == ErrorKindTag::NotebookLocked {
                err
            } else {
                StashError::CorruptNotebook(MSG_CORRUPT_NOTEBOOK.to_string())
            }
        };
        let table_count: i64 = self
            .conn
            .query_row("SELECT COUNT(*) FROM sqlite_master", [], |r| r.get(0))
            .map_err(map_probe_err)?;
        if table_count > 0 {
            let _ = self
                .conn
                .query_row(
                    "SELECT id FROM memories ORDER BY rowid DESC LIMIT 1",
                    [],
                    |r| r.get::<_, String>(0),
                )
                .optional()
                .map_err(map_probe_err)?;
        }
        Ok(())
    }

    pub fn open_in_memory() -> Result<Self> {
        let conn = Connection::open_in_memory()?;
        let notebook = Self {
            conn,
            data_dir: PathBuf::from(":memory:"),
            local_write_gen: AtomicU64::new(1),
            vector_cache: Mutex::new(None),
            section_vector_cache: Mutex::new(None),
            last_notes_sync_ms: AtomicU64::new(0),

            ai_view: std::sync::atomic::AtomicBool::new(false),
        };
        notebook.init_schema()?;
        Ok(notebook)
    }

    pub fn data_dir(&self) -> &Path {
        &self.data_dir
    }

    pub fn db_path(&self) -> PathBuf {
        self.data_dir.join(DB_FILENAME)
    }

    /// Runs a batch of notebook writes inside one SQLite transaction for fast imports/seeding.
    pub fn with_batch_transaction<F, T>(&self, f: F) -> Result<T>
    where
        F: FnOnce(&Self) -> Result<T>,
    {
        if self.conn.is_autocommit() {
            self.conn.execute_batch("BEGIN IMMEDIATE;")?;
            match f(self) {
                Ok(val) => {
                    self.conn.execute_batch("COMMIT;")?;
                    let _ = self.ensure_daily_backup_at(Utc::now());
                    Ok(val)
                }
                Err(err) => {
                    let _ = self.conn.execute_batch("ROLLBACK;");
                    Err(err)
                }
            }
        } else {
            f(self)
        }
    }

    fn init_schema(&self) -> Result<()> {
        self.conn.execute_batch(
            "
            PRAGMA journal_mode = WAL;
            PRAGMA foreign_keys = ON;
            PRAGMA busy_timeout = 10000;

            CREATE TABLE IF NOT EXISTS memories (
                id TEXT PRIMARY KEY,
                text TEXT NOT NULL,
                source TEXT NOT NULL,
                created_at TEXT NOT NULL,
                updated_at TEXT NOT NULL,
                confirmed_at TEXT NOT NULL,
                stored_label TEXT NOT NULL CHECK(stored_label IN ('green', 'yellow')),
                replaces_id TEXT NULL,
                replaced_by_id TEXT NULL,
                embedding BLOB NOT NULL,
                deleted_at TEXT NULL,
                word_count INTEGER NULL
            );

            CREATE VIRTUAL TABLE IF NOT EXISTS memories_fts USING fts5(
                memory_id UNINDEXED,
                text,
                source,
                tokenize = 'porter unicode61'
            );

            CREATE TABLE IF NOT EXISTS handoff_notes (
                id TEXT PRIMARY KEY,
                from_helper TEXT NOT NULL,
                to_helper TEXT NOT NULL,
                topic TEXT NOT NULL,
                summary TEXT NOT NULL,
                next_step TEXT NOT NULL,
                created_at TEXT NOT NULL
            );

            CREATE TABLE IF NOT EXISTS mistakes (
                id TEXT PRIMARY KEY,
                topic TEXT NOT NULL,
                helper TEXT NOT NULL,
                what_happened TEXT NOT NULL,
                what_to_do_instead TEXT NOT NULL,
                created_at TEXT NOT NULL
            );

            CREATE TABLE IF NOT EXISTS search_savings (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                day_key TEXT NOT NULL,
                returned_words INTEGER NOT NULL,
                searched_words INTEGER NOT NULL,
                saved_words INTEGER NOT NULL,
                created_at TEXT NOT NULL
            );

            CREATE TABLE IF NOT EXISTS ai_rate_log (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                action TEXT NOT NULL,
                created_at TEXT NOT NULL
            );

            CREATE TABLE IF NOT EXISTS settings (
                key TEXT PRIMARY KEY,
                value TEXT NOT NULL
            );

            CREATE INDEX IF NOT EXISTS idx_memories_active_updated
                ON memories(deleted_at, replaced_by_id, updated_at DESC);
            CREATE INDEX IF NOT EXISTS idx_search_savings_day
                ON search_savings(day_key);
            CREATE INDEX IF NOT EXISTS idx_ai_rate_action_time
                ON ai_rate_log(action, created_at);

            CREATE TABLE IF NOT EXISTS notes_index (
                rel_path TEXT PRIMARY KEY,
                folder TEXT NOT NULL,
                title TEXT NOT NULL,
                project TEXT NULL,
                tags_json TEXT NOT NULL,
                source TEXT NOT NULL,
                trust TEXT NOT NULL,
                verified_at TEXT NULL,
                created_at TEXT NOT NULL,
                updated_at TEXT NOT NULL,
                replaced_by TEXT NULL,
                goal TEXT NULL,
                status TEXT NULL,
                next_step TEXT NULL,
                word_count INTEGER NOT NULL,
                char_count INTEGER NOT NULL,
                file_len INTEGER NOT NULL,
                file_mtime_ms INTEGER NOT NULL,
                open_tasks_json TEXT NOT NULL,
                pending_proposal_json TEXT NULL
            );

            CREATE TABLE IF NOT EXISTS note_sections (
                id TEXT PRIMARY KEY,
                note_path TEXT NOT NULL,
                section_idx INTEGER NOT NULL,
                heading TEXT NOT NULL,
                content TEXT NOT NULL,
                word_count INTEGER NOT NULL,
                embedding BLOB NOT NULL
            );

            CREATE VIRTUAL TABLE IF NOT EXISTS note_sections_fts USING fts5(
                section_id UNINDEXED,
                note_path UNINDEXED,
                title,
                heading,
                project,
                tags,
                content,
                tokenize = 'porter unicode61'
            );

            CREATE TABLE IF NOT EXISTS note_links (
                from_path TEXT NOT NULL,
                target TEXT NOT NULL
            );

            CREATE TABLE IF NOT EXISTS notes_forgotten (
                trash_id TEXT PRIMARY KEY,
                original_path TEXT NOT NULL,
                title TEXT NOT NULL,
                deleted_at TEXT NOT NULL
            );

            CREATE TABLE IF NOT EXISTS project_views (
                project_name TEXT PRIMARY KEY,
                last_viewed_at TEXT NOT NULL
            );

            CREATE INDEX IF NOT EXISTS idx_notes_index_project
                ON notes_index(project, updated_at DESC);
            CREATE INDEX IF NOT EXISTS idx_notes_index_folder
                ON notes_index(folder, updated_at DESC);
            CREATE INDEX IF NOT EXISTS idx_note_sections_note
                ON note_sections(note_path, section_idx);
            CREATE INDEX IF NOT EXISTS idx_note_links_from
                ON note_links(from_path);
            ",
        )?;

        {
            let mut stmt = self.conn.prepare("PRAGMA table_info(notes_index)")?;
            let cols = stmt
                .query_map([], |r| r.get::<_, String>(1))?
                .collect::<std::result::Result<Vec<_>, _>>()?;
            if !cols.iter().any(|c| c == "privacy") {
                self.conn.execute("ALTER TABLE notes_index ADD COLUMN privacy TEXT NULL", [])?;
                // Re-read every note once so labels already in its frontmatter are picked up.
                self.conn.execute("UPDATE notes_index SET file_mtime_ms = -1", [])?;
            }
        }
        self.init_team_schema()?;
        self.init_capture_schema()?;
        self.init_skills_schema()?;
        self.purge_expired_team_items_at(Utc::now())?;

        // Seamless upgrade for older notebooks lacking `deleted_at` or `word_count`
        let (has_deleted_at, has_word_count) = {
            let mut stmt = self.conn.prepare("PRAGMA table_info(memories)")?;
            let cols = stmt
                .query_map([], |r| r.get::<_, String>(1))?
                .collect::<std::result::Result<Vec<_>, _>>()?;
            (
                cols.iter().any(|c| c == "deleted_at"),
                cols.iter().any(|c| c == "word_count"),
            )
        };
        if !has_deleted_at {
            self.conn
                .execute("ALTER TABLE memories ADD COLUMN deleted_at TEXT NULL", [])?;
        }
        if !has_word_count {
            self.conn
                .execute("ALTER TABLE memories ADD COLUMN word_count INTEGER NULL", [])?;
        }

        // Seed default settings if absent
        let default_ageing = std::env::var("STASH_AGEING_DAYS")
            .ok()
            .and_then(|v| v.parse::<i64>().ok())
            .filter(|&d| d >= 1)
            .unwrap_or(DEFAULT_AGEING_DAYS);

        self.set_setting_if_missing("ageing_days", &default_ageing.to_string())?;
        self.set_setting_if_missing("search_mode", SearchMode::Hybrid.as_str())?;
        self.set_setting_if_missing("text_size", TextSize::Normal.as_str())?;
        self.set_setting_if_missing("onboarding_completed", "false")?;
        self.set_setting_if_missing("dismissed_tips", "[]")?;
        self.set_setting_if_missing("show_more", "false")?;

        self.purge_expired_forgotten_at(Utc::now())?;
        let _ = self.purge_expired_forgotten_notes_at(Utc::now());

        Ok(())
    }

    fn set_setting_if_missing(&self, key: &str, value: &str) -> Result<()> {
        self.conn.execute(
            "INSERT OR IGNORE INTO settings (key, value) VALUES (?1, ?2)",
            params![key, value],
        )?;
        Ok(())
    }

    pub fn get_setting(&self, key: &str) -> Result<Option<String>> {
        let val = self
            .conn
            .query_row(
                "SELECT value FROM settings WHERE key = ?1",
                params![key],
                |row| row.get::<_, String>(0),
            )
            .optional()?;
        Ok(val)
    }

    pub fn set_setting(&self, key: &str, value: &str) -> Result<()> {
        self.conn.execute(
            "INSERT INTO settings (key, value) VALUES (?1, ?2)
             ON CONFLICT(key) DO UPDATE SET value = excluded.value",
            params![key, value],
        )?;
        Ok(())
    }

    pub fn get_ageing_days(&self) -> Result<i64> {
        let raw = self.get_setting("ageing_days")?;
        Ok(raw
            .and_then(|v| v.parse::<i64>().ok())
            .filter(|&d| d >= 1)
            .unwrap_or(DEFAULT_AGEING_DAYS))
    }

    pub fn set_ageing_days(&self, days: i64) -> Result<i64> {
        if days < 1 || days > 3650 {
            return Err(StashError::InvalidInput(
                "Ageing time must be between 1 and 3650 days.".into(),
            ));
        }
        self.set_setting("ageing_days", &days.to_string())?;
        Ok(days)
    }

    pub fn get_search_mode(&self) -> Result<SearchMode> {
        let raw = self.get_setting("search_mode")?;
        Ok(raw
            .map(|s| SearchMode::parse(&s))
            .unwrap_or(SearchMode::Hybrid))
    }

    pub fn set_search_mode(&self, mode: SearchMode) -> Result<SearchMode> {
        self.set_setting("search_mode", mode.as_str())?;
        Ok(mode)
    }

    pub fn get_text_size(&self) -> Result<TextSize> {
        let raw = self.get_setting("text_size")?;
        Ok(raw
            .map(|s| TextSize::parse(&s))
            .unwrap_or(TextSize::Normal))
    }

    pub fn set_text_size(&self, size: TextSize) -> Result<TextSize> {
        self.set_setting("text_size", size.as_str())?;
        Ok(size)
    }

    pub fn get_show_more(&self) -> Result<bool> {
        Ok(self
            .get_setting("show_more")?
            .map(|v| v == "true")
            .unwrap_or(false))
    }

    pub fn set_show_more(&self, enabled: bool) -> Result<bool> {
        self.set_setting("show_more", if enabled { "true" } else { "false" })?;
        Ok(enabled)
    }

    pub fn get_settings(&self) -> Result<AppSettings> {
        let ageing_days = self.get_ageing_days()?;
        let search_mode = self.get_search_mode()?;
        let text_size = self.get_text_size()?;
        let onboarding_completed = self
            .get_setting("onboarding_completed")?
            .map(|v| v == "true")
            .unwrap_or(false);
        let dismissed_tips: Vec<String> = self
            .get_setting("dismissed_tips")?
            .and_then(|v| serde_json::from_str(&v).ok())
            .unwrap_or_default();
        let show_more = self.get_show_more()?;

        let is_custom = Self::default_app_data_dir()
            .map(|d| d != self.data_dir)
            .unwrap_or(false);
        let data_folder_label = if is_custom {
            "Saved privately in your chosen folder on this computer".to_string()
        } else {
            "Saved privately on this computer (your personal app folder)".to_string()
        };

        Ok(AppSettings {
            ageing_days,
            search_mode,
            text_size,
            onboarding_completed,
            dismissed_tips,
            data_folder_label,
            show_more,
        })
    }

    pub fn set_onboarding_completed(&self, completed: bool) -> Result<()> {
        self.set_setting("onboarding_completed", if completed { "true" } else { "false" })
    }

    pub fn dismiss_tip(&self, tip_id: &str) -> Result<Vec<String>> {
        let mut tips: Vec<String> = self
            .get_setting("dismissed_tips")?
            .and_then(|v| serde_json::from_str(&v).ok())
            .unwrap_or_default();
        if !tips.iter().any(|t| t == tip_id) {
            tips.push(tip_id.to_string());
            self.set_setting("dismissed_tips", &serde_json::to_string(&tips)?)?;
        }
        Ok(tips)
    }

    pub fn effective_label_for(
        stored_label: TrustLabel,
        confirmed_at: DateTime<Utc>,
        ageing_days: i64,
        now: DateTime<Utc>,
    ) -> (TrustLabel, bool) {
        match stored_label {
            TrustLabel::Green => {
                let threshold = Duration::days(ageing_days.max(1));
                if now - confirmed_at >= threshold {
                    (TrustLabel::Yellow, true)
                } else {
                    (TrustLabel::Green, false)
                }
            }
            TrustLabel::Yellow => (TrustLabel::Yellow, false),
            TrustLabel::Grey => (TrustLabel::Grey, false),
        }
    }

    pub(crate) fn row_to_memory(
        &self,
        row: &StoredMemoryRow,
        ageing_days: i64,
        now: DateTime<Utc>,
    ) -> Memory {
        let (effective_label, aged_to_yellow) =
            Self::effective_label_for(row.stored_label, row.confirmed_at, ageing_days, now);
        let forgotten_days_left = row.deleted_at.map(|del_at| {
            let elapsed_days = (now - del_at).num_days().max(0);
            (FORGOTTEN_RETENTION_DAYS - elapsed_days).max(0)
        });
        Memory {
            id: row.id.clone(),
            text: row.text.clone(),
            source: row.source.clone(),
            created_at: row.created_at,
            updated_at: row.updated_at,
            confirmed_at: row.confirmed_at,
            stored_label: row.stored_label,
            effective_label,
            plain_label: effective_label.plain_text().to_string(),
            aged_to_yellow,
            age_text: format_age(row.updated_at, now),
            replaces_id: row.replaces_id.clone(),
            replaced_by_id: row.replaced_by_id.clone(),
            is_replaced: row.replaced_by_id.is_some(),
            deleted_at: row.deleted_at,
            is_forgotten: row.deleted_at.is_some(),
            forgotten_days_left,
        }
    }

    fn parse_memory_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<StoredMemoryRow> {
        let created_raw = row.get_ref(3)?.as_str().unwrap_or("");
        let updated_raw = row.get_ref(4)?.as_str().unwrap_or("");
        let confirmed_raw = row.get_ref(5)?.as_str().unwrap_or("");
        let label_raw = row.get_ref(6)?.as_str().unwrap_or("green");
        let deleted_raw = row.get_ref(10)?.as_str().ok();

        let created_at = parse_rfc3339_fast(created_raw).unwrap_or_else(Utc::now);
        let updated_at = parse_rfc3339_fast(updated_raw).unwrap_or(created_at);
        let confirmed_at = parse_rfc3339_fast(confirmed_raw).unwrap_or(updated_at);
        let deleted_at = deleted_raw.and_then(parse_rfc3339_fast);

        Ok(StoredMemoryRow {
            id: row.get(0)?,
            text: row.get(1)?,
            source: row.get(2)?,
            created_at,
            updated_at,
            confirmed_at,
            stored_label: TrustLabel::from_db_str(&label_raw),
            replaces_id: row.get(7)?,
            replaced_by_id: row.get(8)?,
            embedding: row.get(9)?,
            deleted_at,
        })
    }

    /// Adds a new memory to the notebook.
    /// Grey ("I don't know this yet") can NEVER be stored as a fact.
    pub fn remember_at(&self, input: NewMemoryInput, now: DateTime<Utc>) -> Result<Memory> {
        let text = input.text.trim().to_string();
        let source = input.source.trim().to_string();
        if text.is_empty() {
            return Err(StashError::InvalidInput("Memory text cannot be empty.".into()));
        }
        if source.is_empty() {
            return Err(StashError::InvalidInput(
                "Please include where this memory came from.".into(),
            ));
        }
        check_max_chars(&text, "memory", MAX_MEMORY_CHARS)?;
        check_max_chars(&source, "source label", MAX_SOURCE_CHARS)?;
        if input.label == TrustLabel::Grey {
            return Err(StashError::InvalidInput(
                "\"I don't know this yet\" is never stored as a fact.".into(),
            ));
        }

        if let Some(ref old_id) = input.replaces_id {
            let exists: Option<String> = self
                .conn
                .query_row(
                    "SELECT id FROM memories WHERE id = ?1 AND deleted_at IS NULL",
                    params![old_id],
                    |r| r.get(0),
                )
                .optional()?;
            if exists.is_none() {
                return Err(StashError::NotFound(format!(
                    "Memory to replace was not found ({old_id})."
                )));
            }
        }

        let id = Uuid::new_v4().to_string();
        let now_str = now.to_rfc3339();
        let emb = encode_embedding(&compute_embedding(&format!("{text} {source}")));
        let wc = (word_count(&text) + word_count(&source)) as i64;

        let own_tx = self.conn.is_autocommit();
        if own_tx {
            self.conn.execute_batch("BEGIN IMMEDIATE;")?;
        }
        let write_res: Result<()> = (|| {
            self.conn.execute(
                "INSERT INTO memories (
                    id, text, source, created_at, updated_at, confirmed_at,
                    stored_label, replaces_id, replaced_by_id, embedding, deleted_at, word_count
                 ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, NULL, ?9, NULL, ?10)",
                params![
                    id,
                    text,
                    source,
                    now_str,
                    now_str,
                    now_str,
                    input.label.as_db_str(),
                    input.replaces_id,
                    emb,
                    wc
                ],
            )?;

            self.conn.execute(
                "INSERT INTO memories_fts (memory_id, text, source) VALUES (?1, ?2, ?3)",
                params![id, text, source],
            )?;

            if let Some(ref old_id) = input.replaces_id {
                self.conn.execute(
                    "UPDATE memories SET replaced_by_id = ?1, updated_at = ?2 WHERE id = ?3",
                    params![id, now_str, old_id],
                )?;
            }
            Ok(())
        })();

        match write_res {
            Ok(()) => {
                self.bump_write_gen();
                if own_tx {
                    self.conn.execute_batch("COMMIT;")?;
                    let _ = self.ensure_daily_backup_at(now);
                }
            }
            Err(e) => {
                if own_tx {
                    let _ = self.conn.execute_batch("ROLLBACK;");
                }
                return Err(e);
            }
        }
        self.get_memory_at(&id, now)?
            .ok_or_else(|| StashError::NotFound("Failed to reload saved memory.".into()))
    }

    pub fn remember(&self, text: &str, source: &str, replaces_id: Option<String>) -> Result<Memory> {
        self.remember_at(
            NewMemoryInput {
                text: text.to_string(),
                source: source.to_string(),
                label: TrustLabel::Green,
                replaces_id,
            },
            Utc::now(),
        )
    }

    pub fn remember_with_label(
        &self,
        text: &str,
        source: &str,
        label: TrustLabel,
        replaces_id: Option<String>,
        at: DateTime<Utc>,
    ) -> Result<Memory> {
        self.remember_at(
            NewMemoryInput {
                text: text.to_string(),
                source: source.to_string(),
                label,
                replaces_id,
            },
            at,
        )
    }

    pub fn get_memory_at(&self, id: &str, now: DateTime<Utc>) -> Result<Option<Memory>> {
        let ageing_days = self.get_ageing_days()?;
        let row = self
            .conn
            .query_row(
                "SELECT id, text, source, created_at, updated_at, confirmed_at,
                        stored_label, replaces_id, replaced_by_id, embedding, deleted_at
                 FROM memories WHERE id = ?1 AND deleted_at IS NULL",
                params![id],
                Self::parse_memory_row,
            )
            .optional()?;
        Ok(row.map(|r| self.row_to_memory(&r, ageing_days, now)))
    }

    pub fn get_memory(&self, id: &str) -> Result<Option<Memory>> {
        self.get_memory_at(id, Utc::now())
    }

    /// Re-confirms a memory: turns it Green ("I know this") and resets its ageing clock.
    pub fn confirm_at(&self, id: &str, now: DateTime<Utc>) -> Result<Memory> {
        check_max_chars(id, "memory id", 128)?;
        let now_str = now.to_rfc3339();
        let updated = self.conn.execute(
            "UPDATE memories
             SET stored_label = 'green', confirmed_at = ?1, updated_at = ?1
             WHERE id = ?2 AND deleted_at IS NULL",
            params![now_str, id],
        )?;
        if updated == 0 {
            return Err(StashError::NotFound(format!("Memory not found ({id}).")));
        }
        self.get_memory_at(id, now)?
            .ok_or_else(|| StashError::NotFound(format!("Memory not found ({id}).")))
    }

    pub fn confirm(&self, id: &str) -> Result<Memory> {
        self.confirm_at(id, Utc::now())
    }

    /// Corrects an older memory by creating a new Green memory that replaces it,
    /// keeping the old one hidden and linked so history stays transparent.
    pub fn correct_at(
        &self,
        old_id: &str,
        new_text: &str,
        source: Option<&str>,
        now: DateTime<Utc>,
    ) -> Result<Memory> {
        self.correct_with_label_at(old_id, new_text, source, TrustLabel::Green, now)
    }

    fn correct_with_label_at(
        &self,
        old_id: &str,
        new_text: &str,
        source: Option<&str>,
        label: TrustLabel,
        now: DateTime<Utc>,
    ) -> Result<Memory> {
        let old = self
            .get_memory_at(old_id, now)?
            .ok_or_else(|| StashError::NotFound(format!("Memory not found ({old_id}).")))?;
        let resolved_source = source
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or(&old.source)
            .to_string();

        self.remember_at(
            NewMemoryInput {
                text: new_text.to_string(),
                source: resolved_source,
                label,
                replaces_id: Some(old_id.to_string()),
            },
            now,
        )
    }

    pub fn correct(&self, old_id: &str, new_text: &str, source: Option<&str>) -> Result<Memory> {
        self.correct_at(old_id, new_text, source, Utc::now())
    }

    /// Permanently purges any forgotten memories whose 30-day recovery window has expired.
    pub fn purge_expired_forgotten_at(&self, now: DateTime<Utc>) -> Result<usize> {
        let mut stmt = self
            .conn
            .prepare("SELECT id, deleted_at FROM memories WHERE deleted_at IS NOT NULL")?;
        let candidates = stmt
            .query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))?
            .collect::<std::result::Result<Vec<_>, _>>()?;

        let mut expired_ids = Vec::new();
        for (id, del_raw) in candidates {
            if let Ok(dt) = DateTime::parse_from_rfc3339(&del_raw) {
                let del_utc = dt.with_timezone(&Utc);
                if now - del_utc >= Duration::days(FORGOTTEN_RETENTION_DAYS) {
                    expired_ids.push(id);
                }
            }
        }

        if expired_ids.is_empty() {
            return Ok(0);
        }

        let tx = rusqlite::Transaction::new_unchecked(
            &self.conn,
            rusqlite::TransactionBehavior::Immediate,
        )?;
        for id in &expired_ids {
            tx.execute(
                "UPDATE memories SET replaced_by_id = 'deleted' WHERE replaced_by_id = ?1",
                params![id],
            )?;
            tx.execute(
                "UPDATE memories SET replaces_id = NULL WHERE replaces_id = ?1",
                params![id],
            )?;
            tx.execute("DELETE FROM memories_fts WHERE memory_id = ?1", params![id])?;
            tx.execute("DELETE FROM memories WHERE id = ?1", params![id])?;
        }
        tx.commit()?;
        self.bump_write_gen();
        Ok(expired_ids.len())
    }

    /// Moves a memory into the "Recently forgotten" bin for 30 days (recoverable via `restore`).
    /// Any older memory it had replaced stays set aside so it never resurrects unexpectedly.
    pub fn forget_at(&self, id: &str, now: DateTime<Utc>) -> Result<bool> {
        check_max_chars(id, "memory id", 128)?;
        let now_str = now.to_rfc3339();
        let tx = rusqlite::Transaction::new_unchecked(
            &self.conn,
            rusqlite::TransactionBehavior::Immediate,
        )?;
        tx.execute("DELETE FROM memories_fts WHERE memory_id = ?1", params![id])?;
        let updated = tx.execute(
            "UPDATE memories
             SET deleted_at = ?1, updated_at = ?1
             WHERE id = ?2 AND deleted_at IS NULL",
            params![now_str, id],
        )?;
        tx.commit()?;
        if updated > 0 {
            self.bump_write_gen();
        }
        Ok(updated > 0)
    }

    pub fn forget(&self, id: &str) -> Result<bool> {
        self.forget_at(id, Utc::now())
    }

    /// Restores (undoes) a memory from the "Recently forgotten" bin back into the notebook.
    pub fn restore_at(&self, id: &str, now: DateTime<Utc>) -> Result<Memory> {
        check_max_chars(id, "memory id", 128)?;
        self.purge_expired_forgotten_at(now)?;
        let row: Option<(String, String)> = self
            .conn
            .query_row(
                "SELECT text, source FROM memories WHERE id = ?1 AND deleted_at IS NOT NULL",
                params![id],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()?;

        let Some((text, source)) = row else {
            return Err(StashError::NotFound(
                "That forgotten memory could not be found (or its 30-day recovery window ended)."
                    .into(),
            ));
        };

        let now_str = now.to_rfc3339();
        let tx = rusqlite::Transaction::new_unchecked(
            &self.conn,
            rusqlite::TransactionBehavior::Immediate,
        )?;
        tx.execute(
            "UPDATE memories SET deleted_at = NULL, updated_at = ?1 WHERE id = ?2",
            params![now_str, id],
        )?;
        tx.execute("DELETE FROM memories_fts WHERE memory_id = ?1", params![id])?;
        tx.execute(
            "INSERT INTO memories_fts (memory_id, text, source) VALUES (?1, ?2, ?3)",
            params![id, text, source],
        )?;
        tx.commit()?;
        self.bump_write_gen();

        self.get_memory_at(id, now)?
            .ok_or_else(|| StashError::NotFound("Could not reload restored memory.".into()))
    }

    pub fn restore(&self, id: &str) -> Result<Memory> {
        self.restore_at(id, Utc::now())
    }

    // --- AI-safe rate-limited entry points ---

    pub(crate) fn check_and_record_ai_rate_at(
        &self,
        action: &str,
        limit: usize,
        friendly_msg: &str,
        now: DateTime<Utc>,
    ) -> Result<()> {
        let window_start = (now - Duration::seconds(60)).to_rfc3339();
        self.conn.execute(
            "DELETE FROM ai_rate_log WHERE created_at <= ?1",
            params![window_start],
        )?;
        let recent_count: i64 = self.conn.query_row(
            "SELECT COUNT(*) FROM ai_rate_log WHERE action = ?1 AND created_at > ?2",
            params![action, window_start],
            |r| r.get(0),
        )?;
        if recent_count as usize >= limit {
            return Err(StashError::RateLimited(friendly_msg.to_string()));
        }
        self.conn.execute(
            "INSERT INTO ai_rate_log (action, created_at) VALUES (?1, ?2)",
            params![action, now.to_rfc3339()],
        )?;
        Ok(())
    }

    /// Saves a memory coming from a connected AI:
    /// - Enforces per-minute rate limit so a tricked AI cannot flood the notebook.
    /// - Always stamps source as `"Saved by your AI"` so the user can tell it apart.
    /// - Always saves it yellow ("I think this"): only the user can make a memory
    ///   green, by tapping "Still true" in the app. An AI saying "the user told me"
    ///   is not proof (it could be mistaken or tricked by something it read).
    pub fn ai_remember_at(
        &self,
        text: &str,
        replaces_id: Option<String>,
        now: DateTime<Utc>,
    ) -> Result<Memory> {
        check_max_chars(text.trim(), "memory", MAX_MEMORY_CHARS)?;
        self.check_and_record_ai_rate_at(
            "remember",
            AI_REMEMBER_LIMIT_PER_MINUTE,
            "Slow down a moment — your AI saved several notes in the last minute. Please wait a minute before saving more so your notebook stays tidy.",
            now,
        )?;
        self.remember_at(
            NewMemoryInput {
                text: text.to_string(),
                source: AI_SOURCE_LABEL.to_string(),
                label: TrustLabel::Yellow,
                replaces_id,
            },
            now,
        )
    }

    pub fn ai_remember(&self, text: &str, replaces_id: Option<String>) -> Result<Memory> {
        self.ai_remember_at(text, replaces_id, Utc::now())
    }

    pub fn ai_correct_at(
        &self,
        old_id: &str,
        new_text: &str,
        now: DateTime<Utc>,
    ) -> Result<Memory> {
        check_max_chars(new_text.trim(), "memory", MAX_MEMORY_CHARS)?;
        self.check_and_record_ai_rate_at(
            "remember",
            AI_REMEMBER_LIMIT_PER_MINUTE,
            "Slow down a moment — your AI updated several notes in the last minute. Please wait a minute before saving more.",
            now,
        )?;
        // The AI's new wording waits for the user too: saved yellow, never green.
        self.correct_with_label_at(old_id, new_text, Some(AI_SOURCE_LABEL), TrustLabel::Yellow, now)
    }

    pub fn ai_correct(&self, old_id: &str, new_text: &str) -> Result<Memory> {
        self.ai_correct_at(old_id, new_text, Utc::now())
    }

    pub fn ai_forget_at(&self, id: &str, now: DateTime<Utc>) -> Result<bool> {
        self.check_and_record_ai_rate_at(
            "forget",
            AI_FORGET_LIMIT_PER_MINUTE,
            "Hold on — your AI tried to forget several notes in one minute. Stash paused further removals to protect your notebook. Anything already forgotten can be restored in Notebook → Recently forgotten.",
            now,
        )?;
        self.forget_at(id, now)
    }

    pub fn ai_forget(&self, id: &str) -> Result<bool> {
        self.ai_forget_at(id, Utc::now())
    }

    fn parse_display_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<StoredMemoryRow> {
        let created_raw = row.get_ref(3)?.as_str().unwrap_or("");
        let updated_raw = row.get_ref(4)?.as_str().unwrap_or("");
        let confirmed_raw = row.get_ref(5)?.as_str().unwrap_or("");
        let label_raw = row.get_ref(6)?.as_str().unwrap_or("green");
        let deleted_raw = row.get_ref(9)?.as_str().ok();

        let created_at = parse_rfc3339_fast(created_raw).unwrap_or_else(Utc::now);
        let updated_at = parse_rfc3339_fast(updated_raw).unwrap_or(created_at);
        let confirmed_at = parse_rfc3339_fast(confirmed_raw).unwrap_or(updated_at);
        let deleted_at = deleted_raw.and_then(parse_rfc3339_fast);

        Ok(StoredMemoryRow {
            id: row.get(0)?,
            text: row.get(1)?,
            source: row.get(2)?,
            created_at,
            updated_at,
            confirmed_at,
            stored_label: TrustLabel::from_db_str(label_raw),
            replaces_id: row.get(7)?,
            replaced_by_id: row.get(8)?,
            embedding: Vec::new(),
            deleted_at,
        })
    }

    pub(crate) fn load_display_rows(&self) -> Result<Vec<StoredMemoryRow>> {
        self.load_display_rows_for_sql_where("1 = 1", None)
    }

    fn load_display_rows_for_sql_where(
        &self,
        where_clause: &str,
        limit: Option<usize>,
    ) -> Result<Vec<StoredMemoryRow>> {
        let limit_sql = match limit {
            Some(n) => format!(" LIMIT {n}"),
            None => String::new(),
        };
        let sql = format!(
            "SELECT id, text, source, created_at, updated_at, confirmed_at,
                    stored_label, replaces_id, replaced_by_id, deleted_at
             FROM memories
             WHERE {where_clause}
             ORDER BY updated_at DESC{limit_sql}"
        );
        let mut stmt = self.conn.prepare(&sql)?;
        let rows = stmt
            .query_map([], Self::parse_display_row)?
            .collect::<std::result::Result<Vec<_>, _>>()?;
        Ok(rows)
    }

    /// Scans active vectors and total active word count using an in-memory aligned SIMD cache
    /// automatically invalidated on both local writes (`local_write_gen`) and cross-process
    /// WAL commits (`PRAGMA data_version`).
    pub(crate) fn scan_active_vectors_and_words(
        &self,
        query_vec: Option<&[f32; EMBEDDING_DIM]>,
        fts_scores: &HashMap<String, f32>,
        safety_candidate_ids: &HashSet<String>,
        trimmed_empty: bool,
    ) -> Result<(usize, usize, HashMap<String, f32>)> {
        let local_gen = self.local_write_gen.load(Ordering::Relaxed);
        let data_version: i64 = self
            .conn
            .query_row("PRAGMA data_version;", [], |r| r.get(0))
            .unwrap_or(0);

        let mut guard = self.vector_cache.lock().unwrap();
        let needs_rebuild = match guard.as_ref() {
            Some(cache) => {
                cache.local_gen != local_gen || cache.sqlite_data_version != data_version
            }
            None => true,
        };

        if needs_rebuild {
            let mut stmt = self.conn.prepare(
                "SELECT id, word_count, text, source, embedding
                 FROM memories
                 WHERE replaced_by_id IS NULL AND deleted_at IS NULL",
            )?;
            let mut rows = stmt.query([])?;
            let mut searched_words = 0usize;
            let mut ids = Vec::new();
            let mut vecs = Vec::new();

            while let Some(row) = rows.next()? {
                let id_str = row.get_ref(0)?.as_str().unwrap_or("").to_string();
                let wc = match row.get_ref(1)?.as_i64().ok() {
                    Some(v) if v >= 0 => v as usize,
                    _ => {
                        let t = row.get_ref(2)?.as_str().unwrap_or("");
                        let s = row.get_ref(3)?.as_str().unwrap_or("");
                        word_count(t) + word_count(s)
                    }
                };
                searched_words += wc;
                let blob = row.get_ref(4)?.as_blob().unwrap_or(&[]);
                let fixed = decode_embedding_fixed(blob).unwrap_or([0.0f32; EMBEDDING_DIM]);
                ids.push(id_str);
                vecs.push(fixed);
            }

            *guard = Some(ActiveVectorCache {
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
        let mut candidate_vec_scores: HashMap<String, f32> = HashMap::new();

        if !trimmed_empty && active_count > 0 {
            if let Some(qv) = query_vec {
                for (id, mv) in cache.ids.iter().zip(cache.vecs.iter()) {
                    let vec_sim = cosine_similarity_fixed(qv, mv).max(0.0);
                    if vec_sim >= 0.14
                        || fts_scores.contains_key(id)
                        || safety_candidate_ids.contains(id)
                    {
                        candidate_vec_scores.insert(id.clone(), vec_sim);
                    }
                }
            } else {
                for id in fts_scores.keys().chain(safety_candidate_ids.iter()) {
                    candidate_vec_scores.insert(id.clone(), 0.0);
                }
            }
        }

        Ok((active_count, searched_words, candidate_vec_scores))
    }

    pub(crate) fn load_active_rows_by_ids(&self, ids: &[String]) -> Result<Vec<ActiveScanRow>> {
        if ids.is_empty() {
            return Ok(Vec::new());
        }
        let mut stmt = self.conn.prepare(
            "SELECT id, text, source, created_at, updated_at, confirmed_at,
                    stored_label, replaces_id
             FROM memories
             WHERE id = ?1 AND replaced_by_id IS NULL AND deleted_at IS NULL",
        )?;
        let mut out = Vec::with_capacity(ids.len());
        for id in ids {
            if let Some(row) = stmt
                .query_row(params![id], |r| {
                    Ok(ActiveScanRow {
                        id: r.get(0)?,
                        text: r.get(1)?,
                        source: r.get(2)?,
                        created_raw: r.get(3)?,
                        updated_raw: r.get(4)?,
                        confirmed_raw: r.get(5)?,
                        label_raw: r.get(6)?,
                        replaces_id: r.get(7)?,
                    })
                })
                .optional()?
            {
                out.push(row);
            }
        }
        Ok(out)
    }

    pub(crate) fn materialize_scan_row(
        &self,
        row: &ActiveScanRow,
        ageing_days: i64,
        now: DateTime<Utc>,
    ) -> Memory {
        let created_at = parse_rfc3339_fast(&row.created_raw).unwrap_or(now);
        let updated_at = parse_rfc3339_fast(&row.updated_raw).unwrap_or(created_at);
        let confirmed_at = parse_rfc3339_fast(&row.confirmed_raw).unwrap_or(updated_at);
        let stored_label = TrustLabel::from_db_str(&row.label_raw);
        let (effective_label, aged_to_yellow) =
            Self::effective_label_for(stored_label, confirmed_at, ageing_days, now);
        Memory {
            id: row.id.clone(),
            text: row.text.clone(),
            source: row.source.clone(),
            created_at,
            updated_at,
            confirmed_at,
            stored_label,
            effective_label,
            plain_label: effective_label.plain_text().to_string(),
            aged_to_yellow,
            age_text: format_age(updated_at, now),
            replaces_id: row.replaces_id.clone(),
            replaced_by_id: None,
            is_replaced: false,
            deleted_at: None,
            is_forgotten: false,
            forgotten_days_left: None,
        }
    }

    pub fn list_memories_at(
        &self,
        filter: MemoryFilter,
        query: Option<&str>,
        now: DateTime<Utc>,
    ) -> Result<Vec<Memory>> {
        self.purge_expired_forgotten_at(now)?;
        let ageing_days = self.get_ageing_days()?;
        let sql_where = match filter {
            MemoryFilter::Active | MemoryFilter::Green | MemoryFilter::Yellow => {
                "deleted_at IS NULL AND replaced_by_id IS NULL"
            }
            MemoryFilter::Replaced => "deleted_at IS NULL AND replaced_by_id IS NOT NULL",
            MemoryFilter::Forgotten => "deleted_at IS NOT NULL",
            MemoryFilter::All => "deleted_at IS NULL",
        };
        let rows = self.load_display_rows_for_sql_where(sql_where, None)?;
        let q = query.map(|s| s.trim().to_ascii_lowercase()).unwrap_or_default();

        let memories: Vec<Memory> = rows
            .iter()
            .map(|r| self.row_to_memory(r, ageing_days, now))
            .filter(|m| match filter {
                MemoryFilter::Active => true,
                MemoryFilter::Green => m.effective_label == TrustLabel::Green,
                MemoryFilter::Yellow => m.effective_label == TrustLabel::Yellow,
                MemoryFilter::Replaced => true,
                MemoryFilter::Forgotten => true,
                MemoryFilter::All => true,
            })
            .filter(|m| {
                if q.is_empty() {
                    true
                } else {
                    m.text.to_ascii_lowercase().contains(&q)
                        || m.source.to_ascii_lowercase().contains(&q)
                        || m.plain_label.to_ascii_lowercase().contains(&q)
                }
            })
            .collect();

        Ok(memories)
    }

    pub fn list_memories(&self, filter: MemoryFilter, query: Option<&str>) -> Result<Vec<Memory>> {
        self.list_memories_at(filter, query, Utc::now())
    }

    pub fn today_summary_at(&self, now: DateTime<Utc>) -> Result<TodaySummary> {
        self.purge_expired_forgotten_at(now)?;
        let ageing_days = self.get_ageing_days()?;
        let today_date = now.date_naive();
        let today_prefix = today_date.format("%Y-%m-%d").to_string();

        // 1. Exact active/green/yellow counts via zero-allocation 2-column scan
        let mut total_active_memories = 0usize;
        let mut total_green_memories = 0usize;
        let mut total_yellow_memories = 0usize;
        {
            let mut stmt = self.conn.prepare(
                "SELECT stored_label, confirmed_at
                 FROM memories
                 WHERE deleted_at IS NULL AND replaced_by_id IS NULL",
            )?;
            let mut rows = stmt.query([])?;
            while let Some(row) = rows.next()? {
                total_active_memories += 1;
                let label_raw = row.get_ref(0)?.as_str().unwrap_or("green");
                let confirmed_raw = row.get_ref(1)?.as_str().unwrap_or("");
                let stored = TrustLabel::from_db_str(label_raw);
                let confirmed = parse_rfc3339_fast(confirmed_raw).unwrap_or(now);
                let (eff, _) = Self::effective_label_for(stored, confirmed, ageing_days, now);
                match eff {
                    TrustLabel::Green => total_green_memories += 1,
                    TrustLabel::Yellow => total_yellow_memories += 1,
                    TrustLabel::Grey => {}
                }
            }
        }

        // 2. Fetch capped display cards for TodayScreen (TodayScreen shows at most 15 per column)
        let today_rows = {
            let mut stmt = self.conn.prepare(
                "SELECT id, text, source, created_at, updated_at, confirmed_at,
                        stored_label, replaces_id, replaced_by_id, deleted_at
                 FROM memories
                 WHERE deleted_at IS NULL AND replaced_by_id IS NULL
                   AND (created_at LIKE ?1 OR updated_at LIKE ?1)
                 ORDER BY updated_at DESC
                 LIMIT 50",
            )?;
            let pattern = format!("{today_prefix}%");
            let rows = stmt
                .query_map(params![pattern], Self::parse_display_row)?
                .collect::<std::result::Result<Vec<_>, _>>()?;
            rows
        };
        let remembered_today: Vec<Memory> = today_rows
            .iter()
            .map(|r| self.row_to_memory(r, ageing_days, now))
            .filter(|m| {
                m.created_at.date_naive() == today_date || m.updated_at.date_naive() == today_date
            })
            .collect();

        let yellow_cutoff = (now - Duration::days(ageing_days.max(1))).to_rfc3339();
        let unsure_rows = {
            let mut stmt = self.conn.prepare(
                "SELECT id, text, source, created_at, updated_at, confirmed_at,
                        stored_label, replaces_id, replaced_by_id, deleted_at
                 FROM memories
                 WHERE deleted_at IS NULL AND replaced_by_id IS NULL
                   AND (stored_label = 'yellow' OR confirmed_at <= ?1)
                 ORDER BY updated_at DESC
                 LIMIT 50",
            )?;
            let rows = stmt
                .query_map(params![yellow_cutoff], Self::parse_display_row)?
                .collect::<std::result::Result<Vec<_>, _>>()?;
            rows
        };
        let unsure_memories: Vec<Memory> = unsure_rows
            .iter()
            .map(|r| self.row_to_memory(r, ageing_days, now))
            .filter(|m| m.effective_label == TrustLabel::Yellow)
            .collect();

        let replaced_rows = self.load_display_rows_for_sql_where(
            "deleted_at IS NULL AND replaced_by_id IS NOT NULL",
            Some(50),
        )?;
        let replaced_memories: Vec<Memory> = replaced_rows
            .iter()
            .map(|r| self.row_to_memory(r, ageing_days, now))
            .collect();

        let (saved_words_today, saved_words_all_time) = self.get_savings_totals_at(now)?;

        Ok(TodaySummary {
            remembered_today,
            unsure_memories,
            replaced_memories,
            total_active_memories,
            total_green_memories,
            total_yellow_memories,
            saved_words_today,
            saved_words_all_time,
            ageing_days,
        })
    }

    pub fn today_summary(&self) -> Result<TodaySummary> {
        self.today_summary_at(Utc::now())
    }

    pub fn record_search_savings_at(
        &self,
        returned_words: usize,
        searched_words: usize,
        now: DateTime<Utc>,
    ) -> Result<(usize, usize, usize)> {
        let saved_words = searched_words.saturating_sub(returned_words);
        let day_key = now.format("%Y-%m-%d").to_string();
        self.conn.execute(
            "INSERT INTO search_savings (day_key, returned_words, searched_words, saved_words, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5)",
            params![
                day_key,
                returned_words as i64,
                searched_words as i64,
                saved_words as i64,
                now.to_rfc3339()
            ],
        )?;
        let (today_total, all_time_total) = self.get_savings_totals_at(now)?;
        Ok((saved_words, today_total, all_time_total))
    }

    pub fn get_savings_totals_at(&self, now: DateTime<Utc>) -> Result<(usize, usize)> {
        let day_key = now.format("%Y-%m-%d").to_string();
        let today: i64 = self.conn.query_row(
            "SELECT COALESCE(SUM(saved_words), 0) FROM search_savings WHERE day_key = ?1",
            params![day_key],
            |r| r.get(0),
        )?;
        let all_time: i64 = self.conn.query_row(
            "SELECT COALESCE(SUM(saved_words), 0) FROM search_savings",
            [],
            |r| r.get(0),
        )?;
        Ok((today.max(0) as usize, all_time.max(0) as usize))
    }

    pub fn active_word_count(&self) -> Result<usize> {
        let mut stmt = self.conn.prepare(
            "SELECT text, source FROM memories WHERE replaced_by_id IS NULL AND deleted_at IS NULL",
        )?;
        let mut total = 0usize;
        let rows = stmt.query_map([], |r| {
            let text: String = r.get(0)?;
            let source: String = r.get(1)?;
            Ok((text, source))
        })?;
        for row in rows {
            let (text, source) = row?;
            total += word_count(&text) + word_count(&source);
        }
        Ok(total)
    }

    // --- Handoff notes ---

    pub fn add_handoff_note_at(
        &self,
        from_helper: &str,
        to_helper: &str,
        topic: &str,
        summary: &str,
        next_step: &str,
        now: DateTime<Utc>,
    ) -> Result<HandoffNote> {
        let from_helper = from_helper.trim();
        let to_helper = to_helper.trim();
        let topic = topic.trim();
        let summary = summary.trim();
        let next_step = next_step.trim();
        if from_helper.is_empty() || to_helper.is_empty() || topic.is_empty() || summary.is_empty() {
            return Err(StashError::InvalidInput(
                "Handoff note needs who sent it, who it is for, a topic, and a short summary."
                    .into(),
            ));
        }
        check_max_chars(from_helper, "handoff sender", MAX_NOTE_FIELD_CHARS)?;
        check_max_chars(to_helper, "handoff recipient", MAX_NOTE_FIELD_CHARS)?;
        check_max_chars(topic, "handoff topic", MAX_NOTE_FIELD_CHARS)?;
        check_max_chars(summary, "handoff summary", MAX_NOTE_FIELD_CHARS)?;
        check_max_chars(next_step, "handoff next step", MAX_NOTE_FIELD_CHARS)?;

        let id = Uuid::new_v4().to_string();
        self.conn.execute(
            "INSERT INTO handoff_notes (id, from_helper, to_helper, topic, summary, next_step, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            params![id, from_helper, to_helper, topic, summary, next_step, now.to_rfc3339()],
        )?;

        Ok(HandoffNote {
            id,
            from_helper: from_helper.to_string(),
            to_helper: to_helper.to_string(),
            topic: topic.to_string(),
            summary: summary.to_string(),
            next_step: next_step.to_string(),
            created_at: now,
            age_text: format_age(now, now),
        })
    }

    pub fn add_handoff_note(
        &self,
        from_helper: &str,
        to_helper: &str,
        topic: &str,
        summary: &str,
        next_step: &str,
    ) -> Result<HandoffNote> {
        self.add_handoff_note_at(from_helper, to_helper, topic, summary, next_step, Utc::now())
    }

    pub fn list_handoff_notes_at(&self, now: DateTime<Utc>) -> Result<Vec<HandoffNote>> {
        let mut stmt = self.conn.prepare(
            "SELECT id, from_helper, to_helper, topic, summary, next_step, created_at
             FROM handoff_notes
             ORDER BY created_at DESC",
        )?;
        let rows = stmt
            .query_map([], |r| {
                let created_raw: String = r.get(6)?;
                let created_at = DateTime::parse_from_rfc3339(&created_raw)
                    .map(|dt| dt.with_timezone(&Utc))
                    .unwrap_or(now);
                Ok(HandoffNote {
                    id: r.get(0)?,
                    from_helper: r.get(1)?,
                    to_helper: r.get(2)?,
                    topic: r.get(3)?,
                    summary: r.get(4)?,
                    next_step: r.get(5)?,
                    created_at,
                    age_text: format_age(created_at, now),
                })
            })?
            .collect::<std::result::Result<Vec<_>, _>>()?;
        Ok(rows)
    }

    pub fn list_handoff_notes(&self) -> Result<Vec<HandoffNote>> {
        self.list_handoff_notes_at(Utc::now())
    }

    pub fn delete_handoff_note(&self, id: &str) -> Result<bool> {
        let deleted = self
            .conn
            .execute("DELETE FROM handoff_notes WHERE id = ?1", params![id])?;
        Ok(deleted > 0)
    }

    // --- Mistakes log ---

    pub fn log_mistake_at(
        &self,
        topic: &str,
        helper: &str,
        what_happened: &str,
        what_to_do_instead: &str,
        now: DateTime<Utc>,
    ) -> Result<MistakeEntry> {
        let topic = topic.trim();
        let helper = helper.trim();
        let what_happened = what_happened.trim();
        let what_to_do_instead = what_to_do_instead.trim();
        if topic.is_empty() || what_happened.is_empty() || what_to_do_instead.is_empty() {
            return Err(StashError::InvalidInput(
                "Please include the topic, what went wrong, and what to do instead.".into(),
            ));
        }
        check_max_chars(topic, "lesson topic", MAX_NOTE_FIELD_CHARS)?;
        check_max_chars(helper, "helper name", MAX_NOTE_FIELD_CHARS)?;
        check_max_chars(what_happened, "what went wrong", MAX_NOTE_FIELD_CHARS)?;
        check_max_chars(what_to_do_instead, "what to do instead", MAX_NOTE_FIELD_CHARS)?;

        let helper_name = if helper.is_empty() { "AI Helper" } else { helper };
        let id = Uuid::new_v4().to_string();
        self.conn.execute(
            "INSERT INTO mistakes (id, topic, helper, what_happened, what_to_do_instead, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            params![
                id,
                topic,
                helper_name,
                what_happened,
                what_to_do_instead,
                now.to_rfc3339()
            ],
        )?;

        Ok(MistakeEntry {
            id,
            topic: topic.to_string(),
            helper: helper_name.to_string(),
            what_happened: what_happened.to_string(),
            what_to_do_instead: what_to_do_instead.to_string(),
            created_at: now,
            age_text: format_age(now, now),
        })
    }

    pub fn log_mistake(
        &self,
        topic: &str,
        helper: &str,
        what_happened: &str,
        what_to_do_instead: &str,
    ) -> Result<MistakeEntry> {
        self.log_mistake_at(topic, helper, what_happened, what_to_do_instead, Utc::now())
    }

    pub fn list_mistakes_at(&self, now: DateTime<Utc>) -> Result<Vec<MistakeEntry>> {
        let mut stmt = self.conn.prepare(
            "SELECT id, topic, helper, what_happened, what_to_do_instead, created_at
             FROM mistakes
             ORDER BY created_at DESC",
        )?;
        let rows = stmt
            .query_map([], |r| {
                let created_raw: String = r.get(5)?;
                let created_at = DateTime::parse_from_rfc3339(&created_raw)
                    .map(|dt| dt.with_timezone(&Utc))
                    .unwrap_or(now);
                Ok(MistakeEntry {
                    id: r.get(0)?,
                    topic: r.get(1)?,
                    helper: r.get(2)?,
                    what_happened: r.get(3)?,
                    what_to_do_instead: r.get(4)?,
                    created_at,
                    age_text: format_age(created_at, now),
                })
            })?
            .collect::<std::result::Result<Vec<_>, _>>()?;
        Ok(rows)
    }

    pub fn list_mistakes(&self) -> Result<Vec<MistakeEntry>> {
        self.list_mistakes_at(Utc::now())
    }

    pub fn delete_mistake(&self, id: &str) -> Result<bool> {
        let deleted = self
            .conn
            .execute("DELETE FROM mistakes WHERE id = ?1", params![id])?;
        Ok(deleted > 0)
    }

    // --- Export & Reset ---

    pub fn export_markdown(&self) -> Result<String> {
        let now = Utc::now();
        let active = self.list_memories_at(MemoryFilter::Active, None, now)?;
        let replaced = self.list_memories_at(MemoryFilter::Replaced, None, now)?;
        let handoffs = self.list_handoff_notes_at(now)?;
        let mistakes = self.list_mistakes_at(now)?;

        let mut out = String::new();
        out.push_str("# My Stash Notebook\n\n");
        out.push_str(&format!(
            "Exported on {}\n\n",
            now.format("%Y-%m-%d %H:%M UTC")
        ));

        out.push_str("## Active Memories\n\n");
        if active.is_empty() {
            out.push_str("_No memories saved yet._\n\n");
        } else {
            for m in active {
                out.push_str(&format!(
                    "- **[{}]** {} _(From: {}, {})_\n",
                    m.plain_label, m.text, m.source, m.age_text
                ));
            }
            out.push('\n');
        }

        if !replaced.is_empty() {
            out.push_str("## Set Aside (Replaced)\n\n");
            for m in replaced {
                out.push_str(&format!(
                    "- ~~{}~~ _(From: {}, replaced by a newer note)_\n",
                    m.text, m.source
                ));
            }
            out.push('\n');
        }

        if !handoffs.is_empty() {
            out.push_str("## Helper Handoff Notes\n\n");
            for h in handoffs {
                out.push_str(&format!(
                    "- **{} -> {} ({})**: {} Next step: {}\n",
                    h.from_helper, h.to_helper, h.topic, h.summary, h.next_step
                ));
            }
            out.push('\n');
        }

        if !mistakes.is_empty() {
            out.push_str("## Mistakes Log (Lessons Learned)\n\n");
            for e in mistakes {
                out.push_str(&format!(
                    "- **{} ({})**: {} — Instead: {}\n",
                    e.topic, e.helper, e.what_happened, e.what_to_do_instead
                ));
            }
            out.push('\n');
        }

        Ok(out)
    }

    pub fn delete_everything(&self) -> Result<()> {
        let tx = rusqlite::Transaction::new_unchecked(
            &self.conn,
            rusqlite::TransactionBehavior::Immediate,
        )?;
        tx.execute_batch(
            "
            DELETE FROM memories;
            DELETE FROM memories_fts;
            DELETE FROM handoff_notes;
            DELETE FROM mistakes;
            DELETE FROM search_savings;
            DELETE FROM ai_rate_log;
            DELETE FROM notes_index;
            DELETE FROM note_sections;
            DELETE FROM note_sections_fts;
            DELETE FROM note_links;
            DELETE FROM notes_forgotten;
            DELETE FROM project_views;
            DELETE FROM helpers;
            DELETE FROM team_messages;
            DELETE FROM team_message_reads;
            DELETE FROM claims;
            DELETE FROM do_nots;
            DELETE FROM fact_check_dismissals;
            DELETE FROM capture_log;
            DELETE FROM skills;
            ",
        )?;
        tx.commit()?;
        self.clear_notes_dir_only()?;
        let left_behind = self.clear_saved_copies();
        // Rewrite the file so deleted text doesn't linger in its unused pages.
        // The search indexes keep deleted words until they are rebuilt.
        let _ = self.conn.execute_batch(
            "INSERT INTO memories_fts(memories_fts) VALUES('rebuild');
             INSERT INTO note_sections_fts(note_sections_fts) VALUES('rebuild');
             VACUUM; PRAGMA wal_checkpoint(TRUNCATE);",
        );
        self.bump_write_gen();
        if !left_behind.is_empty() {
            return Err(StashError::InvalidInput(format!(
                "Your notebook was cleared, but these saved copies are still on this computer because another program is using them: {}. Close your other apps, then click Delete everything again.",
                left_behind.join(", ")
            )));
        }
        Ok(())
    }

    /// The rest of "Delete everything": the user's skills, daily backups, and copies set aside by
    /// an import or a recovery. Only touches names this app creates inside its own folder.
    /// Returns the names of anything that could not be removed.
    fn clear_saved_copies(&self) -> Vec<String> {
        let mut left_behind = Vec::new();
        if self.is_in_memory() {
            return left_behind;
        }
        let children = |dir: &Path| -> Vec<(PathBuf, String, fs::Metadata)> {
            fs::read_dir(dir)
                .into_iter()
                .flatten()
                .flatten()
                .filter_map(|e| {
                    let meta = fs::symlink_metadata(e.path()).ok()?;
                    (!crate::notes::is_symlink_or_reparse(&meta))
                        .then(|| (e.path(), e.file_name().to_string_lossy().into_owned(), meta))
                })
                .collect()
        };
        for (path, name, meta) in children(&self.data_dir) {
            if meta.is_dir() && (name.starts_with(".notes-") || name == crate::skills::SKILLS_DIRNAME) {
                if Self::remove_children_safely(&path).is_err() || fs::remove_dir(&path).is_err() {
                    left_behind.push(name);
                }
            } else if meta.is_file() && name.starts_with("stash-notebook.damaged-") {
                if fs::remove_file(&path).is_err() {
                    left_behind.push(name);
                }
            } else if meta.is_dir() && name == BACKUPS_DIRNAME {
                for (file, name, meta) in children(&path) {
                    if meta.is_file() && (name.starts_with("notebook-") || name.starts_with("pre-rename-backup-")) {
                        if fs::remove_file(&file).is_err() {
                            left_behind.push(name);
                        }
                    }
                }
            }
        }
        left_behind
    }

    // --- Automatic Daily Backup & Corrupt Notebook Recovery ---

    pub fn backups_dir_for(dir: &Path) -> PathBuf {
        dir.join(BACKUPS_DIRNAME)
    }

    /// Creates an atomic daily backup (`backups/notebook-YYYY-MM-DD.db`) using SQLite `VACUUM INTO`
    /// whenever the notebook is on disk, has at least one saved item, and today's snapshot does not exist yet.
    pub fn ensure_daily_backup_at(&self, now: DateTime<Utc>) -> Result<Option<PathBuf>> {
        if self.data_dir == Path::new(":memory:") {
            return Ok(None);
        }
        let backups_dir = Self::backups_dir_for(&self.data_dir);
        fs::create_dir_all(&backups_dir)?;
        let target = backups_dir.join(format!("notebook-{}.db", now.format("%Y-%m-%d")));
        if target.exists() {
            let backup = Connection::open_with_flags(&target, rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY)?;
            let has_snapshot: i64 = backup.query_row("SELECT COUNT(*) FROM sqlite_master WHERE type='table' AND name='backup_note_snapshot'", [], |r| r.get(0))?;
            if has_snapshot > 0 {
                return Ok(Some(target));
            }
        }
        let fallback = Self::memories_only_backup_path(&target);
        // Keep trying for a complete copy during the day, but not on every single save.
        let tried_recently = fs::metadata(&fallback)
            .and_then(|m| m.modified())
            .ok()
            .and_then(|t| t.elapsed().ok())
            .is_some_and(|age| age.as_secs() < 3_600);
        if tried_recently {
            return Ok(Some(fallback));
        }
        let count: i64 = self.conn.query_row(
            "SELECT (SELECT COUNT(*) FROM memories) + (SELECT COUNT(*) FROM handoff_notes) + (SELECT COUNT(*) FROM mistakes)
                  + (SELECT COUNT(*) FROM skills) + (SELECT COUNT(*) FROM do_nots) + (SELECT COUNT(*) FROM claims)
                  + (SELECT COUNT(*) FROM team_messages)", [], |r| r.get(0))?;
        let saved = match self.capture_backup_files() {
            Ok(files) if count == 0 && files.notes.is_empty() => return Ok(None),
            Ok(files) => {
                self.write_backup_to(&target, Some(&files))?;
                let _ = fs::remove_file(&fallback);
                target
            }
            // A note that can't be copied must never stop the memories from being backed up.
            Err(_) => {
                self.write_backup_to(&fallback, None)?;
                fallback
            }
        };
        Self::prune_old_backups(&backups_dir)?;
        Ok(Some(saved))
    }

    /// Forces an up-to-date daily backup snapshot (overwriting today's snapshot if one already exists).
    /// If the long notes can't be copied, the memories are still backed up and the error says so.
    pub fn write_fresh_daily_backup_at(&self, now: DateTime<Utc>) -> Result<Option<PathBuf>> {
        if self.data_dir == Path::new(":memory:") {
            return Ok(None);
        }
        let backups_dir = Self::backups_dir_for(&self.data_dir);
        fs::create_dir_all(&backups_dir)?;
        let target = backups_dir.join(format!("notebook-{}.db", now.format("%Y-%m-%d")));
        match self.capture_backup_files() {
            Ok(files) => {
                self.write_backup_to(&target, Some(&files))?;
                let _ = fs::remove_file(Self::memories_only_backup_path(&target));
            }
            Err(_) => {
                self.write_backup_to(&Self::memories_only_backup_path(&target), None)?;
                Self::prune_old_backups(&backups_dir)?;
                return Err(StashError::InvalidInput("Your memories were backed up, but your long notes could not be copied. Check your Notes folder for linked folders, files another program is using, or very large files, then try again.".into()));
            }
        }
        Self::prune_old_backups(&backups_dir)?;
        Ok(Some(target))
    }

    /// Sorts before a complete backup from the same day, so recovery prefers the complete one.
    fn memories_only_backup_path(target: &Path) -> PathBuf {
        let stem = target.file_stem().and_then(|s| s.to_str()).unwrap_or("notebook");
        target.with_file_name(format!("{stem}-memories-only.db"))
    }

    fn capture_backup_files(&self) -> Result<BackupFiles> {
        Ok(BackupFiles {
            notes: crate::note_archive::capture(&self.notes_dir())?,
            skills: crate::note_archive::capture(&self.skills_dir())?,
        })
    }

    /// A complete backup, or an error and no backup.
    pub(crate) fn write_complete_backup_to(&self, target: &Path) -> Result<()> {
        self.write_backup_to(target, Some(&self.capture_backup_files()?))
    }

    /// Keep the previous healthy snapshot until both SQLite and the file snapshot
    /// have been fully written and closed. No sidecar can go missing independently.
    fn write_backup_to(&self, target: &Path, files: Option<&BackupFiles>) -> Result<()> {
        let pending = target.with_extension(format!("{}.tmp", uuid::Uuid::new_v4()));
        let result: Result<()> = (|| {
            self.conn.execute("VACUUM INTO ?1", params![pending.to_string_lossy().to_string()])?;
            if let Some(files) = files {
                let mut conn = Connection::open(&pending)?;
                crate::note_archive::write_to_backup(&mut conn, files)?;
                conn.close().map_err(|(_,e)| e)?;
            }
            let stem = target.file_stem().and_then(|s| s.to_str()).unwrap_or("notebook");
            // Preserve the date ordering if a crash leaves this fallback behind.
            // The completed canonical .db sorts ahead of its -before-refresh copy.
            let previous = target.with_file_name(format!("{stem}-before-refresh-{}.db", uuid::Uuid::new_v4()));
            let had_previous = target.exists();
            if had_previous { fs::rename(target, &previous)?; }
            if let Err(err) = fs::rename(&pending, target) {
                if had_previous { let _ = fs::rename(&previous, target); }
                return Err(err.into());
            }
            if had_previous { let _ = fs::remove_file(previous); }
            Ok(())
        })();
        if result.is_err() { let _ = fs::remove_file(pending); }
        result
    }

    /// Copies this whole notebook (memories, long notes and skills) into a folder that has no
    /// notebook yet. The database arrives last, so a failed copy never looks like a notebook.
    pub fn copy_to_folder(&self, target_dir: &Path) -> Result<()> {
        let target_db = target_dir.join(DB_FILENAME);
        if target_db.exists() {
            return Err(StashError::InvalidInput("That folder already has a notebook.".into()));
        }
        let files = self.capture_backup_files()?;
        fs::create_dir_all(target_dir)?;
        let (notes, _) = FileMerge::add(&target_dir.join("Notes"), &files.notes)?;
        let (skills, _) = FileMerge::add(&target_dir.join(crate::skills::SKILLS_DIRNAME), &files.skills)?;
        let pending = target_dir.join(format!(".stash-notebook-{}.tmp", uuid::Uuid::new_v4()));
        // VACUUM INTO reads through SQLite, so changes still in the write-ahead log come too.
        let copied: Result<()> = self
            .conn
            .execute("VACUUM INTO ?1", params![pending.to_string_lossy().to_string()])
            .map_err(StashError::from)
            .and_then(|_| Ok(fs::rename(&pending, &target_db)?));
        if copied.is_err() {
            let _ = fs::remove_file(&pending);
        }
        copied?;
        notes.commit();
        skills.commit();
        Ok(())
    }

    fn prune_old_backups(backups_dir: &Path) -> Result<()> {
        // A crash can leave a half-written copy behind. Another window may be writing one now,
        // so only day-old ones go.
        for entry in fs::read_dir(backups_dir)?.flatten() {
            let name = entry.file_name().to_string_lossy().into_owned();
            let stale = entry
                .metadata()
                .and_then(|m| m.modified())
                .ok()
                .and_then(|t| t.elapsed().ok())
                .is_some_and(|age| age.as_secs() > 86_400);
            if stale && name.starts_with("notebook-") && name.contains(".tmp") {
                let _ = fs::remove_file(entry.path());
            }
        }
        let mut files: Vec<PathBuf> = fs::read_dir(backups_dir)?
            .filter_map(|e| e.ok().map(|e| e.path()))
            .filter(|p| {
                p.file_name()
                    .and_then(|n| n.to_str())
                    .map(|n| n.starts_with("notebook-") && n.ends_with(".db"))
                    .unwrap_or(false)
            })
            .collect();
        files.sort();
        // Counted apart, so backups without notes never push out the last ones that have them.
        let (partial, complete): (Vec<_>, Vec<_>) =
            files.into_iter().partition(|p| Self::is_memories_only(p));
        for kind in [partial, complete] {
            let extra = kind.len().saturating_sub(MAX_DAILY_BACKUPS);
            for old in kind.into_iter().take(extra) {
                let _ = fs::remove_file(old);
            }
        }
        Ok(())
    }

    fn is_memories_only(path: &Path) -> bool {
        path.file_stem()
            .and_then(|s| s.to_str())
            .is_some_and(|s| s.contains("-memories-only"))
    }

    /// Lists verified healthy daily backups in `dir/backups`, newest first.
    pub fn list_valid_backups(dir: &Path) -> Vec<(PathBuf, String)> {
        let backups_dir = Self::backups_dir_for(dir);
        let Ok(entries) = fs::read_dir(&backups_dir) else {
            return Vec::new();
        };
        let mut candidates: Vec<PathBuf> = entries
            .filter_map(|e| e.ok().map(|e| e.path()))
            .filter(|p| {
                p.is_file()
                    && p.file_name()
                        .and_then(|n| n.to_str())
                        .map(|n| n.starts_with("notebook-") && n.ends_with(".db"))
                        .unwrap_or(false)
            })
            .collect();
        // Newest YYYY-MM-DD first. Within a day, a memories-only copy is only kept when it is
        // newer than the complete one, so it goes first.
        let day_and_kind = |p: &PathBuf| {
            let name = p.file_name().and_then(|n| n.to_str()).unwrap_or("").to_string();
            (name.chars().take("notebook-YYYY-MM-DD".len()).collect::<String>(), Self::is_memories_only(p), name)
        };
        candidates.sort_by_key(|p| std::cmp::Reverse(day_and_kind(p)));

        let mut valid = Vec::new();
        for path in candidates {
            if Self::is_backup_file_valid(&path) {
                let date_label = path
                    .file_stem()
                    .and_then(|s| s.to_str())
                    .and_then(|s| s.strip_prefix("notebook-"))
                    .unwrap_or("recent backup")
                    .to_string();
                valid.push((path, date_label));
            }
        }
        valid
    }

    fn is_backup_file_valid(path: &Path) -> bool {
        let Ok(meta) = fs::metadata(path) else {
            return false;
        };
        if meta.len() < 100 {
            return false;
        }
        let Ok(conn) = Connection::open(path) else {
            return false;
        };
        let ok_check = conn
            .query_row("PRAGMA quick_check(1);", [], |r| r.get::<_, String>(0))
            .map(|s| s.eq_ignore_ascii_case("ok"))
            .unwrap_or(false);
        let has_memories_table = conn
            .query_row(
                "SELECT COUNT(*) FROM sqlite_master WHERE type='table' AND name='memories'",
                [],
                |r| r.get::<_, i64>(0),
            )
            .map(|c| c > 0)
            .unwrap_or(false);
        ok_check && has_memories_table && crate::note_archive::read_from_backup(&conn).is_ok()
    }

    pub fn healthy_status(dir: &Path) -> NotebookHealth {
        let backups = Self::list_valid_backups(dir);
        let notes_missing = backups.first().is_some_and(|(p, _)| Self::is_memories_only(p));
        let (title, message) = if notes_missing {
            let last = backups
                .iter()
                .find(|(p, _)| !Self::is_memories_only(p))
                .map_or("There is no backup of them yet.".to_string(), |(_, label)| format!("Their last backup is {label}."));
            (
                "Your long notes are not being backed up",
                format!("Your memories are backed up, but your long notes could not be copied. {last} Check your Notes folder for linked folders, files another program is using, or very large files, then click Save backup now."),
            )
        } else {
            ("Your notebook is healthy", "Everything is safe and saved privately on your computer.".to_string())
        };
        NotebookHealth {
            healthy: true,
            problem: NotebookProblemKind::Healthy,
            notes_backup_missing: notes_missing,
            title: title.to_string(),
            message,
            has_backup: !backups.is_empty(),
            latest_backup_label: backups.first().map(|(_, label)| label.clone()),
        }
    }

    pub fn health_from_error(dir: &Path, err: &StashError) -> NotebookHealth {
        let backups = Self::list_valid_backups(dir);
        let has_backup = !backups.is_empty();
        let latest_backup_label = backups.first().map(|(_, label)| label.clone());

        match err.kind_tag() {
            ErrorKindTag::CorruptNotebook => NotebookHealth {
                healthy: false,
                problem: NotebookProblemKind::Corrupt,
                title: "Your notebook file needs a quick repair".to_string(),
                message: if let Some(ref date_label) = latest_backup_label {
                    format!(
                        "Your notebook file looks damaged, so Pip paused before opening it. Good news: Pip saved an automatic daily backup ({date_label}). Click Restore from daily backup to bring your notes right back."
                    )
                } else {
                    "Your notebook file looks damaged and no daily backup is available yet. You can start with a fresh notebook — Stash will keep the damaged file set aside safely.".to_string()
                },
                has_backup,
                notes_backup_missing: false,
                latest_backup_label,
            },
            ErrorKindTag::NotebookLocked => NotebookHealth {
                healthy: false,
                problem: NotebookProblemKind::Locked,
                title: "Your notebook is busy right now".to_string(),
                message: MSG_NOTEBOOK_LOCKED.to_string(),
                has_backup,
                notes_backup_missing: false,
                latest_backup_label,
            },
            ErrorKindTag::DiskFull => NotebookHealth {
                healthy: false,
                problem: NotebookProblemKind::DiskFull,
                title: "Your computer is out of storage space".to_string(),
                message: MSG_DISK_FULL.to_string(),
                has_backup,
                notes_backup_missing: false,
                latest_backup_label,
            },
            _ => NotebookHealth {
                healthy: false,
                problem: NotebookProblemKind::Other,
                title: "Stash could not open your notebook".to_string(),
                message: MSG_GENERIC_STORAGE.to_string(),
                has_backup,
                notes_backup_missing: false,
                latest_backup_label,
            },
        }
    }

    fn quarantine_damaged_files(dir: &Path) -> Result<()> {
        let stamp = Utc::now().format("%Y%m%d-%H%M%S");
        for suffix in ["", "-wal", "-shm"] {
            let src = dir.join(format!("{DB_FILENAME}{suffix}"));
            if src.exists() {
                let dst = dir.join(format!("stash-notebook.damaged-{stamp}.db{suffix}"));
                fs::rename(&src, &dst).or_else(|_| {
                    fs::copy(&src, &dst)?;
                    fs::remove_file(&src)
                })?;
            }
        }
        Ok(())
    }

    /// Restores `stash-notebook.db` from the newest verified automatic daily backup,
    /// keeping the damaged file quarantined aside so nothing is ever lost silently.
    pub fn restore_from_latest_backup(dir: &Path) -> Result<Self> {
        let backups = Self::list_valid_backups(dir);
        let Some((latest_backup, _)) = backups.first() else {
            return Err(StashError::NotFound(
                "No automatic daily backup was found yet.".into(),
            ));
        };
        // The newest backup may hold only memories. Take notes and skills from the newest that has them.
        let mut files = None;
        for (path, _) in &backups {
            let conn = Connection::open_with_flags(path, rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY)?;
            files = crate::note_archive::read_from_backup(&conn)?;
            if files.is_some() {
                break;
            }
        }
        // Only the database is damaged. Long notes and skills on disk are newer than the backup,
        // so they stay; the backup fills in the ones that are missing.
        let restored = match files {
            Some(files) => {
                let aside = dir.join(format!(".notes-previous-{}", uuid::Uuid::new_v4()));
                let forgotten = Self::paths_in_forgotten_bin(dir);
                let notes = FileMerge::recover(&dir.join("Notes"), &aside, &files.notes, &forgotten)?;
                let skills = FileMerge::recover(
                    &dir.join(crate::skills::SKILLS_DIRNAME), &aside, &files.skills, &HashSet::new())?;
                Some((notes, skills))
            }
            None => None,
        };
        Self::quarantine_damaged_files(dir).map_err(|_| StashError::NotebookLocked(
            "Another program is still using your notebook. Close your AI apps (such as Claude Desktop), then try again.".into()))?;
        let db_path = dir.join(DB_FILENAME);
        fs::copy(latest_backup, &db_path)?;
        let notebook = Self::open_in_dir(dir)?;
        notebook.rebuild_notes_index()?;
        // The embedded files belong to the backup, not to the live notebook.
        // Do not retain an invisible second copy after recovery has succeeded.
        notebook.conn.execute_batch(crate::note_archive::DROP_BACKUP_TABLES)?;
        if let Some((notes, skills)) = restored {
            notes.commit();
            skills.commit();
        }
        Ok(notebook)
    }

    /// Notes the user has forgotten since the backup must not come back on their own.
    fn paths_in_forgotten_bin(dir: &Path) -> HashSet<String> {
        let Ok(entries) = fs::read_dir(dir.join("Notes").join(".forgotten")) else {
            return HashSet::new();
        };
        entries
            .flatten()
            .filter(|e| e.path().extension().is_some_and(|x| x == "json"))
            .filter_map(|e| fs::read_to_string(e.path()).ok())
            .filter_map(|raw| serde_json::from_str::<serde_json::Value>(&raw).ok())
            .filter_map(|v| Some(v.get("originalPath")?.as_str()?.to_lowercase()))
            .collect()
    }

    ///Quarantines a damaged notebook file and opens a fresh, clean notebook.
    pub fn start_fresh_after_corruption(dir: &Path) -> Result<Self> {
        Self::quarantine_damaged_files(dir)?;
        Self::open_in_dir(dir)
    }
}
