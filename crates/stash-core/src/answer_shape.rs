//! Round 8: what kind of answer a question wants, and how to keep each quoted passage short.
//!
//! The first head-to-head against the original Stash librarian showed this app returning
//! whole note sections (about four times as many words), padding answers with weak passages,
//! not preferring the newest note for "now" questions, and missing "what is X?" definitions
//! and size answers. These helpers hold the general rules; `librarian.rs` applies them.

use crate::embedding::{simple_stem, tokenize};

/// Longest excerpt kept from one note section, in words. Shorter sections are kept whole.
pub(crate) const EXCERPT_MAX_WORDS: usize = 70;

/// Everyday verbs and words that say nothing about the topic. An unmatched one never makes an
/// answer "related only", and one that appears in no note never makes it "I don't know".
pub(crate) const EVERYDAY_WORDS: &[&str] = &[
    "look", "looked", "looking", "see", "saw", "seen", "check", "checked", "keep", "kept",
    "find", "found", "happen", "happened", "come", "came", "go", "went", "gone", "do", "did",
    "done", "sort", "sorted", "deal", "handle", "handled", "someone", "somebody", "something",
    "anyone", "anything", "last", "first", "next", "ever", "still", "again", "really", "actually",
    "end", "ended", "ending", "up", "right", "exactly", "remind", "remember", "tell", "said",
    "say", "thing", "things", "stuff", "bit", "lot",
];

const NOW_WORDS: &[&str] = &["now", "currently", "current", "latest", "newest", "nowadays"];
const NOW_PHRASES: &[&str] = &["at the moment", "these days", "right now", "as of today", "at present"];

const SIZE_WORDS: &[&str] = &[
    "big", "bigger", "large", "small", "wide", "width", "tall", "height", "high", "deep", "depth",
    "size", "area", "length", "measure", "measures", "measurement", "measurements", "dimensions",
];

/// Unit words that follow a number in a measurement ("125 square metres", "1.8 m", "6000 px").
const UNIT_WORDS: &[&str] = &[
    "m", "cm", "mm", "km", "metre", "metres", "meter", "meters", "ft", "feet", "foot", "inch",
    "inches", "in", "sq", "square", "acre", "acres", "hectare", "hectares", "px", "pixels",
    "yd", "yards", "miles", "sqm", "sqft",
];

#[derive(Debug, Clone, Default)]
pub(crate) struct QuestionShape {
    /// "now", "currently", "latest", "at the moment": the newest note on the topic wins.
    pub is_now: bool,
    /// "What is X?": the sentence that says what X is should come first.
    pub definition_subject: Option<String>,
    /// "How big / wide / tall ...": a passage with a measurement is the answer.
    pub is_size: bool,
}

/// The question without its "now" words ("now", "currently", "right now", ...), for searching.
/// Falls back to the whole question if nothing else is left.
pub(crate) fn without_now_words(question: &str) -> String {
    let mut lower = question.to_lowercase();
    for p in NOW_PHRASES {
        lower = lower.replace(p, " ");
    }
    let kept: Vec<&str> = lower
        .split_whitespace()
        .filter(|w| {
            let bare = w.trim_matches(|c: char| !c.is_alphanumeric());
            !NOW_WORDS.contains(&bare)
        })
        .collect();
    if kept.iter().any(|w| w.chars().any(char::is_alphanumeric)) {
        kept.join(" ")
    } else {
        question.to_string()
    }
}

pub(crate) fn question_shape(question: &str) -> QuestionShape {
    let lower = question.to_lowercase().replace(['\u{2019}', '\u{2018}'], "'");
    let words = tokenize(&lower);
    let is_now = words.iter().any(|w| NOW_WORDS.contains(&w.as_str()))
        || NOW_PHRASES.iter().any(|p| lower.contains(p));
    let is_size = words.iter().any(|w| SIZE_WORDS.contains(&w.as_str()));

    // "What is X now?" defines X: the now-words are not part of the subject.
    let without_now = if is_now { without_now_words(&lower) } else { lower.clone() };
    let trimmed = without_now.trim().trim_end_matches(['?', '.', '!']).trim();
    let definition_subject = ["what is ", "what's ", "what are ", "who is ", "who's "]
        .iter()
        .find_map(|lead| trimmed.strip_prefix(lead))
        .map(|rest| {
            rest.trim_start_matches("the ")
                .trim_start_matches("a ")
                .trim_start_matches("an ")
                .trim()
                .to_string()
        })
        // Only short "what is X" questions: "what is the Pebble settings file called" asks for
        // a detail, not a definition.
        .filter(|subject| {
            let n = subject.split_whitespace().count();
            (1..=4).contains(&n) && !subject.ends_with(" called") && !subject.contains(" for ")
        });

    QuestionShape {
        is_now,
        definition_subject,
        is_size,
    }
}

/// True when the text holds a number followed by a unit ("125 square metres", "1.8 m").
pub(crate) fn has_measurement(text: &str) -> bool {
    let lower = text.to_lowercase();
    let tokens: Vec<&str> = lower
        .split(|c: char| c.is_whitespace() || c == ',' || c == '(' || c == ')')
        .filter(|t| !t.is_empty())
        .collect();
    for (i, tok) in tokens.iter().enumerate() {
        let digits_end = tok
            .char_indices()
            .find(|(_, c)| !(c.is_ascii_digit() || *c == '.' || *c == ','))
            .map(|(i, _)| i)
            .unwrap_or(tok.len());
        if digits_end == 0 || !tok.as_bytes()[0].is_ascii_digit() {
            continue;
        }
        let glued = tok[digits_end..].trim_matches(|c: char| !c.is_alphanumeric());
        if !glued.is_empty() && UNIT_WORDS.contains(&glued) {
            return true;
        }
        if let Some(next) = tokens.get(i + 1) {
            let next = next.trim_matches(|c: char| !c.is_alphanumeric());
            if UNIT_WORDS.contains(&next) {
                return true;
            }
        }
    }
    false
}

/// True when the text defines the subject: "Harbour Lights is a weekend photo walk club".
pub(crate) fn defines_subject(text: &str, subject: &str) -> bool {
    let lower = text.to_lowercase();
    ["is a ", "is an ", "is the ", "are a ", "are the ", "was a ", "is our ", "is my "]
        .iter()
        .any(|verb| lower.contains(&format!("{subject} {verb}")))
}

/// A score bonus for passages that fit the shape of the question.
pub(crate) fn shape_bonus(shape: &QuestionShape, text: &str) -> f32 {
    let mut bonus = 0.0;
    if shape.is_size && has_measurement(text) {
        bonus += 0.12;
    }
    if let Some(subject) = &shape.definition_subject {
        if defines_subject(text, subject) {
            bonus += 0.25;
        }
    }
    bonus
}

/// One sentence or line of a section, as byte offsets into it.
struct Unit {
    start: usize,
    end: usize,
    words: usize,
    score: f32,
}

fn split_units(text: &str) -> Vec<(usize, usize)> {
    let mut units = Vec::new();
    let bytes = text.as_bytes();
    let mut start = 0;
    let mut i = 0;
    while i < bytes.len() {
        let b = bytes[i];
        let is_line_end = b == b'\n';
        let is_sentence_end = matches!(b, b'.' | b'!' | b'?')
            && bytes.get(i + 1).is_none_or(|n| n.is_ascii_whitespace())
            // "1.8 m" and "v0.6.3" are not sentence ends; neither is "e.g." mid-sentence.
            && !(i > 0 && bytes[i - 1].is_ascii_digit() && bytes.get(i + 1).is_some_and(|n| n.is_ascii_digit()));
        if is_line_end || is_sentence_end {
            let end = if is_line_end { i } else { i + 1 };
            if text[start..end].trim().is_empty() {
                start = i + 1;
            } else {
                units.push((start, end));
                start = i + 1;
            }
        }
        i += 1;
    }
    if start < text.len() && !text[start..].trim().is_empty() {
        units.push((start, text.len()));
    }
    units
}

/// Keeps the sentences of a section that answer the question, word for word, so an AI reads
/// the answer and not the whole section. Cut text is marked with "…". Sections of up to
/// `EXCERPT_MAX_WORDS` words are returned whole.
pub(crate) fn excerpt_for_question(
    text: &str,
    query_stems: &[String],
    shape: &QuestionShape,
    matches: impl Fn(&str, &str) -> bool,
) -> String {
    let total_words = crate::embedding::word_count(text);
    if total_words <= EXCERPT_MAX_WORDS {
        return text.to_string();
    }
    let units: Vec<Unit> = split_units(text)
        .into_iter()
        .map(|(start, end)| {
            let piece = &text[start..end];
            let piece_stems: Vec<String> = tokenize(piece).iter().map(|w| simple_stem(w)).collect();
            let mut matched = 0.0f32;
            for qs in query_stems {
                if piece_stems.iter().any(|ps| ps == qs || matches(ps, qs)) {
                    matched += 1.0;
                }
            }
            let mut score = matched;
            if matched > 0.0 && piece.chars().any(|c| c.is_ascii_digit()) {
                score += 0.5;
            }
            if shape.is_size && has_measurement(piece) {
                score += 1.5;
            }
            if let Some(subject) = &shape.definition_subject {
                if defines_subject(piece, subject) {
                    score += 2.0;
                }
            }
            Unit {
                start,
                end,
                words: crate::embedding::word_count(piece),
                score,
            }
        })
        .collect();
    if units.is_empty() {
        return text.to_string();
    }

    // Best sentence first, then the next best ones while they still match and fit.
    let mut order: Vec<usize> = (0..units.len()).collect();
    order.sort_by(|&a, &b| units[b].score.total_cmp(&units[a].score).then(a.cmp(&b)));
    let best = order[0];
    if units[best].score <= 0.0 {
        // Nothing matches word for word (a meaning-only hit): keep the opening sentences.
        let mut kept = Vec::new();
        let mut used = 0;
        for (i, u) in units.iter().enumerate() {
            if !kept.is_empty() && used + u.words > EXCERPT_MAX_WORDS {
                break;
            }
            used += u.words;
            kept.push(i);
        }
        return join_units(text, &units, &kept);
    }
    let top = units[best].score;
    let mut kept = vec![best];
    let mut used = units[best].words;
    for &i in order.iter().skip(1) {
        if units[i].score < top * 0.5 || units[i].score <= 0.0 {
            break;
        }
        if used + units[i].words > EXCERPT_MAX_WORDS {
            continue;
        }
        used += units[i].words;
        kept.push(i);
    }
    // A very short best sentence (a heading-like line) reads better with the line after it.
    if used < 12 && best + 1 < units.len() && !kept.contains(&(best + 1)) {
        kept.push(best + 1);
    }
    kept.sort_unstable();
    join_units(text, &units, &kept)
}

fn join_units(text: &str, units: &[Unit], kept: &[usize]) -> String {
    let mut out = String::new();
    let mut prev: Option<usize> = None;
    for &i in kept {
        let u = &units[i];
        match prev {
            None => {
                if u.start > 0 && !text[..u.start].trim().is_empty() {
                    out.push_str("… ");
                }
            }
            Some(p) if p + 1 != i => out.push_str(" … "),
            Some(_) => out.push(' '),
        }
        out.push_str(text[u.start..u.end].trim());
        prev = Some(i);
    }
    if let Some(p) = prev {
        if !text[units[p].end..].trim().is_empty() {
            out.push_str(" …");
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn eq(a: &str, b: &str) -> bool {
        a == b
    }

    #[test]
    fn shapes() {
        assert!(question_shape("Which version is installed now?").is_now);
        assert!(question_shape("Where is the router at the moment?").is_now);
        assert!(!question_shape("Which versions have been installed?").is_now);
        assert_eq!(
            question_shape("What is Harbour Lights?").definition_subject.as_deref(),
            Some("harbour lights")
        );
        assert!(question_shape("What is the Pebble settings file called?").definition_subject.is_none());
        assert!(question_shape("How big is the plot?").is_size);
        assert!(!question_shape("How long does it take?").is_size);
    }

    #[test]
    fn now_words_leave_the_search() {
        assert_eq!(without_now_words("What is Kite now?"), "what is kite");
        assert_eq!(without_now_words("Which build is installed right now?"), "which build is installed ?");
        assert_eq!(without_now_words("Now?"), "Now?");
        assert_eq!(
            question_shape("What is Kite now?").definition_subject.as_deref(),
            Some("kite")
        );
    }

    #[test]
    fn measurements() {
        assert!(has_measurement("The plot measures 125 square metres."));
        assert!(has_measurement("Kept at 1.8 m tall"));
        assert!(has_measurement("A 6000px strip"));
        assert!(has_measurement("It is 210 cm wide"));
        assert!(!has_measurement("Version 2.6.1 was installed in 2026."));
    }

    #[test]
    fn excerpt_keeps_the_answering_sentence_word_for_word() {
        let filler = "Pack the usual clothes and chargers for the week. ".repeat(10);
        let text = format!(
            "{filler}The passport goes in the zipped front pocket of the grey backpack. {filler}"
        );
        let stems: Vec<String> = ["passport", "pocket"].iter().map(|w| simple_stem(w)).collect();
        let out = excerpt_for_question(&text, &stems, &QuestionShape::default(), eq);
        assert!(out.contains("The passport goes in the zipped front pocket of the grey backpack."));
        assert!(out.starts_with("… ") && out.ends_with(" …"), "{out}");
        assert!(crate::embedding::word_count(&out) <= EXCERPT_MAX_WORDS + 2);
    }

    #[test]
    fn short_sections_stay_whole() {
        let text = "Keep it between 1 and 1.5 bar.";
        let out = excerpt_for_question(text, &["bar".into()], &QuestionShape::default(), eq);
        assert_eq!(out, text);
    }
}
