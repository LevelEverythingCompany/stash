use rusqlite::ErrorCode;
use thiserror::Error;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ErrorKindTag {
    InvalidInput,
    NotFound,
    RateLimited,
    NotebookLocked,
    DiskFull,
    CorruptNotebook,
    ClaudeNotInstalled,
    AiConnectionFailed,
    Other,
}

#[derive(Debug, Error)]
pub enum StashError {
    #[error("{}", classify_sqlite_error(.0).1)]
    Database(#[from] rusqlite::Error),

    #[error("{}", classify_io_error(.0).1)]
    Io(#[from] std::io::Error),

    #[error("Stash could not read that saved setting cleanly. Please try again.")]
    Serialization(#[from] serde_json::Error),

    #[error("{0}")]
    InvalidInput(String),

    #[error("{0}")]
    NotFound(String),

    #[error("{0}")]
    RateLimited(String),

    #[error("{0}")]
    NotebookLocked(String),

    #[error("{0}")]
    DiskFull(String),

    #[error("{0}")]
    CorruptNotebook(String),

    #[error("{0}")]
    ClaudeNotInstalled(String),

    #[error("{0}")]
    AiConnectionFailed(String),
}

pub const MSG_NOTEBOOK_LOCKED: &str =
    "Your notebook is busy right now because another program is using it. Please wait a moment or close the other window, then try again.";

pub const MSG_DISK_FULL: &str =
    "Your computer is out of storage space, so Stash could not save that change. Free up a little space on your drive and try again.";

pub const MSG_CORRUPT_NOTEBOOK: &str =
    "Your notebook file looks damaged and could not be opened. You can restore your notes from Pip's automatic daily backup.";

pub const MSG_CLAUDE_NOT_INSTALLED: &str =
    "Claude Desktop does not appear to be installed on this computer yet. Install and open Claude Desktop once first, then click Connect to Claude.";

pub const MSG_AI_START_FAILED: &str =
    "The AI connection could not start right now. Please reopen Stash (or reinstall if a file went missing) and try again.";

pub const MSG_GENERIC_STORAGE: &str =
    "Stash ran into a hiccup reading or saving your notebook. Please try again in a moment.";

pub fn classify_sqlite_error(err: &rusqlite::Error) -> (ErrorKindTag, &'static str) {
    if let Some(code) = err.sqlite_error_code() {
        match code {
            ErrorCode::DatabaseBusy | ErrorCode::DatabaseLocked => {
                return (ErrorKindTag::NotebookLocked, MSG_NOTEBOOK_LOCKED);
            }
            ErrorCode::DiskFull => {
                return (ErrorKindTag::DiskFull, MSG_DISK_FULL);
            }
            ErrorCode::DatabaseCorrupt | ErrorCode::NotADatabase => {
                return (ErrorKindTag::CorruptNotebook, MSG_CORRUPT_NOTEBOOK);
            }
            _ => {}
        }
    }
    let lower = err.to_string().to_ascii_lowercase();
    if lower.contains("locked") || lower.contains("busy") {
        (ErrorKindTag::NotebookLocked, MSG_NOTEBOOK_LOCKED)
    } else if lower.contains("disk") && lower.contains("full") || lower.contains("no space") {
        (ErrorKindTag::DiskFull, MSG_DISK_FULL)
    } else if lower.contains("not a database")
        || lower.contains("corrupt")
        || lower.contains("malformed")
    {
        (ErrorKindTag::CorruptNotebook, MSG_CORRUPT_NOTEBOOK)
    } else {
        (ErrorKindTag::Other, MSG_GENERIC_STORAGE)
    }
}

pub fn classify_io_error(err: &std::io::Error) -> (ErrorKindTag, &'static str) {
    // Windows ERROR_DISK_FULL = 112, ERROR_HANDLE_DISK_FULL = 39; POSIX ENOSPC = 28
    // Windows ERROR_SHARING_VIOLATION = 32, ERROR_LOCK_VIOLATION = 33
    if let Some(os_code) = err.raw_os_error() {
        match os_code {
            112 | 39 | 28 => return (ErrorKindTag::DiskFull, MSG_DISK_FULL),
            32 | 33 => return (ErrorKindTag::NotebookLocked, MSG_NOTEBOOK_LOCKED),
            _ => {}
        }
    }
    let lower = err.to_string().to_ascii_lowercase();
    if lower.contains("no space") || lower.contains("disk full") || lower.contains("storage full") {
        (ErrorKindTag::DiskFull, MSG_DISK_FULL)
    } else if lower.contains("used by another process") || lower.contains("locked") {
        (ErrorKindTag::NotebookLocked, MSG_NOTEBOOK_LOCKED)
    } else {
        (ErrorKindTag::Other, MSG_GENERIC_STORAGE)
    }
}

impl StashError {
    pub fn kind_tag(&self) -> ErrorKindTag {
        match self {
            StashError::Database(e) => classify_sqlite_error(e).0,
            StashError::Io(e) => classify_io_error(e).0,
            StashError::Serialization(_) => ErrorKindTag::Other,
            StashError::InvalidInput(_) => ErrorKindTag::InvalidInput,
            StashError::NotFound(_) => ErrorKindTag::NotFound,
            StashError::RateLimited(_) => ErrorKindTag::RateLimited,
            StashError::NotebookLocked(_) => ErrorKindTag::NotebookLocked,
            StashError::DiskFull(_) => ErrorKindTag::DiskFull,
            StashError::CorruptNotebook(_) => ErrorKindTag::CorruptNotebook,
            StashError::ClaudeNotInstalled(_) => ErrorKindTag::ClaudeNotInstalled,
            StashError::AiConnectionFailed(_) => ErrorKindTag::AiConnectionFailed,
        }
    }

    /// Always returns a calm, plain-English message with zero error codes and zero file paths.
    pub fn friendly_message(&self) -> String {
        sanitize_plain_message(&self.to_string())
    }
}

/// Strips accidental file paths or technical error codes if any ever slip into a message.
pub fn sanitize_plain_message(msg: &str) -> String {
    let lower = msg.to_ascii_lowercase();
    if lower.contains("c:\\")
        || lower.contains("/users/")
        || lower.contains("/home/")
        || lower.contains("sqlite_")
        || lower.contains("os error ")
        || lower.contains("error code")
    {
        if lower.contains("locked") || lower.contains("busy") || lower.contains("another process") {
            return MSG_NOTEBOOK_LOCKED.to_string();
        }
        if lower.contains("space") || lower.contains("disk full") {
            return MSG_DISK_FULL.to_string();
        }
        if lower.contains("corrupt") || lower.contains("not a database") || lower.contains("malformed") {
            return MSG_CORRUPT_NOTEBOOK.to_string();
        }
        return MSG_GENERIC_STORAGE.to_string();
    }
    msg.to_string()
}

pub type Result<T> = std::result::Result<T, StashError>;
