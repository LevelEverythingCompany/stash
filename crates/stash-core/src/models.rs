use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum TrustLabel {
    Green,
    Yellow,
    Grey,
}

impl TrustLabel {
    pub fn plain_text(self) -> &'static str {
        match self {
            TrustLabel::Green => "I know this",
            TrustLabel::Yellow => "I think this",
            TrustLabel::Grey => "I don't know this yet",
        }
    }

    pub fn as_db_str(self) -> &'static str {
        match self {
            TrustLabel::Green => "green",
            TrustLabel::Yellow => "yellow",
            TrustLabel::Grey => "grey",
        }
    }

    pub fn from_db_str(value: &str) -> Self {
        match value.to_ascii_lowercase().as_str() {
            "green" => TrustLabel::Green,
            "yellow" => TrustLabel::Yellow,
            _ => TrustLabel::Grey,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Confidence {
    High,
    Medium,
    Low,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SearchMode {
    Hybrid,
    Keyword,
}

impl SearchMode {
    pub fn as_str(self) -> &'static str {
        match self {
            SearchMode::Hybrid => "hybrid",
            SearchMode::Keyword => "keyword",
        }
    }

    pub fn parse(value: &str) -> Self {
        match value.to_ascii_lowercase().as_str() {
            "keyword" => SearchMode::Keyword,
            _ => SearchMode::Hybrid,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum TextSize {
    #[serde(rename = "normal")]
    Normal,
    #[serde(rename = "large")]
    Large,
    #[serde(rename = "extra-large")]
    ExtraLarge,
}

impl TextSize {
    pub fn as_str(self) -> &'static str {
        match self {
            TextSize::Normal => "normal",
            TextSize::Large => "large",
            TextSize::ExtraLarge => "extra-large",
        }
    }

    pub fn parse(value: &str) -> Self {
        match value.to_ascii_lowercase().as_str() {
            "large" => TextSize::Large,
            "extra-large" | "extralarge" | "xl" => TextSize::ExtraLarge,
            _ => TextSize::Normal,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Memory {
    pub id: String,
    pub text: String,
    pub source: String,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
    pub confirmed_at: DateTime<Utc>,
    pub stored_label: TrustLabel,
    pub effective_label: TrustLabel,
    pub plain_label: String,
    pub aged_to_yellow: bool,
    pub age_text: String,
    pub replaces_id: Option<String>,
    pub replaced_by_id: Option<String>,
    pub is_replaced: bool,
    pub deleted_at: Option<DateTime<Utc>>,
    pub is_forgotten: bool,
    pub forgotten_days_left: Option<i64>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum PassageKind {
    #[default]
    Memory,
    Note,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Passage {
    pub memory_id: String,
    pub quote: String,
    pub trust_label: TrustLabel,
    pub plain_label: String,
    pub source: String,
    pub age_text: String,
    pub created_at: DateTime<Utc>,
    pub confirmed_at: DateTime<Utc>,
    pub relevance: f32,
    #[serde(default)]
    pub kind: PassageKind,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note_path: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note_title: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub section: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note_trust: Option<String>,
    /// Set for a quote from a private note: "private: keep it between you and the user".
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub privacy_notice: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NotFoundInfo {
    pub trust_label: TrustLabel,
    pub plain_label: String,
    pub missing_topics: Vec<String>,
    pub message: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Disagreement {
    pub summary: String,
    pub memory_a_id: String,
    pub memory_a_quote: String,
    pub memory_a_label: String,
    pub memory_b_id: String,
    pub memory_b_quote: String,
    pub memory_b_label: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SearchSavings {
    pub returned_words: usize,
    pub searched_words: usize,
    pub saved_words: usize,
    pub saved_words_today: usize,
    pub saved_words_all_time: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MistakeEntry {
    pub id: String,
    pub topic: String,
    pub helper: String,
    pub what_happened: String,
    pub what_to_do_instead: String,
    pub created_at: DateTime<Utc>,
    pub age_text: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HandoffNote {
    pub id: String,
    pub from_helper: String,
    pub to_helper: String,
    pub topic: String,
    pub summary: String,
    pub next_step: String,
    pub created_at: DateTime<Utc>,
    pub age_text: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AskResult {
    pub question: String,
    pub passages: Vec<Passage>,
    pub not_found: Option<NotFoundInfo>,
    pub disagreements: Vec<Disagreement>,
    pub warnings: Vec<MistakeEntry>,
    pub confidence: Confidence,
    pub savings: SearchSavings,
    pub search_mode: SearchMode,
    pub suggested_ai_line: Option<String>,
    /// How many notes were left out because they're marked "has secrets" (AI view only).
    #[serde(default)]
    pub hidden_for_privacy: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AppSettings {
    pub ageing_days: i64,
    pub search_mode: SearchMode,
    pub text_size: TextSize,
    pub onboarding_completed: bool,
    pub dismissed_tips: Vec<String>,
    pub data_folder_label: String,
    #[serde(default)]
    pub show_more: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TodaySummary {
    pub remembered_today: Vec<Memory>,
    pub unsure_memories: Vec<Memory>,
    pub replaced_memories: Vec<Memory>,
    pub total_active_memories: usize,
    pub total_green_memories: usize,
    pub total_yellow_memories: usize,
    pub saved_words_today: usize,
    pub saved_words_all_time: usize,
    pub ageing_days: i64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum MemoryFilter {
    Active,
    Green,
    Yellow,
    Replaced,
    Forgotten,
    All,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum NotebookProblemKind {
    Healthy,
    Corrupt,
    Locked,
    DiskFull,
    Other,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NotebookHealth {
    pub healthy: bool,
    pub problem: NotebookProblemKind,
    pub title: String,
    pub message: String,
    pub has_backup: bool,
    /// The newest backup holds memories but not long notes or skills.
    pub notes_backup_missing: bool,
    pub latest_backup_label: Option<String>,
}

pub fn format_age(from: DateTime<Utc>, now: DateTime<Utc>) -> String {
    let seconds = (now - from).num_seconds().max(0);
    let minutes = seconds / 60;
    let hours = minutes / 60;
    let days = hours / 24;

    if days == 0 {
        if hours == 0 {
            if minutes <= 1 {
                "Just now".to_string()
            } else {
                format!("{minutes} minutes ago")
            }
        } else if hours == 1 {
            "1 hour ago".to_string()
        } else {
            format!("{hours} hours ago")
        }
    } else if days == 1 {
        "Yesterday".to_string()
    } else if days < 30 {
        format!("{days} days ago")
    } else if days < 365 {
        let months = (days / 30).max(1);
        if months == 1 {
            "1 month ago".to_string()
        } else {
            format!("{months} months ago")
        }
    } else {
        let years = (days / 365).max(1);
        if years == 1 {
            "1 year ago".to_string()
        } else {
            format!("{years} years ago")
        }
    }
}
