use chrono::Utc;
use serde::{Deserialize, Serialize};

use crate::error::{Result, StashError};
use crate::models::{Memory, MemoryFilter, TrustLabel};
use crate::storage::{Notebook, MAX_MEMORY_CHARS};

pub const IMPORTED_SOURCE_LABEL: &str = "Imported";
pub const MAX_IMPORT_PASTE_CHARS: usize = 50_000;
pub const MAX_IMPORT_PROPOSALS: usize = 200;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProposedMemory {
    pub id: String,
    pub text: String,
    pub already_exists: bool,
    pub matching_existing_text: Option<String>,
    pub default_keep: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportPreview {
    pub proposals: Vec<ProposedMemory>,
    pub duplicate_in_paste_count: usize,
    pub already_in_notebook_count: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportCommitResult {
    pub saved: Vec<Memory>,
    pub skipped_duplicates: usize,
}

const STANDALONE_NOISE_LINES: &[&str] = &[
    "manage memories",
    "saved memories",
    "memories",
    "memory",
    "memory updated",
    "search memories",
    "delete",
    "delete all",
    "clear all",
    "close",
    "done",
    "cancel",
    "back",
    "personalization",
    "settings",
];

const ABBREVIATIONS: &[&str] = &[
    "mr", "mrs", "ms", "mx", "dr", "prof", "st", "ave", "rd", "blvd", "vs", "etc", "e.g", "i.e",
    "jr", "sr", "no", "vol", "approx", "jan", "feb", "mar", "apr", "jun", "jul", "aug", "sep",
    "sept", "oct", "nov", "dec",
];

/// Normalizes a note string for case-, whitespace-, curly-quote-, and trailing-punctuation-insensitive
/// duplicate comparison.
pub fn normalize_memory_key(text: &str) -> String {
    let folded: String = text
        .chars()
        .map(|c| match c {
            '’' | '‘' | '‛' | '`' => '\'',
            '“' | '”' => '"',
            '\u{200B}' | '\u{FEFF}' => ' ',
            _ => c,
        })
        .collect();

    let collapsed = folded
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");

    collapsed
        .trim_matches(|c: char| {
            c.is_whitespace() || matches!(c, '.' | '!' | '?' | ',' | ';' | ':' | '"' | '\'')
        })
        .to_lowercase()
}

fn strip_list_prefix(mut s: &str) -> &str {
    loop {
        let before = s;
        s = s.trim_start();

        // Markdown checkboxes: - [x] , * [ ] , [x]
        for prefix in ["- [x] ", "- [X] ", "- [ ] ", "* [x] ", "* [X] ", "* [ ] ", "[x] ", "[X] ", "[ ] "] {
            if let Some(rest) = s.strip_prefix(prefix) {
                s = rest.trim_start();
            }
        }

        // Common bullet characters
        for bullet in ['•', '◦', '▪', '▸', '►', '–', '—', '-', '*', '+', '>'] {
            if let Some(rest) = s.strip_prefix(bullet) {
                // Avoid stripping a negative number or hyphenated word with no space unless repeated
                if rest.starts_with(char::is_whitespace) || bullet == '•' || bullet == '◦' || bullet == '▪' {
                    s = rest.trim_start();
                }
            }
        }

        // Parenthesized numbers/letters like "(1) " or "(a) "
        if let Some(inner) = s.strip_prefix('(') {
            if let Some(close_idx) = inner.find(')') {
                let token = &inner[..close_idx];
                let after = &inner[close_idx + 1..];
                if !token.is_empty()
                    && token.len() <= 3
                    && token.chars().all(|c| c.is_ascii_alphanumeric())
                    && after.starts_with(char::is_whitespace)
                {
                    s = after.trim_start();
                }
            }
        }

        // Numbered or lettered lists like "1. ", "12) ", "a. ", "b) "
        let alnum_len = s
            .chars()
            .take_while(|c| c.is_ascii_digit())
            .count();
        if alnum_len > 0 && alnum_len <= 4 {
            let rest = &s[alnum_len..];
            if let Some(after_sep) = rest.strip_prefix('.').or_else(|| rest.strip_prefix(')')) {
                if after_sep.starts_with(char::is_whitespace) {
                    s = after_sep.trim_start();
                }
            }
        }

        if s == before {
            break;
        }
    }
    s.trim()
}

fn clean_single_line(raw_line: &str) -> Option<(String, bool)> {
    let trimmed = raw_line
        .trim()
        .trim_matches(|c| matches!(c, '\u{200B}' | '\u{FEFF}'));
    if trimmed.is_empty() {
        return None;
    }

    // Horizontal dividers like --- or *** or ===
    if trimmed.len() >= 3 && trimmed.chars().all(|c| matches!(c, '-' | '*' | '_' | '=')) {
        return None;
    }

    // Markdown headings like "# Saved memories" or "## Personal facts"
    if trimmed.starts_with('#') {
        return None;
    }

    let had_list_marker = strip_list_prefix(trimmed).len() < trimmed.len();
    let mut cleaned = strip_list_prefix(trimmed).to_string();

    // Strip trailing tab/button noise from selecting rows in ChatGPT's Manage Memories dialog
    for suffix in ["\tDelete", "  Delete", " [Delete]"] {
        if cleaned.ends_with(suffix) {
            cleaned.truncate(cleaned.len() - suffix.len());
            cleaned = cleaned.trim().to_string();
        }
    }

    // Strip surrounding matching straight/curly quotes if the whole line was quoted
    if cleaned.len() >= 4
        && ((cleaned.starts_with('"') && cleaned.ends_with('"'))
            || (cleaned.starts_with('“') && cleaned.ends_with('”')))
    {
        let mut chars = cleaned.chars();
        chars.next();
        chars.next_back();
        cleaned = chars.as_str().trim().to_string();
    }

    // Collapse internal runs of spaces/tabs
    cleaned = cleaned.split_whitespace().collect::<Vec<_>>().join(" ");
    if cleaned.is_empty() {
        return None;
    }

    let lower = cleaned.to_lowercase();
    let lower_no_punct = lower.trim_end_matches(|c: char| c.is_ascii_punctuation());
    if STANDALONE_NOISE_LINES.contains(&lower_no_punct) {
        return None;
    }

    // Short section header ending with a colon (e.g. "About me:", "Work notes:") with <= 3 words
    if cleaned.ends_with(':') && cleaned.split_whitespace().count() <= 3 {
        return None;
    }

    // Short standalone relative timestamp lines copied from memory dialogs ("Updated yesterday", "Saved May 12")
    let words: Vec<&str> = lower.split_whitespace().collect();
    if words.len() <= 4
        && matches!(words.first().copied(), Some("updated" | "saved" | "added"))
        && !lower.contains(" i ")
        && !lower.contains("my ")
    {
        return None;
    }

    // Ignore stray 1-character fragments
    if cleaned.chars().filter(|c| c.is_alphanumeric()).count() < 2 {
        return None;
    }

    Some((cleaned, had_list_marker))
}

fn is_abbreviation_ending(prefix: &str) -> bool {
    let last_word = prefix
        .split_whitespace()
        .last()
        .unwrap_or("")
        .trim_matches(|c: char| !c.is_alphanumeric() && c != '.')
        .trim_end_matches('.')
        .to_ascii_lowercase();
    if last_word.is_empty() {
        return false;
    }
    if last_word.len() == 1 && last_word.chars().all(|c| c.is_ascii_alphabetic()) {
        return true;
    }
    ABBREVIATIONS.contains(&last_word.as_str())
}

fn split_sentences(paragraph: &str) -> Vec<String> {
    let mut sentences = Vec::new();
    let chars: Vec<char> = paragraph.chars().collect();
    let mut start = 0usize;
    let mut i = 0usize;

    while i < chars.len() {
        let ch = chars[i];
        let is_end = matches!(ch, '.' | '!' | '?' | ';');
        if is_end {
            // Check if followed by whitespace and then the start of a new sentence
            let mut j = i + 1;
            while j < chars.len() && matches!(chars[j], '"' | '”' | '\'' | '’' | ')') {
                j += 1;
            }
            if j < chars.len() && chars[j].is_whitespace() {
                let mut k = j;
                while k < chars.len() && chars[k].is_whitespace() {
                    k += 1;
                }
                if k < chars.len() {
                    let next_ch = chars[k];
                    let prefix_so_far: String = chars[start..=i].iter().collect();
                    let starts_new_clause = next_ch.is_uppercase() || ch == ';';
                    let blocked_by_abbrev = ch == '.' && is_abbreviation_ending(&prefix_so_far);
                    if starts_new_clause && !blocked_by_abbrev {
                        let piece: String = chars[start..j].iter().collect();
                        let trimmed = piece.trim().trim_end_matches(';').trim();
                        if !trimmed.is_empty() {
                            sentences.push(trimmed.to_string());
                        }
                        start = k;
                        i = k;
                        continue;
                    }
                }
            }
        }
        i += 1;
    }

    if start < chars.len() {
        let tail: String = chars[start..].iter().collect();
        let trimmed = tail.trim();
        if !trimmed.is_empty() {
            sentences.push(trimmed.to_string());
        }
    }

    if sentences.is_empty() {
        vec![paragraph.trim().to_string()]
    } else {
        sentences
    }
}

fn chunk_to_max_chars(text: &str, max_chars: usize) -> Vec<String> {
    if text.chars().count() <= max_chars {
        return vec![text.to_string()];
    }
    let mut out = Vec::new();
    let mut current = String::new();
    for word in text.split_whitespace() {
        let word_len = word.chars().count();
        if word_len > max_chars {
            if !current.is_empty() {
                out.push(current.clone());
                current.clear();
            }
            let mut buf = String::new();
            for ch in word.chars() {
                buf.push(ch);
                if buf.chars().count() == max_chars {
                    out.push(buf.clone());
                    buf.clear();
                }
            }
            if !buf.is_empty() {
                current = buf;
            }
            continue;
        }
        let sep = if current.is_empty() { 0 } else { 1 };
        if current.chars().count() + sep + word_len > max_chars {
            out.push(current.clone());
            current.clear();
        }
        if !current.is_empty() {
            current.push(' ');
        }
        current.push_str(word);
    }
    if !current.is_empty() {
        out.push(current);
    }
    out
}

/// Splits messy pasted text (bullets, numbers, ChatGPT "Manage memories" exports, or freeform
/// paragraphs) into clean candidate memory strings without saving anything.
pub fn split_pasted_memories(raw_text: &str) -> Result<(Vec<String>, usize)> {
    if raw_text.contains('\0') {
        return Err(StashError::InvalidInput(
            "That pasted text contains unreadable characters. Please paste plain text.".into(),
        ));
    }
    if raw_text.chars().count() > MAX_IMPORT_PASTE_CHARS {
        return Err(StashError::InvalidInput(format!(
            "Please paste at most {} characters at a time so you can review your notes comfortably.",
            MAX_IMPORT_PASTE_CHARS
        )));
    }

    let cleaned_lines: Vec<(String, bool)> = raw_text
        .lines()
        .filter_map(clean_single_line)
        .collect();

    if cleaned_lines.is_empty() {
        return Ok((Vec::new(), 0));
    }

    let mut raw_pieces = Vec::new();
    for (line, _had_marker) in cleaned_lines {
        let split = split_sentences(&line);
        if split.len() >= 2 && split.iter().all(|s| s.split_whitespace().count() >= 3) {
            for piece in split {
                raw_pieces.extend(chunk_to_max_chars(&piece, MAX_MEMORY_CHARS));
            }
            continue;
        }
        raw_pieces.extend(chunk_to_max_chars(&line, MAX_MEMORY_CHARS));
    }

    let mut unique = Vec::new();
    let mut seen_keys = std::collections::HashSet::new();
    let mut duplicate_in_paste_count = 0usize;

    for piece in raw_pieces {
        let key = normalize_memory_key(&piece);
        if key.is_empty() {
            continue;
        }
        if !seen_keys.insert(key) {
            duplicate_in_paste_count += 1;
            continue;
        }
        unique.push(piece);
        if unique.len() >= MAX_IMPORT_PROPOSALS {
            break;
        }
    }

    Ok((unique, duplicate_in_paste_count))
}

impl Notebook {
    /// Splits pasted text into proposed memories and flags any that already exist in the notebook.
    /// Writes NOTHING to the database.
    pub fn preview_import(&self, raw_text: &str) -> Result<ImportPreview> {
        let (candidates, duplicate_in_paste_count) = split_pasted_memories(raw_text)?;
        if candidates.is_empty() {
            return Ok(ImportPreview {
                proposals: Vec::new(),
                duplicate_in_paste_count,
                already_in_notebook_count: 0,
            });
        }

        let active = self.list_memories(MemoryFilter::Active, None)?;
        let mut existing_by_key = std::collections::HashMap::with_capacity(active.len());
        for mem in active {
            let key = normalize_memory_key(&mem.text);
            if !key.is_empty() {
                existing_by_key.entry(key).or_insert(mem.text);
            }
        }

        let mut already_in_notebook_count = 0usize;
        let proposals = candidates
            .into_iter()
            .enumerate()
            .map(|(idx, text)| {
                let key = normalize_memory_key(&text);
                let matching = existing_by_key.get(&key).cloned();
                let already_exists = matching.is_some();
                if already_exists {
                    already_in_notebook_count += 1;
                }
                ProposedMemory {
                    id: format!("import-{}", idx + 1),
                    text,
                    already_exists,
                    matching_existing_text: matching,
                    default_keep: !already_exists,
                }
            })
            .collect();

        Ok(ImportPreview {
            proposals,
            duplicate_in_paste_count,
            already_in_notebook_count,
        })
    }

    /// Saves the reviewed, user-approved imported notes into the notebook.
    /// Every imported note is stored as YELLOW ("I think this") with source `"Imported"`
    /// until the user confirms it. Exact duplicates of active notes (or duplicates within the batch)
    /// are skipped cleanly.
    pub fn save_imported_memories(&self, approved_texts: &[String]) -> Result<ImportCommitResult> {
        if approved_texts.len() > MAX_IMPORT_PROPOSALS {
            return Err(StashError::InvalidInput(format!(
                "Please import at most {} notes at a time.",
                MAX_IMPORT_PROPOSALS
            )));
        }

        let active = self.list_memories(MemoryFilter::Active, None)?;
        let mut existing_keys: std::collections::HashSet<String> = active
            .into_iter()
            .map(|m| normalize_memory_key(&m.text))
            .filter(|k| !k.is_empty())
            .collect();

        let now = Utc::now();
        self.with_batch_transaction(|nb| {
            let mut saved = Vec::new();
            let mut skipped_duplicates = 0usize;

            for raw in approved_texts {
                let trimmed = raw.trim();
                if trimmed.is_empty() {
                    continue;
                }
                let key = normalize_memory_key(trimmed);
                if key.is_empty() || !existing_keys.insert(key) {
                    skipped_duplicates += 1;
                    continue;
                }
                let mem = nb.remember_with_label(
                    trimmed,
                    IMPORTED_SOURCE_LABEL,
                    TrustLabel::Yellow,
                    None,
                    now,
                )?;
                saved.push(mem);
            }

            Ok(ImportCommitResult {
                saved,
                skipped_duplicates,
            })
        })
    }
}
