use std::collections::{HashMap, HashSet};

use chrono::{DateTime, Utc};
use rusqlite::params;

use crate::embedding::{
    compute_embedding, content_terms, simple_stem, word_count, EMBEDDING_DIM,
};
use crate::error::Result;
use crate::models::{
    format_age, AskResult, Confidence, Disagreement, MistakeEntry, NotFoundInfo, Passage,
    PassageKind, SearchMode, SearchSavings, TrustLabel,
};
use crate::notes::{effective_note_trust, is_ai_added_heading, NotePrivacy, NoteTrust, PRIVATE_NOTE_NOTICE};
use crate::storage::{check_max_chars, parse_rfc3339_fast, Notebook, MAX_QUESTION_CHARS};

pub const DEFAULT_ASK_WORD_BUDGET: usize = 800;
pub const MIN_ASK_WORD_BUDGET: usize = 60;
pub const MAX_ASK_WORD_BUDGET: usize = 2_400;

const MAX_PASSAGES: usize = 6;
const MAX_PASSAGES_WITH_CUSTOM_BUDGET: usize = 10;
const MAX_SECTIONS_PER_NOTE_WHEN_DIVERSE: usize = 2;
/// A passage after the first must score at least this share of the best one (was 0.42, and the
/// top three always went in, which padded answers with weak matches).
const VIABLE_RATIO: f32 = 0.6;
/// The "no note uses this word" rule needs a notebook big enough that everyday words appear
/// somewhere; in a small one, most words are absent and the rule would say "I don't know" wrongly.
const ABSENT_WORD_MIN_ITEMS: usize = 150;
/// A passage below `VIABLE_RATIO` but at least this share of the best still goes in when it
/// covers a word of the question that no passage picked so far covers.
const NEW_PART_RATIO: f32 = 0.3;
/// For "now" questions, notes scoring at least this share of the best are on the same topic.
const NOW_STRONG_RATIO: f32 = 0.7;
/// An older note gives way only to a newer one scoring at least this share of its own score.
const NOW_SUPERSEDE_RATIO: f32 = 0.95;
/// The newest note scoring at least this share of the best leads a "now" answer.
const NOW_LEAD_RATIO: f32 = 0.9;
/// Two passages share this much of their own wording (beyond the question's words) when they
/// state the same fact.
const NOW_SAME_FACT_OVERLAP: f32 = 0.3;

/// How much two word sets share: shared words over the smaller set (0 when either is empty).
fn word_overlap(a: &HashSet<String>, b: &HashSet<String>) -> f32 {
    let smaller = a.len().min(b.len());
    if smaller == 0 {
        return 0.0;
    }
    a.intersection(b).count() as f32 / smaller as f32
}

const NEGATION_WORDS: &[&str] = &[
    "no", "not", "never", "dont", "don't", "doesnt", "doesn't", "didnt", "didn't", "dislike",
    "dislikes", "hate", "hates", "avoid", "avoids", "allergic", "stopped", "quit", "cannot",
    "can't", "wont", "won't", "without", "skip", "skips",
];

const POSITIVE_WORDS: &[&str] = &[
    "like", "likes", "love", "loves", "prefer", "prefers", "enjoy", "enjoys", "favorite",
    "always", "wants", "want", "uses", "use", "grow", "grows", "drink", "drinks",
];

const ANSWER_SLOT_WORDS: &[&str] = &[
    "name", "names", "named", "called", "date", "day", "time", "favorite", "favourite", "kind",
    "type", "much", "many", "long", "often", "usually", "city", "place", "location", "info",
    "information", "detail", "details", "use", "uses", "using", "like", "likes", "prefer",
    "prefers", "want", "wants", "need", "needs", "heading", "out", "going", "morning",
    "afternoon", "evening", "tonight", "write", "written", "phrased", "formatted", "project",
    "projects", "note", "notes", "folder", "folders", "provider", "provide", "provides", "company",
    "supplier", "brand", "pick", "picked", "picks", "choose", "chose", "chosen", "select",
    "selected", "level", "levels", "limit", "limits", "far", "sit", "sits",
];

const WEAK_SINGLE_MATCH_STEMS: &[&str] = &[
    "new", "good", "bad", "big", "small", "first", "last", "next", "other", "same", "today",
    "tomorrow", "yesterday", "now", "make", "made", "take", "took", "give", "gave", "put", "set",
    "form", "thing", "way",
];

const SYNONYM_GROUPS: &[&[&str]] = &[
    &["glass", "glasse", "eyeglass", "eyeglasse", "spectacl", "spectacle"],
    &["expir", "expire", "expiration", "renew"],
    &["cancel", "quit", "terminat", "terminate"],
    &["land", "arriv", "arrive"],
    &["cost", "price", "fee", "charg", "charge", "paid"],
    &["buy", "bought", "purchas", "purchase"],
    &["phone", "telephon", "telephone", "mobil", "mobile", "cell"],
    &["fridg", "fridge", "refrigerator"],
    &["bike", "bicycl", "bicycle"],
    &["flat", "apart", "apartment"],
    &["chemist", "pharmac", "pharmacy", "pharmacist", "drugstor", "drugstore"],
    &["parcel", "packag", "package"],
    &["trash", "rubbish", "garbag", "garbage"],
    &["autumn", "fall"],
    &["holiday", "vacat", "vacation"],
    &["book", "novel"],
    &["pick", "choos", "choose", "chose", "chosen", "select"],
    &["firewood", "hardwood", "softwood", "log", "wood"],
    &["tempo", "bpm", "metronom", "metronome"],
];

const COLOUR_EVIDENCE_WORDS: &[&str] = &[
    "color", "colour", "paint", "painted", "shade", "hue", "tint", "dye", "dyed", "finish",
    "matte", "gloss", "satin", "eggshell", "red", "blue", "navy", "indigo", "cobalt", "cyan",
    "teal", "turquoise", "green", "sage", "olive", "emerald", "mint", "lime", "yellow", "gold",
    "golden", "amber", "mustard", "ochre", "orange", "coral", "peach", "terracotta", "purple",
    "violet", "lavender", "lilac", "plum", "magenta", "burgundy", "maroon", "crimson", "scarlet",
    "pink", "rose", "blush", "brown", "tan", "taupe", "beige", "khaki", "bronze", "copper",
    "brass", "mahogany", "walnut", "chestnut", "cream", "ivory", "linen", "ecru", "oatmeal",
    "white", "black", "ebony", "charcoal", "slate", "grey", "gray", "silver", "chrome", "blonde",
    "ginger", "auburn", "tabby", "calico", "tortoiseshell", "brindle",
];

const SIZE_EVIDENCE_WORDS: &[&str] = &[
    "size", "sized", "width", "wide", "narrow", "length", "height", "tall", "deep", "depth",
    "dimension", "dimensions", "small", "medium", "large", "xs", "xl", "xxl", "king", "queen",
    "twin", "single", "double", "ft", "feet", "foot", "inch", "inches", "cm", "mm", "meter",
    "metre", "meters", "metres", "sqm", "sqft", "gallon", "liter", "litre", "kg", "lb", "lbs",
    "oz",
];

const ADDRESS_EVIDENCE_WORDS: &[&str] = &[
    "address", "postcode", "zipcode", "zip", "street", "road", "lane", "avenue", "ave", "drive",
    "way", "close", "square", "place", "row", "court", "terrace", "boulevard", "blvd", "crescent",
    "mews", "park", "hill", "quay", "wharf", "building", "floor", "suite", "apt", "flat",
];

const AGE_UNIT_WORDS: &[&str] = &[
    "year", "years", "yr", "yrs", "month", "months", "week", "weeks",
];

const MONTH_WORDS: &[&str] = &[
    "january", "february", "march", "april", "may", "june", "july", "august", "september",
    "october", "november", "december", "jan", "feb", "mar", "apr", "jun", "jul", "aug", "sep",
    "sept", "oct", "nov", "dec",
];

const TEMP_EVIDENCE_WORDS: &[&str] = &[
    "temperature", "temp", "thermostat", "degree", "degrees", "celsius", "fahrenheit", "kelvin",
    "frost", "boil", "simmer", "oven",
];

const COST_EVIDENCE_WORDS: &[&str] = &[
    "cost", "costs", "price", "priced", "fee", "fees", "charge", "paid", "pay", "free", "budget",
    "dollar", "dollars", "pound", "pounds", "euro", "euros", "pence", "cent", "cents", "usd",
    "gbp", "eur",
];

const SPEED_EVIDENCE_WORDS: &[&str] = &[
    "speed", "mbps", "gbps", "kbps", "mph", "kmh", "kph", "knots", "rpm",
];

const RATE_EVIDENCE_WORDS: &[&str] = &[
    "rate", "khz", "hz", "mhz", "ghz", "bpm", "fps", "mbps", "kbps", "percent",
];

/// Checks whether `query_token` asks for a concrete property (colour, size, age, birthday,
/// phone, number, address, temperature, cost/price) and whether `raw_text` actually contains
/// value/evidence for that property. Returns `None` for non-property words.
fn asked_property_fulfilled(
    query_token: &str,
    raw_text: &str,
    text_words: &HashSet<String>,
    text_stems: &HashSet<String>,
) -> Option<bool> {
    let q_stem = simple_stem(query_token);
    let direct_hit = text_stems.contains(&q_stem)
        || text_stems.iter().any(|ts| stems_match(ts, &q_stem));
    let digit_count = raw_text.chars().filter(|c| c.is_ascii_digit()).count();
    let has_any_word = |list: &[&str]| list.iter().any(|w| text_words.contains(*w));

    match query_token {
        "color" | "colour" | "colors" | "colours" => {
            Some(direct_hit || has_any_word(COLOUR_EVIDENCE_WORDS))
        }
        "size" | "sizes" | "dimension" | "dimensions" => {
            Some(direct_hit || digit_count > 0 || has_any_word(SIZE_EVIDENCE_WORDS))
        }
        "age" | "old" => Some(
            text_words.contains("age")
                || text_words.contains("aged")
                || text_words.contains("old")
                || text_words.contains("born")
                || (digit_count > 0 && has_any_word(AGE_UNIT_WORDS)),
        ),
        "birthday" | "birthdays" => Some(
            direct_hit
                || text_words.contains("born")
                || text_words.contains("dob")
                || (digit_count > 0 && has_any_word(MONTH_WORDS)),
        ),
        "phone" | "telephone" | "mobile" | "cell" => Some(
            direct_hit
                || text_words.contains("call")
                || text_words.contains("ext")
                || digit_count >= 4,
        ),
        "number" | "numbers" => Some(
            direct_hit
                || text_words.contains("pin")
                || text_words.contains("code")
                || text_words.contains("ext")
                || digit_count > 0,
        ),
        "address" | "addresses" | "postcode" | "zipcode" => {
            Some(direct_hit || has_any_word(ADDRESS_EVIDENCE_WORDS))
        }
        "temperature" | "temp" => Some(
            direct_hit
                || has_any_word(TEMP_EVIDENCE_WORDS)
                || raw_text.contains("°C")
                || raw_text.contains("°F")
                || raw_text.contains("°"),
        ),
        "cost" | "costs" | "price" | "prices" | "fee" | "fees" => Some(
            direct_hit
                || has_any_word(COST_EVIDENCE_WORDS)
                || raw_text.chars().any(|c| matches!(c, '£' | '$' | '€' | '¥')),
        ),
        "speed" | "speeds" => Some(direct_hit || (digit_count > 0 && has_any_word(SPEED_EVIDENCE_WORDS))),
        "rate" | "rates" | "sample" => {
            Some(direct_hit || (digit_count > 0 && has_any_word(RATE_EVIDENCE_WORDS)))
        }
        _ => None,
    }
}

const DAYS_OF_WEEK: &[&str] = &[
    "monday", "tuesday", "wednesday", "thursday", "friday", "saturday", "sunday",
];

const SAFETY_MEMORY_MARKERS: &[&str] = &[
    "allerg",
    "epipen",
    "anaphylax",
    "celiac",
    "gluten-free",
    "intoleran",
    "warfarin",
    "blood-thinn",
    "blood-pressure",
    "lisinopril",
    "medication",
    "medicine",
    "antibiotic",
    "penicillin",
    "amoxicillin",
    "ibuprofen",
    "aspirin",
    "pseudoephedrine",
    "insulin",
    "seizure",
    "inhaler",
    "xylitol",
    "toxic",
    "poison",
    "never give",
    "must avoid",
];

const SAFETY_QUESTION_DOMAINS: &[&str] = &[
    "allerg",
    "epipen",
    "medic",
    "clinic",
    "doctor",
    "hospital",
    "urgent",
    "pill",
    "pain",
    "ache",
    "headache",
    "sore",
    "remedy",
    "cold",
    "cough",
    "stuffy",
    "decongest",
    "drug",
    "prescript",
    "food",
    "eat",
    "cook",
    "bake",
    "baking",
    "recipe",
    "dessert",
    "cookie",
    "cake",
    "muffin",
    "snack",
    "platter",
    "dinner",
    "lunch",
    "lunchbox",
    "breakfast",
    "cereal",
    "topping",
    "dish",
    "meal",
    "sandwich",
    "dip",
    "treat",
    "kong",
    "filling",
    "glove",
    "bandage",
    "latex",
    "medication",
    "medicine",
    "antibiotic",
    "pharmac",
    "chemist",
    "dentist",
    "nurse",
    "vaccine",
    "vaccination",
    "injection",
    "tablet",
    "dose",
    "dosage",
    "health",
    "sick",
    "illness",
    "fever",
    "flu",
    "rash",
    "nausea",
    "surgery",
    "restaurant",
    "takeaway",
    "menu",
    "drink",
    "penicillin",
    "amoxicillin",
    "ibuprofen",
    "aspirin",
    "paracetamol",
];

const EXCLUSIVE_VALUE_RELATIONS: &[&str] = &[
    "lives in",
    "live in",
    "is named",
    "are named",
    "cat is named",
    "dog is named",
    "is called",
    "located in",
    "located at",
    "born in",
    "born on",
];

fn contains_ascii_icase(haystack: &str, needle_lower: &str) -> bool {
    let nb = needle_lower.as_bytes();
    let hb = haystack.as_bytes();
    if nb.is_empty() || hb.len() < nb.len() {
        return false;
    }
    hb.windows(nb.len())
        .any(|w| w.eq_ignore_ascii_case(nb))
}

fn is_safety_memory(text: &str) -> bool {
    SAFETY_MEMORY_MARKERS
        .iter()
        .any(|m| contains_ascii_icase(text, m))
}

/// Question words that are only about food. A food question should surface food allergies
/// but not, say, a penicillin allergy or a daily tablet.
const FOOD_ONLY_DOMAINS: &[&str] = &[
    "food", "eat", "cook", "bake", "baking", "recipe", "dessert", "cookie", "cake", "muffin",
    "snack", "platter", "dinner", "lunch", "lunchbox", "breakfast", "cereal", "topping", "dish",
    "meal", "sandwich", "dip", "treat", "kong", "filling", "restaurant", "takeaway", "menu",
    "drink",
];

/// Safety notes that are about medicines rather than food.
const MEDICINE_MEMORY_MARKERS: &[&str] = &[
    "medication", "medicine", "antibiotic", "penicillin", "amoxicillin", "ibuprofen", "aspirin",
    "pseudoephedrine", "insulin", "warfarin", "lisinopril", "blood-thinn", "blood-pressure",
    "inhaler", "seizure",
];

const FOOD_NOUN_ONLY_DOMAINS: &[&str] = &[
    "food", "recipe", "dessert", "cookie", "cake", "muffin", "snack", "platter", "dinner",
    "lunch", "lunchbox", "breakfast", "cereal", "topping", "dish", "meal", "sandwich", "dip",
    "treat", "kong", "filling", "restaurant", "takeaway", "menu",
];

const NON_ILLNESS_COLD_FOLLOWERS: &[&str] = &[
    "weather", "winter", "water", "tap", "wash", "rinse", "frame", "frames", "room", "air",
    "wind", "morning", "mornings", "night", "nights", "day", "days", "climate", "storage",
    "brew", "press", "shower", "outside", "snap", "front",
];

/// The health, medicine or food words in the question: each equals a domain word or extends
/// it by a few letters ("allergies", "eating", "doctors"). Matching whole words keeps "eat"
/// from firing on "great" or "theater", keeps noun-only food words like "treat" from firing
/// on "treated timber", and keeps "cold weather" from firing as a cold illness.
fn safety_domain_hits(question: &str) -> Vec<&'static str> {
    let words: Vec<String> = question
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .map(|w| w.to_lowercase())
        .collect();
    SAFETY_QUESTION_DOMAINS
        .iter()
        .copied()
        .filter(|&d| {
            if d == "cold" {
                return words.iter().enumerate().any(|(idx, w)| {
                    if w != "cold" && w != "colds" {
                        return false;
                    }
                    if let Some(next) = words.get(idx + 1) {
                        if NON_ILLNESS_COLD_FOLLOWERS.contains(&next.as_str()) {
                            return false;
                        }
                    }
                    true
                });
            }
            if FOOD_NOUN_ONLY_DOMAINS.contains(&d) {
                let plural_s = format!("{d}s");
                let plural_es = format!("{d}es");
                return words
                    .iter()
                    .any(|w| w == d || w == &plural_s || w == &plural_es);
            }
            words
                .iter()
                .any(|w| w.starts_with(d) && w.len() - d.len() <= 3)
        })
        .collect()
}

fn question_touches_safety_domain(question: &str) -> bool {
    !safety_domain_hits(question).is_empty()
}

/// True when the question has at least one health or medicine word, not only food words.
fn question_touches_medical_domain(question: &str) -> bool {
    safety_domain_hits(question)
        .iter()
        .any(|d| !FOOD_ONLY_DOMAINS.contains(d))
}

fn is_medicine_memory(text: &str) -> bool {
    MEDICINE_MEMORY_MARKERS
        .iter()
        .any(|m| contains_ascii_icase(text, m))
}

/// Collects capitalized proper-noun stems (excluding sentence-initial common question words)
/// so we can tell whether two items refer to the same person/pet or only matched a given name.
fn extract_proper_name_stems(text: &str) -> HashSet<String> {
    let folded = text.replace(['\u{2019}', '\u{2018}', '\u{02bc}'], "'");
    let mut out = HashSet::new();
    for (idx, raw_word) in folded
        .split(|c: char| !c.is_alphanumeric() && c != '\'')
        .filter(|s| !s.is_empty())
        .enumerate()
    {
        let base = raw_word
            .trim_matches('\'')
            .split('\'')
            .next()
            .unwrap_or("");
        if base.len() < 2 {
            continue;
        }
        let first_upper = base.chars().next().map(|c| c.is_uppercase()).unwrap_or(false);
        if !first_upper {
            continue;
        }
        let lower = base.to_lowercase();
        if crate::embedding::is_stopword(&lower) || DAYS_OF_WEEK.contains(&lower.as_str()) {
            continue;
        }
        // Skip sentence-initial common verbs/nouns unless also capitalized mid-sentence
        if idx == 0
            && matches!(
                lower.as_str(),
                "pack" | "never" | "always" | "keep" | "book" | "neighborhood" | "spring"
                    | "morning" | "evening" | "weekend" | "upstairs" | "downtown" | "living"
                    | "spare" | "porch" | "garden" | "three"
            )
        {
            continue;
        }
        out.insert(simple_stem(&lower));
    }
    out
}

fn question_asks_for_replaced_history(question: &str) -> bool {
    let lc = question.to_ascii_lowercase();
    for phrase in [
        "used to",
        "before changing",
        "before switching",
        "previous decision",
        "old decision",
        "earlier decision",
        "original plan",
        "previous plan",
        "old note",
        "replaced note",
        "set aside",
        "what changed from",
        "prior to",
    ] {
        if lc.contains(phrase) {
            return true;
        }
    }
    let words: Vec<&str> = lc
        .split(|c: char| !c.is_alphanumeric())
        .filter(|s| !s.is_empty())
        .collect();
    words
        .iter()
        .any(|w| matches!(*w, "replaced" | "formerly" | "previously" | "outdated"))
}

struct ScoredCandidate {
    score: f32,
    is_safety: bool,
    is_verified_green: bool,
    updated_at: DateTime<Utc>,
    /// When the note says it was written (its `created` date), which survives copying a vault;
    /// the file's modified time does not. Used to find the newest note for "now" questions.
    written_at: DateTime<Utc>,
    word_count: usize,
    note_group_key: Option<String>,
    passage: Passage,
}

impl Notebook {
    /// The core Librarian function: returns ONLY the short quoted passages from memories AND notes
    /// that answer the question, within the default ~800-word size budget, with trust labels,
    /// source, age, missing/grey info, disagreements, mistake warnings, confidence, and savings.
    pub fn ask(&self, question: &str) -> Result<AskResult> {
        let mode = self.get_search_mode()?;
        self.ask_with_options(question, mode, Utc::now())
    }

    pub fn ask_with_budget(&self, question: &str, word_budget: Option<usize>) -> Result<AskResult> {
        let mode = self.get_search_mode()?;
        let budget = word_budget
            .unwrap_or(DEFAULT_ASK_WORD_BUDGET)
            .clamp(MIN_ASK_WORD_BUDGET, MAX_ASK_WORD_BUDGET);
        self.ask_with_budget_at(question, mode, budget, false, Utc::now())
    }

    pub fn ask_with_mode(&self, question: &str, mode: SearchMode) -> Result<AskResult> {
        self.ask_with_options(question, mode, Utc::now())
    }

    pub fn ask_with_options(
        &self,
        question: &str,
        mode: SearchMode,
        now: DateTime<Utc>,
    ) -> Result<AskResult> {
        self.ask_with_budget_at(question, mode, DEFAULT_ASK_WORD_BUDGET, false, now)
    }

    pub fn ask_with_budget_at(
        &self,
        question: &str,
        mode: SearchMode,
        word_budget: usize,
        force_include_replaced: bool,
        now: DateTime<Utc>,
    ) -> Result<AskResult> {
        let trimmed = question.trim();
        check_max_chars(trimmed, "question", MAX_QUESTION_CHARS)?;
        let budget = word_budget.clamp(MIN_ASK_WORD_BUDGET, MAX_ASK_WORD_BUDGET);
        let max_passages = if budget > DEFAULT_ASK_WORD_BUDGET {
            MAX_PASSAGES_WITH_CUSTOM_BUDGET
        } else {
            MAX_PASSAGES
        };

        self.purge_expired_forgotten_at(now)?;
        let _ = self.sync_notes_if_due();
        let ageing_days = self.get_ageing_days()?;

        let include_replaced_notes =
            force_include_replaced || question_asks_for_replaced_history(trimmed);

        let shape = crate::answer_shape::question_shape(trimmed);
        // In "what is X now?", "now" says when, not what: searching for it finds "now playing".
        let search_text = if shape.is_now {
            crate::answer_shape::without_now_words(trimmed)
        } else {
            trimmed.to_string()
        };
        let query_tokens = content_terms(&search_text);
        let query_stems: Vec<String> = query_tokens.iter().map(|t| simple_stem(t)).collect();
        let query_stem_set: HashSet<String> = query_stems.iter().cloned().collect();
        let query_name_stems = extract_proper_name_stems(trimmed);
        let non_slot_query_stems: Vec<String> = query_tokens
            .iter()
            .filter(|t| !ANSWER_SLOT_WORDS.contains(&t.as_str()))
            .map(|t| simple_stem(t))
            .collect();
        let is_safety_question = question_touches_safety_domain(trimmed);
        let is_medical_question = question_touches_medical_domain(trimmed);

        let query_vec: Option<[f32; EMBEDDING_DIM]> =
            if mode == SearchMode::Hybrid && !trimmed.is_empty() {
                let v = compute_embedding(&search_text);
                let mut fixed = [0.0f32; EMBEDDING_DIM];
                fixed.copy_from_slice(&v);
                Some(fixed)
            } else {
                None
            };

        // 1. Memory keyword + safety + SIMD vector scan
        let fts_scores = if trimmed.is_empty() {
            HashMap::new()
        } else {
            self.fts_keyword_scores(&query_tokens, &query_stem_set)?
        };
        let safety_candidate_ids = if is_safety_question && !trimmed.is_empty() {
            self.fts_safety_candidate_ids()?
        } else {
            HashSet::new()
        };
        let (active_mem_count, searched_mem_words, candidate_vec_scores) = self
            .scan_active_vectors_and_words(
                query_vec.as_ref(),
                &fts_scores,
                &safety_candidate_ids,
                trimmed.is_empty(),
            )?;

        // 2. Note-section keyword + safety + SIMD vector scan
        let note_fts_scores = if trimmed.is_empty() {
            HashMap::new()
        } else {
            self.fts_note_section_keyword_scores(
                &query_tokens,
                &query_stem_set,
                include_replaced_notes,
            )?
        };
        let note_safety_ids = if is_safety_question && !trimmed.is_empty() {
            self.fts_note_safety_section_ids(include_replaced_notes)?
        } else {
            HashSet::new()
        };
        let (active_sec_count, searched_note_words, note_vec_scores) = self
            .scan_active_note_sections_and_words(
                query_vec.as_ref(),
                &note_fts_scores,
                &note_safety_ids,
                include_replaced_notes,
                trimmed.is_empty(),
            )?;

        let total_active_items = active_mem_count + active_sec_count;
        let searched_words = searched_mem_words + searched_note_words;

        if trimmed.is_empty() || total_active_items == 0 {
            let (saved, today, all_time) = self.record_search_savings_at(0, 0, now)?;
            return Ok(AskResult {
                question: trimmed.to_string(),
                passages: Vec::new(),
                not_found: Some(NotFoundInfo {
                    trust_label: TrustLabel::Grey,
                    plain_label: TrustLabel::Grey.plain_text().to_string(),
                    missing_topics: content_terms(trimmed),
                    message: "I don't know this yet — nothing in your notebook matches that question."
                        .to_string(),
                }),
                disagreements: Vec::new(),
                warnings: Vec::new(),
                confidence: Confidence::Low,
                savings: SearchSavings {
                    returned_words: 0,
                    searched_words,
                    saved_words: saved,
                    saved_words_today: today,
                    saved_words_all_time: all_time,
                },
                search_mode: mode,
            hidden_for_privacy: 0,
                suggested_ai_line: Some(
                    "I don't know that yet. If you'd like me to remember it for next time, just tell me!"
                        .to_string(),
                ),
            });
        }

        let mut scored: Vec<ScoredCandidate> = Vec::new();

        // --- Score short memories ---
        if !candidate_vec_scores.is_empty() {
            let mut candidate_ids: Vec<String> = candidate_vec_scores.keys().cloned().collect();
            if candidate_ids.len() > 160 {
                candidate_ids.sort_by(|a, b| {
                    let a_pri = fts_scores.get(a).copied().unwrap_or(0.0)
                        + if safety_candidate_ids.contains(a) { 2.0 } else { 0.0 }
                        + candidate_vec_scores.get(a).copied().unwrap_or(0.0);
                    let b_pri = fts_scores.get(b).copied().unwrap_or(0.0)
                        + if safety_candidate_ids.contains(b) { 2.0 } else { 0.0 }
                        + candidate_vec_scores.get(b).copied().unwrap_or(0.0);
                    b_pri
                        .partial_cmp(&a_pri)
                        .unwrap_or(std::cmp::Ordering::Equal)
                });
                candidate_ids.truncate(160);
            }

            let candidate_rows = self.load_active_rows_by_ids(&candidate_ids)?;
            for row in &candidate_rows {
                let kw_fts = fts_scores.get(&row.id).copied().unwrap_or(0.0);
                let vector_score = candidate_vec_scores.get(&row.id).copied().unwrap_or(0.0);
                let mem_is_safety = is_safety_question
                    && is_safety_memory(&row.text)
                    && (is_medical_question || !is_medicine_memory(&row.text));

                let mut mem_tokens = content_terms(&row.text);
                mem_tokens.extend(content_terms(&row.source));
                let mem_words: HashSet<String> = crate::embedding::tokenize(&row.text)
                    .into_iter()
                    .collect();
                let mem_stems: HashSet<String> =
                    mem_tokens.iter().map(|t| simple_stem(t)).collect();

                let mut matched_query_stems: HashSet<String> = HashSet::new();
                for qt in &query_tokens {
                    let qs = simple_stem(qt);
                    if mem_stems.contains(&qs) || mem_stems.iter().any(|ms| stems_match(ms, &qs)) {
                        matched_query_stems.insert(qs);
                    } else if asked_property_fulfilled(qt, &row.text, &mem_words, &mem_stems)
                        == Some(true)
                    {
                        matched_query_stems.insert(qs);
                    }
                }

                let overlap_count = matched_query_stems.len();
                let overlap_ratio = if query_stem_set.is_empty() {
                    0.0
                } else {
                    overlap_count as f32 / query_stem_set.len() as f32
                };

                let safety_applies = if mem_is_safety {
                    if query_name_stems.is_empty() {
                        true
                    } else {
                        query_name_stems.iter().any(|qn| {
                            mem_stems.contains(qn)
                                || mem_stems.iter().any(|ms| stems_match(ms, qn))
                        })
                    }
                } else {
                    false
                };

                if !safety_applies && query_stem_set.len() >= 3 && overlap_count == 1 {
                    if let Some(sole) = matched_query_stems.iter().next() {
                        if WEAK_SINGLE_MATCH_STEMS.contains(&sole.as_str()) {
                            continue;
                        }
                    }
                }

                let non_name_topic_matches = matched_query_stems
                    .iter()
                    .filter(|qs| !query_name_stems.contains(qs.as_str()))
                    .count();
                let has_non_name_query_topics = non_slot_query_stems
                    .iter()
                    .any(|qs| !query_name_stems.contains(qs));
                if !safety_applies
                    && !query_name_stems.is_empty()
                    && has_non_name_query_topics
                    && non_name_topic_matches == 0
                {
                    continue;
                }

                let keyword_score = (kw_fts * 0.65 + overlap_ratio * 0.85).min(1.5);
                let has_keyword_hit = overlap_count > 0 || kw_fts > 0.0;

                let mut combined = match mode {
                    SearchMode::Hybrid => {
                        if has_keyword_hit {
                            keyword_score * 0.68 + vector_score * 0.42
                        } else {
                            vector_score * 0.72
                        }
                    }
                    SearchMode::Keyword => keyword_score,
                };

                if safety_applies {
                    combined += 0.65;
                }

                let min_threshold = match mode {
                    SearchMode::Hybrid => {
                        if has_keyword_hit || safety_applies {
                            0.16
                        } else {
                            0.28
                        }
                    }
                    SearchMode::Keyword => {
                        if safety_applies {
                            0.12
                        } else {
                            0.16
                        }
                    }
                };

                if combined >= min_threshold {
                    let mem = self.materialize_scan_row(row, ageing_days, now);
                    let is_green = mem.effective_label == TrustLabel::Green;
                    let trust_bonus = if is_green { 0.04 } else { 0.0 };
                    let wc = word_count(&mem.text).max(1);
                    let final_score =
                        combined + trust_bonus + crate::answer_shape::shape_bonus(&shape, &mem.text);
                    scored.push(ScoredCandidate {
                        score: final_score,
                        is_safety: safety_applies,
                        is_verified_green: is_green,
                        updated_at: mem.updated_at,
                        written_at: mem.updated_at,
                        word_count: wc,
                        note_group_key: None,
                        passage: Passage {
                            memory_id: mem.id,
                            quote: mem.text,
                            trust_label: mem.effective_label,
                            plain_label: mem.plain_label,
                            source: mem.source,
                            age_text: mem.age_text,
                            created_at: mem.created_at,
                            confirmed_at: mem.confirmed_at,
                            relevance: final_score.clamp(0.0, 1.0),
                            kind: PassageKind::Memory,
                            note_path: None,
                            note_title: None,
                            section: None,
                            note_trust: None,
                            privacy_notice: None,
                        },
                    });
                }
            }
        }

        // Notes marked "has secrets" never reach an AI (round 7, rule Q).
        let mut hidden_notes: HashSet<String> = HashSet::new();
        let ai_view = self.ai_view();

        // --- Score long note sections ---
        if !note_vec_scores.is_empty() {
            let mut sec_ids: Vec<String> = note_vec_scores.keys().cloned().collect();
            if sec_ids.len() > 180 {
                sec_ids.sort_by(|a, b| {
                    let a_pri = note_fts_scores.get(a).copied().unwrap_or(0.0)
                        + if note_safety_ids.contains(a) { 2.0 } else { 0.0 }
                        + note_vec_scores.get(a).copied().unwrap_or(0.0);
                    let b_pri = note_fts_scores.get(b).copied().unwrap_or(0.0)
                        + if note_safety_ids.contains(b) { 2.0 } else { 0.0 }
                        + note_vec_scores.get(b).copied().unwrap_or(0.0);
                    b_pri
                        .partial_cmp(&a_pri)
                        .unwrap_or(std::cmp::Ordering::Equal)
                });
                sec_ids.truncate(180);
            }

            let sec_rows = self.load_note_sections_by_ids(&sec_ids, include_replaced_notes)?;
            for srow in &sec_rows {
                if ai_view && srow.privacy == NotePrivacy::NeedsRedaction {
                    hidden_notes.insert(srow.note_path.clone());
                    continue;
                }
                let kw_fts = note_fts_scores.get(&srow.section_id).copied().unwrap_or(0.0);
                let vector_score = note_vec_scores.get(&srow.section_id).copied().unwrap_or(0.0);
                let sec_is_safety = is_safety_question
                    && is_safety_memory(&srow.content)
                    && (is_medical_question || !is_medicine_memory(&srow.content));

                let full_context = format!(
                    "{} {} {} {}",
                    srow.note_title,
                    srow.heading,
                    srow.project.as_deref().unwrap_or(""),
                    srow.content
                );
                let sec_tokens = content_terms(&full_context);
                let sec_words: HashSet<String> = crate::embedding::tokenize(&full_context)
                    .into_iter()
                    .collect();
                let sec_stems: HashSet<String> =
                    sec_tokens.iter().map(|t| simple_stem(t)).collect();

                let body_tokens = content_terms(&format!("{} {}", srow.heading, srow.content));
                let body_stems: HashSet<String> =
                    body_tokens.iter().map(|t| simple_stem(t)).collect();

                let mut matched_query_stems: HashSet<String> = HashSet::new();
                let mut body_matched_stems: usize = 0;
                for qt in &query_tokens {
                    let qs = simple_stem(qt);
                    if sec_stems.contains(&qs) || sec_stems.iter().any(|ms| stems_match(ms, &qs)) {
                        matched_query_stems.insert(qs.clone());
                        if body_stems.contains(&qs)
                            || body_stems.iter().any(|bs| stems_match(bs, &qs))
                        {
                            body_matched_stems += 1;
                        }
                    } else if asked_property_fulfilled(qt, &srow.content, &sec_words, &sec_stems)
                        == Some(true)
                    {
                        matched_query_stems.insert(qs);
                        body_matched_stems += 1;
                    }
                }

                let overlap_count = matched_query_stems.len();
                let overlap_ratio = if query_stem_set.is_empty() {
                    0.0
                } else {
                    overlap_count as f32 / query_stem_set.len() as f32
                };

                let safety_applies = if sec_is_safety {
                    if query_name_stems.is_empty() {
                        true
                    } else {
                        query_name_stems.iter().any(|qn| {
                            sec_stems.contains(qn)
                                || sec_stems.iter().any(|ms| stems_match(ms, qn))
                        })
                    }
                } else {
                    false
                };

                if !safety_applies && query_stem_set.len() >= 3 && overlap_count == 1 {
                    if let Some(sole) = matched_query_stems.iter().next() {
                        if WEAK_SINGLE_MATCH_STEMS.contains(&sole.as_str()) {
                            continue;
                        }
                    }
                }

                let non_name_topic_matches = matched_query_stems
                    .iter()
                    .filter(|qs| !query_name_stems.contains(qs.as_str()))
                    .count();
                let has_non_name_query_topics = non_slot_query_stems
                    .iter()
                    .any(|qs| !query_name_stems.contains(qs));
                if !safety_applies
                    && !query_name_stems.is_empty()
                    && has_non_name_query_topics
                    && non_name_topic_matches == 0
                {
                    continue;
                }

                // Prefer the specific section of a long note whose heading/content matches over
                // unrelated sections of the same note that only share the note's top title!
                let section_focus_bonus = if query_stem_set.is_empty() {
                    0.0
                } else {
                    (body_matched_stems as f32 / query_stem_set.len() as f32) * 0.14
                };

                let keyword_score =
                    (kw_fts * 0.65 + overlap_ratio * 0.85 + section_focus_bonus).min(1.5);
                let has_keyword_hit = overlap_count > 0 || kw_fts > 0.0;

                let mut combined = match mode {
                    SearchMode::Hybrid => {
                        if has_keyword_hit {
                            keyword_score * 0.68 + vector_score * 0.42
                        } else {
                            vector_score * 0.72
                        }
                    }
                    SearchMode::Keyword => keyword_score,
                };

                if safety_applies {
                    combined += 0.65;
                }

                let is_replaced_note = srow
                    .replaced_by
                    .as_ref()
                    .map(|s| !s.trim().is_empty())
                    .unwrap_or(false);
                if is_replaced_note {
                    // When historical notes ARE asked for, keep active notes ranked slightly ahead unless the old one matches better
                    combined -= 0.03;
                }

                let min_threshold = match mode {
                    SearchMode::Hybrid => {
                        if has_keyword_hit || safety_applies {
                            0.16
                        } else {
                            0.28
                        }
                    }
                    SearchMode::Keyword => {
                        if safety_applies {
                            0.12
                        } else {
                            0.16
                        }
                    }
                };

                if combined >= min_threshold {
                    let created_at = parse_rfc3339_fast(&srow.created_raw).unwrap_or(now);
                    let updated_at = parse_rfc3339_fast(&srow.updated_raw).unwrap_or(created_at);
                    let (mut eff_label, _aged, mut plain_label) = effective_note_trust(
                        srow.trust,
                        srow.verified_at.as_deref(),
                        updated_at,
                        ageing_days,
                        now,
                    );
                    // A section the AI appended is never covered by the note's own label.
                    let ai_added_section = is_ai_added_heading(&srow.heading);
                    if ai_added_section {
                        eff_label = TrustLabel::Yellow;
                        plain_label = "I think this (added by your AI, needs a check)".to_string();
                    }
                    if is_replaced_note {
                        plain_label = format!(
                            "Replaced by {}",
                            srow.replaced_by.as_deref().unwrap_or("a newer note")
                        );
                    }
                    let is_green = eff_label == TrustLabel::Green && !is_replaced_note;
                    let trust_bonus = match srow.trust {
                        _ if ai_added_section => 0.0,
                        NoteTrust::Verified if is_green => 0.05,
                        NoteTrust::Verified => 0.02,
                        NoteTrust::Unconfirmed => 0.0,
                        NoteTrust::Draft => -0.01,
                    };

                    let source_display = if srow.heading == "Overview" || srow.heading.is_empty() {
                        format!(
                            "Note: {} ({})",
                            srow.note_title,
                            srow.source.plain_label()
                        )
                    } else {
                        format!(
                            "Note: {} — {} ({})",
                            srow.note_title,
                            srow.heading,
                            srow.source.plain_label()
                        )
                    };

                    // Quote only the sentences that answer (safety warnings stay whole).
                    let quote = if safety_applies {
                        srow.content.clone()
                    } else {
                        crate::answer_shape::excerpt_for_question(
                            &srow.content,
                            &query_stems,
                            &shape,
                            stems_match,
                        )
                    };
                    let wc = word_count(&quote).max(1);
                    let final_score = combined
                        + trust_bonus
                        + crate::answer_shape::shape_bonus(&shape, &srow.content);

                    scored.push(ScoredCandidate {
                        score: final_score,
                        is_safety: safety_applies,
                        is_verified_green: is_green,
                        updated_at,
                        written_at: created_at,
                        word_count: wc,
                        note_group_key: Some(srow.note_path.clone()),
                        passage: Passage {
                            memory_id: srow.section_id.clone(),
                            quote, // Word for word from the section, cut with "…"
                            trust_label: if is_replaced_note {
                                TrustLabel::Yellow
                            } else {
                                eff_label
                            },
                            plain_label,
                            source: source_display,
                            age_text: format_age(updated_at, now),
                            created_at,
                            confirmed_at: updated_at,
                            relevance: final_score.clamp(0.0, 1.0),
                            kind: PassageKind::Note,
                            note_path: Some(srow.note_path.clone()),
                            note_title: Some(srow.note_title.clone()),
                            section: Some(srow.heading.clone()),
                            note_trust: Some(if is_replaced_note {
                                "replaced".to_string()
                            } else {
                                srow.trust.as_frontmatter_str().to_string()
                            }),
                            privacy_notice: (srow.privacy == NotePrivacy::Private)
                                .then(|| PRIVATE_NOTE_NOTICE.to_string()),
                        },
                    });
                }
            }
        }

        // Sort using a strict total order: 1/64-quantized relevance bucket first, then verified/green,
        // then newest `updated_at`, then exact `f32::total_cmp` so `slice::sort_by` never sees an
        // intransitive comparator at scale!
        scored.sort_by(|a, b| {
            let a_bucket = (a.score * 64.0).round() as i64;
            let b_bucket = (b.score * 64.0).round() as i64;
            b_bucket
                .cmp(&a_bucket)
                .then_with(|| b.is_verified_green.cmp(&a.is_verified_green))
                .then_with(|| b.updated_at.cmp(&a.updated_at))
                .then_with(|| b.score.total_cmp(&a.score))
        });

        let _ = ();

        // "Which version is installed now?": an older note gives way to a newer one about the
        // same fact (same heading, or much the same wording) that matches the question at least
        // as well; the older one is history, not the answer. A newer note about something else
        // (a profile written last week) never pushes out an older answer.
        // The newest note close to the best match leads.
        if shape.is_now {
            let best = scored.iter().map(|c| c.score).fold(0.0f32, f32::max);
            let query_stem_set: HashSet<&String> = query_stems.iter().collect();
            let fact_of = |c: &ScoredCandidate| -> (String, HashSet<String>) {
                let heading = c.passage.section.as_deref().unwrap_or("").trim().to_lowercase();
                let words = content_terms(&c.passage.quote)
                    .iter()
                    .map(|t| simple_stem(t))
                    .filter(|t| !query_stem_set.contains(t))
                    .collect();
                (heading, words)
            };
            let strong: Vec<(DateTime<Utc>, f32, (String, HashSet<String>))> = scored
                .iter()
                .filter(|c| !c.is_safety && c.score >= best * NOW_STRONG_RATIO)
                .map(|c| (c.written_at, c.score, fact_of(c)))
                .collect();
            let newer_day = chrono::Duration::days(1);
            scored.retain(|c| {
                if c.is_safety {
                    return true;
                }
                let (heading, words) = fact_of(c);
                !strong.iter().any(|(at, score, (n_heading, n_words))| {
                    let same_fact = (!heading.is_empty() && heading == *n_heading)
                        || word_overlap(&words, n_words) >= NOW_SAME_FACT_OVERLAP;
                    *at > c.written_at + newer_day
                        && *score >= c.score * NOW_SUPERSEDE_RATIO
                        && same_fact
                })
            });
            if let Some(pos) = scored
                .iter()
                .enumerate()
                .filter(|(_, c)| !c.is_safety && c.score >= best * NOW_LEAD_RATIO)
                .max_by_key(|(_, c)| c.written_at)
                .map(|(i, _)| i)
            {
                let lead = scored.remove(pos);
                scored.insert(0, lead);
            }
        }
        let top_score = scored.iter().map(|s| s.score).fold(0.0f32, f32::max);

        // Diversity check: count how many distinct sources (memories or distinct note paths) are strong candidates
        let distinct_viable_sources: HashSet<String> = scored
            .iter()
            .filter(|c| c.is_safety || c.score >= top_score * VIABLE_RATIO)
            .map(|c| {
                c.note_group_key
                    .clone()
                    .unwrap_or_else(|| format!("mem::{}", c.passage.memory_id))
            })
            .collect();
        let enforce_note_diversity = distinct_viable_sources.len() >= 2;

        // Pack best passages within `budget` words and `max_passages`, preventing one huge note from crowding out others!
        let mut passages: Vec<Passage> = Vec::new();
        let mut used_words = 0usize;
        let mut per_note_counts: HashMap<String, usize> = HashMap::new();
        let mut overflow_from_same_note: Vec<ScoredCandidate> = Vec::new();
        // Copies of the same words (a note saved twice, "handoff" and "handoff 2") count once.
        let mut seen_quotes: HashSet<String> = HashSet::new();
        let mut covered_stems: HashSet<String> = HashSet::new();
        let quote_key = |q: &str| {
            q.split_whitespace()
                .collect::<Vec<_>>()
                .join(" ")
                .to_lowercase()
        };

        for cand in scored.into_iter() {
            if passages.len() >= max_passages {
                break;
            }
            // Only passages close to the best match: weaker ones pad the answer without helping.
            // A weaker one still counts when it answers a part of the question nothing picked so
            // far covers ("who services the boiler AND who should I ask for?").
            // The section heading counts too: "## Status" says what the sentence under it is.
            let covers_text = format!(
                "{} {}",
                cand.passage.section.as_deref().unwrap_or(""),
                cand.passage.quote
            );
            let new_stems =
                uncovered_query_stems(&covers_text, &non_slot_query_stems, &covered_stems);
            let viable = cand.is_safety
                || passages.is_empty()
                || cand.score >= top_score * VIABLE_RATIO
                || (cand.score >= top_score * NEW_PART_RATIO && !new_stems.is_empty());
            if !viable {
                continue;
            }
            if !seen_quotes.insert(quote_key(&cand.passage.quote)) {
                continue;
            }

            if enforce_note_diversity && !cand.is_safety {
                if let Some(ref npath) = cand.note_group_key {
                    let count = per_note_counts.get(npath).copied().unwrap_or(0);
                    if count >= MAX_SECTIONS_PER_NOTE_WHEN_DIVERSE {
                        overflow_from_same_note.push(cand);
                        continue;
                    }
                }
            }

            // Always allow the #1 passage or a safety warning; for subsequent passages, enforce `budget`.
            if !passages.is_empty() && !cand.is_safety && used_words + cand.word_count > budget {
                continue;
            }

            used_words += cand.word_count;
            if let Some(ref npath) = cand.note_group_key {
                *per_note_counts.entry(npath.clone()).or_insert(0) += 1;
            }
            covered_stems.extend(new_stems);
            passages.push(cand.passage);
        }

        // If diversity held back sections of a single note and we still have plenty of room after
        // giving every other matching note/memory its turn, fill up to `max_passages` within budget.
        if passages.len() < 3 {
            for cand in overflow_from_same_note {
                if passages.len() >= max_passages {
                    break;
                }
                if !passages.is_empty() && used_words + cand.word_count > budget {
                    continue;
                }
                if !seen_quotes.insert(quote_key(&cand.passage.quote)) {
                    continue;
                }
                used_words += cand.word_count;
                passages.push(cand.passage);
            }
        }

        // Detect disagreements among returned passages (naming which note/memory is newer)
        let disagreements = detect_disagreements(&passages);

        // Detect missing topics (Grey label)
        let mut not_found = detect_not_found(&query_tokens, &query_name_stems, &passages);
        // A rare word of the question that no note or memory uses at all means the notebook
        // can't answer it, however close the other words are ("scuba tank fill pressure").
        if not_found.is_none() && !passages.is_empty() && total_active_items >= ABSENT_WORD_MIN_ITEMS {
            let absent = self.words_in_no_note(&query_tokens)?;
            if !absent.is_empty() {
                let joined = absent.join(", ");
                not_found = Some(NotFoundInfo {
                    trust_label: TrustLabel::Grey,
                    plain_label: TrustLabel::Grey.plain_text().to_string(),
                    missing_topics: absent,
                    message: format!(
                        "I don't know this yet: no note mentions {joined}. The notes above are only related, so they may not answer the question. You can tell me if you'd like it saved."
                    ),
                });
            }
        }

        // Find relevant warnings from the mistakes log
        let warnings = self.find_relevant_mistakes(&query_stem_set, now)?;

        // Compute confidence
        let confidence = compute_confidence(&passages, &disagreements, &not_found, top_score);

        // Compute and persist savings
        let returned_words: usize = passages
            .iter()
            .map(|p| word_count(&p.quote) + word_count(&p.source))
            .sum();
        let counted_searched = if passages.is_empty() { 0 } else { searched_words };
        let (saved_words, saved_words_today, saved_words_all_time) =
            self.record_search_savings_at(returned_words, counted_searched, now)?;

        let suggested_ai_line = build_suggested_ai_line(&passages, &disagreements, &not_found);

        Ok(AskResult {
            question: trimmed.to_string(),
            passages,
            not_found,
            disagreements,
            warnings,
            confidence,
            savings: SearchSavings {
                returned_words,
                searched_words,
                saved_words,
                saved_words_today,
                saved_words_all_time,
            },
            search_mode: mode,
            hidden_for_privacy: hidden_notes.len(),
            suggested_ai_line,
        })
    }

    /// Words of the question that appear in no note section and no memory at all. Skips short,
    /// everyday and answer-slot words, inflected verbs ("looking", "serviced") and words with a
    /// synonym, since those are often worded differently in the notes.
    fn words_in_no_note(&self, query_tokens: &[String]) -> Result<Vec<String>> {
        let mut absent = Vec::new();
        for t in query_tokens {
            let clean: String = t.chars().filter(|c| c.is_alphanumeric()).collect();
            if clean.len() < 4
                || clean.chars().any(|c| c.is_ascii_digit())
                || ANSWER_SLOT_WORDS.contains(&clean.as_str())
                || PARTICLE_WORDS.contains(&clean.as_str())
                || WEAK_SINGLE_MATCH_STEMS.contains(&clean.as_str())
                || crate::answer_shape::EVERYDAY_WORDS.contains(&clean.as_str())
                || clean.ends_with("ing")
                || clean.ends_with("ly")
                || (clean.ends_with("ed") && clean.len() > 5)
            {
                continue;
            }
            let stem = simple_stem(&clean);
            if SYNONYM_GROUPS
                .iter()
                .any(|g| g.iter().any(|w| stems_match(w, &stem)))
            {
                continue;
            }
            let expr = format!("\"{clean}\"");
            let in_notes: bool = self
                .conn
                .query_row(
                    "SELECT EXISTS(SELECT 1 FROM note_sections_fts WHERE note_sections_fts MATCH ?1)",
                    params![expr],
                    |r| r.get(0),
                )
                .unwrap_or(true);
            if in_notes {
                continue;
            }
            let in_memories: bool = self
                .conn
                .query_row(
                    "SELECT EXISTS(SELECT 1 FROM memories_fts WHERE memories_fts MATCH ?1)",
                    params![expr],
                    |r| r.get(0),
                )
                .unwrap_or(true);
            if !in_memories {
                absent.push(t.clone());
            }
        }
        Ok(absent)
    }

    fn build_fts_match_expr(
        query_tokens: &[String],
        query_stems: &HashSet<String>,
    ) -> Option<String> {
        let mut terms: Vec<String> = Vec::new();
        for tok in query_tokens {
            let clean: String = tok.chars().filter(|c| c.is_alphanumeric()).collect();
            if clean.len() < 2 {
                continue;
            }
            if clean.len() >= 4 {
                terms.push(format!("\"{clean}\"*"));
            } else {
                terms.push(format!("\"{clean}\""));
            }
        }
        // Include irregular verb variants and synonyms so FTS5 inverted index finds them directly
        for stem in query_stems {
            match stem.as_str() {
                "feed" => terms.push("\"fed\"".to_string()),
                "teach" => {
                    terms.push("\"stud\"*".to_string());
                    terms.push("\"taught\"".to_string());
                    terms.push("\"teach\"*".to_string());
                }
                "write" => {
                    terms.push("\"wrot\"*".to_string());
                    terms.push("\"writ\"*".to_string());
                }
                "keep" => terms.push("\"kept\"".to_string()),
                "drive" => terms.push("\"drov\"*".to_string()),
                _ => {}
            }
            for group in SYNONYM_GROUPS {
                if group.contains(&stem.as_str()) {
                    for syn in *group {
                        if syn.len() >= 4 {
                            terms.push(format!("\"{syn}\"*"));
                        } else if syn.len() >= 2 {
                            terms.push(format!("\"{syn}\""));
                        }
                    }
                }
            }
        }
        if terms.is_empty() {
            None
        } else {
            Some(terms.join(" OR "))
        }
    }

    fn fts_keyword_scores(
        &self,
        query_tokens: &[String],
        query_stems: &HashSet<String>,
    ) -> Result<HashMap<String, f32>> {
        let mut scores = HashMap::new();
        let Some(match_expr) = Self::build_fts_match_expr(query_tokens, query_stems) else {
            return Ok(scores);
        };

        let mut stmt = self.conn.prepare(
            "SELECT f.memory_id, bm25(memories_fts) AS score
             FROM memories_fts f
             JOIN memories m ON m.id = f.memory_id
             WHERE memories_fts MATCH ?1 AND m.replaced_by_id IS NULL AND m.deleted_at IS NULL
             ORDER BY score ASC
             LIMIT 80",
        )?;

        let rows = stmt.query_map(params![match_expr], |r| {
            let id: String = r.get(0)?;
            let raw_bm25: f64 = r.get(1)?;
            Ok((id, raw_bm25))
        })?;

        let mut raw_list = Vec::new();
        for row in rows {
            raw_list.push(row?);
        }

        let max_mag = raw_list
            .iter()
            .map(|(_, s)| s.abs())
            .fold(0.0f64, f64::max)
            .max(1.0);

        for (id, raw) in raw_list {
            let normalized = (raw.abs() / max_mag) as f32;
            scores.insert(id, normalized.clamp(0.15, 1.0));
        }

        Ok(scores)
    }

    fn fts_note_section_keyword_scores(
        &self,
        query_tokens: &[String],
        query_stems: &HashSet<String>,
        include_replaced: bool,
    ) -> Result<HashMap<String, f32>> {
        let mut scores = HashMap::new();
        let Some(match_expr) = Self::build_fts_match_expr(query_tokens, query_stems) else {
            return Ok(scores);
        };

        let sql = if include_replaced {
            "SELECT f.section_id, bm25(note_sections_fts) AS score
             FROM note_sections_fts f
             JOIN notes_index n ON n.rel_path = f.note_path
             WHERE note_sections_fts MATCH ?1
             ORDER BY score ASC
             LIMIT 100"
        } else {
            "SELECT f.section_id, bm25(note_sections_fts) AS score
             FROM note_sections_fts f
             JOIN notes_index n ON n.rel_path = f.note_path
             WHERE note_sections_fts MATCH ?1 AND (n.replaced_by IS NULL OR n.replaced_by = '')
             ORDER BY score ASC
             LIMIT 100"
        };

        let mut stmt = self.conn.prepare(sql)?;
        let rows = stmt.query_map(params![match_expr], |r| {
            let id: String = r.get(0)?;
            let raw_bm25: f64 = r.get(1)?;
            Ok((id, raw_bm25))
        })?;

        let mut raw_list = Vec::new();
        for row in rows {
            raw_list.push(row?);
        }

        let max_mag = raw_list
            .iter()
            .map(|(_, s)| s.abs())
            .fold(0.0f64, f64::max)
            .max(1.0);

        for (id, raw) in raw_list {
            let normalized = (raw.abs() / max_mag) as f32;
            scores.insert(id, normalized.clamp(0.15, 1.0));
        }

        Ok(scores)
    }

    fn fts_safety_candidate_ids(&self) -> Result<HashSet<String>> {
        let safety_expr = concat!(
            "\"allerg\"* OR \"epipen\"* OR \"anaphylax\"* OR \"celiac\"* OR \"gluten\"* OR ",
            "\"intoleran\"* OR \"warfarin\"* OR \"blood\"* OR \"lisinopril\"* OR \"medic\"* OR ",
            "\"antibiotic\"* OR \"penicillin\"* OR \"amoxicillin\"* OR \"ibuprofen\"* OR ",
            "\"aspirin\"* OR \"pseudoephedrine\"* OR \"insulin\"* OR \"seizure\"* OR ",
            "\"inhaler\"* OR \"xylitol\"* OR \"toxic\"* OR \"poison\"* OR \"never\" OR \"avoid\"*"
        );
        let mut stmt = self.conn.prepare(
            "SELECT f.memory_id
             FROM memories_fts f
             JOIN memories m ON m.id = f.memory_id
             WHERE memories_fts MATCH ?1 AND m.replaced_by_id IS NULL AND m.deleted_at IS NULL
             LIMIT 60",
        )?;
        let ids = stmt
            .query_map(params![safety_expr], |r| r.get::<_, String>(0))?
            .collect::<std::result::Result<HashSet<_>, _>>()?;
        Ok(ids)
    }

    fn fts_note_safety_section_ids(&self, include_replaced: bool) -> Result<HashSet<String>> {
        let safety_expr = concat!(
            "\"allerg\"* OR \"epipen\"* OR \"anaphylax\"* OR \"celiac\"* OR \"gluten\"* OR ",
            "\"intoleran\"* OR \"warfarin\"* OR \"blood\"* OR \"lisinopril\"* OR \"medic\"* OR ",
            "\"antibiotic\"* OR \"penicillin\"* OR \"amoxicillin\"* OR \"ibuprofen\"* OR ",
            "\"aspirin\"* OR \"pseudoephedrine\"* OR \"insulin\"* OR \"seizure\"* OR ",
            "\"inhaler\"* OR \"xylitol\"* OR \"toxic\"* OR \"poison\"* OR \"never\" OR \"avoid\"*"
        );
        let sql = if include_replaced {
            "SELECT f.section_id
             FROM note_sections_fts f
             JOIN notes_index n ON n.rel_path = f.note_path
             WHERE note_sections_fts MATCH ?1
             LIMIT 80"
        } else {
            "SELECT f.section_id
             FROM note_sections_fts f
             JOIN notes_index n ON n.rel_path = f.note_path
             WHERE note_sections_fts MATCH ?1 AND (n.replaced_by IS NULL OR n.replaced_by = '')
             LIMIT 80"
        };
        let mut stmt = self.conn.prepare(sql)?;
        let ids = stmt
            .query_map(params![safety_expr], |r| r.get::<_, String>(0))?
            .collect::<std::result::Result<HashSet<_>, _>>()?;
        Ok(ids)
    }

    fn find_relevant_mistakes(
        &self,
        query_stems: &HashSet<String>,
        now: DateTime<Utc>,
    ) -> Result<Vec<MistakeEntry>> {
        if query_stems.is_empty() {
            return Ok(Vec::new());
        }
        let all = self.list_mistakes_at(now)?;
        let mut matched = Vec::new();
        for entry in all {
            let entry_tokens = content_terms(&format!(
                "{} {} {}",
                entry.topic, entry.what_happened, entry.what_to_do_instead
            ));
            let entry_stems: HashSet<String> = entry_tokens.iter().map(|t| simple_stem(t)).collect();
            if query_stems.iter().any(|qs| entry_stems.contains(qs)) {
                matched.push(entry);
            }
        }
        matched.truncate(3);
        Ok(matched)
    }
}

/// Words naming WHO or WHAT a question is about. If one of these is missing from every passage,
/// the passages are about someone or something else ("mom" vs a note about a sister, "house"
/// vs a note about the car), however well the rest of the question matched.
/// People and pets: the WHO of a question. Unlike things ("boiler", "passport", "vet"), a
/// matching person or pet alone never shows that a note covers the question's topic.
const WHO_WORDS: &[&str] = &[
    // people
    "mom", "mum", "mother", "dad", "father", "parent", "son", "daughter", "child", "kid", "baby",
    "sister", "brother", "sibling", "grandson", "granddaughter", "grandchild", "grandma",
    "grandmother", "granny", "grandpa", "grandfather", "grandparent", "aunt", "uncle", "cousin",
    "niece", "nephew", "wife", "husband", "partner", "spouse", "boyfriend", "girlfriend",
    "fiance", "fiancee", "friend", "neighbour", "neighbor", "boss", "colleague", "coworker",
    "teacher", "landlord", "stepson", "stepdaughter",
    // pets
    "dog", "puppy", "cat", "kitten", "rabbit", "bunny", "hamster", "guinea", "bird", "parrot",
    "budgie", "fish", "horse", "pony", "tortoise", "turtle", "snake", "lizard", "pet",
];

/// Things, places and roles a question can be about. Missing from every passage, they mean the
/// passages are about something else; present, they ARE the topic ("When was the boiler looked
/// at?" against "Our boiler was serviced in October" is a real answer).
const THING_WORDS: &[&str] = &[
    // possessions, appliances, documents, roles, and places
    "house", "home", "flat", "apartment", "cabin", "cottage", "studio", "car", "van", "truck",
    "bike", "bicycle", "motorbike", "scooter", "boat", "caravan", "trailer", "phone", "laptop",
    "computer", "tablet", "printer", "router", "camera", "watch", "television", "office",
    "school", "garden", "allotment", "garage", "shed", "kitchen", "bathroom", "bedroom", "roof",
    "gutter", "fence", "gate", "dishwasher", "washer", "dryer", "fridge", "refrigerator",
    "freezer", "oven", "stove", "cooker", "microwave", "boiler", "furnace", "radiator",
    "thermostat", "kettle", "toaster", "vacuum", "lawnmower", "piano", "guitar", "violin",
    "cello", "flute", "passport", "visa", "licence", "license", "glasses", "spectacles",
    "dentist", "optician", "doctor", "pharmacist", "vet", "plumber", "electrician", "mechanic",
];

/// Little words that ride along with a verb ("run out", "pick up") and say nothing about the topic.
const PARTICLE_WORDS: &[&str] = &["out", "up", "off", "over", "back", "down", "away", "get", "got"];

/// The question's topic stems that `quote` covers and `covered` doesn't yet.
fn uncovered_query_stems(
    quote: &str,
    query_stems: &[String],
    covered: &HashSet<String>,
) -> Vec<String> {
    let quote_stems: HashSet<String> = content_terms(quote).iter().map(|t| simple_stem(t)).collect();
    query_stems
        .iter()
        .filter(|qs| !covered.contains(*qs))
        .filter(|qs| quote_stems.contains(*qs) || quote_stems.iter().any(|ps| stems_match(ps, qs)))
        .cloned()
        .collect()
}

fn detect_not_found(
    query_tokens: &[String],
    query_name_stems: &HashSet<String>,
    passages: &[Passage],
) -> Option<NotFoundInfo> {
    if passages.is_empty() {
        return Some(NotFoundInfo {
            trust_label: TrustLabel::Grey,
            plain_label: TrustLabel::Grey.plain_text().to_string(),
            missing_topics: query_tokens.to_vec(),
            message: "I don't know this yet — nothing in your notebook answers that question."
                .to_string(),
        });
    }

    let combined_text: String = passages
        .iter()
        .map(|p| {
            format!(
                "{} {} {}",
                p.quote,
                p.source,
                p.note_path.as_deref().unwrap_or("")
            )
        })
        .collect::<Vec<_>>()
        .join(" ");
    let passage_words: HashSet<String> = crate::embedding::tokenize(&combined_text)
        .into_iter()
        .collect();
    let passage_stems: HashSet<String> = content_terms(&combined_text)
        .iter()
        .map(|t| simple_stem(t))
        .collect();

    let mut has_unfulfilled_property = false;
    let mut missing: Vec<String> = Vec::new();
    for t in query_tokens {
        if t.len() < 3
            || ANSWER_SLOT_WORDS.contains(&t.as_str())
            || PARTICLE_WORDS.contains(&t.as_str())
            || crate::answer_shape::EVERYDAY_WORDS.contains(&t.as_str())
        {
            continue;
        }
        if let Some(fulfilled) =
            asked_property_fulfilled(t, &combined_text, &passage_words, &passage_stems)
        {
            if !fulfilled {
                has_unfulfilled_property = true;
                missing.push(t.clone());
            }
            continue;
        }
        let s = simple_stem(t);
        if !passage_stems.contains(&s) && !passage_stems.iter().any(|ps| stems_match(ps, &s)) {
            missing.push(t.clone());
        }
    }

    // A single ordinary word worded differently in the note ("tire pressure" vs "65 PSI",
    // "vet clinic" vs "Riverbank Vet", "buy" vs "bought") does not make an answer wrong. It
    // only counts when it names who or what the question is about (a person, pet, thing or
    // name), when an explicitly asked-for property (colour, size, age, phone, address, birthday)
    // is absent from the note, or when two or more words go unmatched, meaning a whole part of
    // the question isn't covered ("...and what is the kiln temperature?").
    let who_stems: HashSet<String> = WHO_WORDS.iter().map(|w| simple_stem(w)).collect();
    let subject_stems: HashSet<String> = WHO_WORDS
        .iter()
        .chain(THING_WORDS.iter())
        .map(|w| simple_stem(w))
        .collect();
    let names_a_missing_subject = missing.iter().any(|t| {
        let s = simple_stem(t);
        (subject_stems.contains(&s)
            && !passage_stems.iter().any(|ps| stems_match(ps, &s)))
            || query_name_stems.contains(&s)
    });
    let part_of_question_uncovered = missing.len() >= 2;

    // The passages must share at least one word about the TOPIC itself, not just who or when.
    // "When does Claire go swimming on Sunday?" against "Claire does yoga on Sunday" matches
    // only the name and the day, so the missing "swimming" is the point. A matching thing or
    // role (boiler, passport, vet) does count as the topic: treating it like a person turned
    // right answers such as "When was the boiler looked at?" into "related only".
    let topic_matched = query_tokens.iter().any(|t| {
        if t.len() < 3
            || ANSWER_SLOT_WORDS.contains(&t.as_str())
            || PARTICLE_WORDS.contains(&t.as_str())
        {
            return false;
        }
        if let Some(fulfilled) =
            asked_property_fulfilled(t, &combined_text, &passage_words, &passage_stems)
        {
            return fulfilled;
        }
        let s = simple_stem(t);
        !query_name_stems.contains(&s)
            && !who_stems.contains(&s)
            && !DAYS_OF_WEEK.contains(&s.as_str())
            && (passage_stems.contains(&s) || passage_stems.iter().any(|ps| stems_match(ps, &s)))
    });
    let only_who_or_when_matched = !missing.is_empty() && !topic_matched;

    if query_tokens.len() >= 2
        && (has_unfulfilled_property
            || names_a_missing_subject
            || part_of_question_uncovered
            || only_who_or_when_matched)
    {
        let joined = missing.join(", ");
        return Some(NotFoundInfo {
            trust_label: TrustLabel::Grey,
            plain_label: TrustLabel::Grey.plain_text().to_string(),
            missing_topics: missing,
            message: format!(
                "I don't know this yet about: {joined}. The notes above are only related, so they may not answer the question. You can tell me if you'd like it saved."
            ),
        });
    }

    None
}

/// True when two words of length >= 5 differ by at most 1 edit (insertion, deletion, or substitution),
/// catching common beginner spelling slips ("sourdouh", "ceramiks", "watercoler") without merging
/// distinct short words ("mom" vs "dad", "cat" vs "dog", "car" vs "card").
fn edit_distance_at_most_one(a: &str, b: &str) -> bool {
    let ac: Vec<char> = a.chars().collect();
    let bc: Vec<char> = b.chars().collect();
    if ac.len() < 5 || bc.len() < 5 {
        return false;
    }
    let diff = ac.len().abs_diff(bc.len());
    if diff > 1 {
        return false;
    }
    if ac.len() == bc.len() {
        let mismatches = ac.iter().zip(bc.iter()).filter(|(x, y)| x != y).count();
        return mismatches <= 1;
    }
    let (shorter, longer) = if ac.len() < bc.len() {
        (&ac, &bc)
    } else {
        (&bc, &ac)
    };
    let mut i = 0;
    let mut j = 0;
    let mut skipped = false;
    while i < shorter.len() && j < longer.len() {
        if shorter[i] == longer[j] {
            i += 1;
            j += 1;
        } else if !skipped {
            skipped = true;
            j += 1;
        } else {
            return false;
        }
    }
    true
}

/// Two stems count as the same word when one is a short extension of the other
/// ("bak" / "bake", "garden" / "gardener"), or a 1-character typo on a 5+ character stem,
/// but not when a short word merely starts a longer, different one ("car" / "cardamom").
fn stems_close(a: &str, b: &str) -> bool {
    let (short, long) = if a.len() <= b.len() { (a, b) } else { (b, a) };
    if short.len() >= 3 && long.starts_with(short) && long.len() - short.len() <= 3 {
        return true;
    }
    edit_distance_at_most_one(a, b)
}

fn stems_are_synonyms(a: &str, b: &str) -> bool {
    SYNONYM_GROUPS
        .iter()
        .any(|g| g.contains(&a) && g.contains(&b))
}

fn stems_match(a: &str, b: &str) -> bool {
    a == b || stems_close(a, b) || stems_are_synonyms(a, b)
}

fn has_any(tokens: &[String], list: &[&str]) -> bool {
    tokens.iter().any(|t| list.contains(&t.as_str()))
}

fn extract_numbers(text: &str) -> HashSet<String> {
    text.split(|c: char| !c.is_alphanumeric() && c != ':')
        .filter(|tok| tok.chars().any(|c| c.is_ascii_digit()))
        .map(|tok| tok.to_ascii_lowercase())
        .collect()
}

fn extract_days(tokens: &[String]) -> HashSet<String> {
    tokens
        .iter()
        .map(|t| simple_stem(t))
        .filter(|t| DAYS_OF_WEEK.contains(&t.as_str()))
        .collect()
}

fn passage_recency_hint(a: &Passage, b: &Passage) -> String {
    let a_name = a
        .note_title
        .as_deref()
        .map(|t| format!("'{t}'"))
        .unwrap_or_else(|| "the first note".to_string());
    let b_name = b
        .note_title
        .as_deref()
        .map(|t| format!("'{t}'"))
        .unwrap_or_else(|| "the second note".to_string());

    if a.confirmed_at > b.confirmed_at {
        format!(" {a_name} ({}) is newer than {b_name} ({}).", a.age_text, b.age_text)
    } else if b.confirmed_at > a.confirmed_at {
        format!(" {b_name} ({}) is newer than {a_name} ({}).", b.age_text, a.age_text)
    } else {
        String::new()
    }
}

fn detect_disagreements(passages: &[Passage]) -> Vec<Disagreement> {
    let mut disagreements = Vec::new();
    for i in 0..passages.len() {
        for j in (i + 1)..passages.len() {
            let a = &passages[i];
            let b = &passages[j];

            // Two sections of the exact same note rarely "disagree" unless they truly conflict on polarity;
            // avoid flagging normal multi-step lists inside one note for different numbers!
            let same_note = match (&a.note_path, &b.note_path) {
                (Some(pa), Some(pb)) => pa == pb,
                _ => false,
            };

            let a_raw_tokens = crate::embedding::tokenize(&a.quote);
            let b_raw_tokens = crate::embedding::tokenize(&b.quote);

            let a_stems: HashSet<String> = content_terms(&a.quote)
                .into_iter()
                .map(|t| simple_stem(&t))
                .collect();
            let b_stems: HashSet<String> = content_terms(&b.quote)
                .into_iter()
                .map(|t| simple_stem(&t))
                .collect();

            let shared_stems: Vec<&String> = a_stems.intersection(&b_stems).collect();
            if shared_stems.is_empty() {
                continue;
            }

            let newer_hint = passage_recency_hint(a, b);

            // 1. Polarity conflict (one positive/affirmative, one negative/avoidant on same topic)
            let a_neg = has_any(&a_raw_tokens, NEGATION_WORDS);
            let b_neg = has_any(&b_raw_tokens, NEGATION_WORDS);
            let a_pos = has_any(&a_raw_tokens, POSITIVE_WORDS);
            let b_pos = has_any(&b_raw_tokens, POSITIVE_WORDS);

            if !same_note && (a_neg != b_neg) && (a_pos || b_pos || shared_stems.len() >= 2) {
                disagreements.push(Disagreement {
                    summary: format!(
                        "These two notes seem to pull in opposite directions — check which one is still true.{newer_hint}"
                    ),
                    memory_a_id: a.memory_id.clone(),
                    memory_a_quote: a.quote.clone(),
                    memory_a_label: a.plain_label.clone(),
                    memory_b_id: b.memory_id.clone(),
                    memory_b_quote: b.quote.clone(),
                    memory_b_label: b.plain_label.clone(),
                });
                continue;
            }

            if same_note {
                continue;
            }

            // 2. Conflicting days of week on the same subject
            let a_days = extract_days(&a_raw_tokens);
            let b_days = extract_days(&b_raw_tokens);
            if !a_days.is_empty()
                && !b_days.is_empty()
                && a_days.is_disjoint(&b_days)
                && shared_stems.len() >= 2
            {
                disagreements.push(Disagreement {
                    summary: format!(
                        "These two notes list different days for the same topic.{newer_hint}"
                    ),
                    memory_a_id: a.memory_id.clone(),
                    memory_a_quote: a.quote.clone(),
                    memory_a_label: a.plain_label.clone(),
                    memory_b_id: b.memory_id.clone(),
                    memory_b_quote: b.quote.clone(),
                    memory_b_label: b.plain_label.clone(),
                });
                continue;
            }

            // 3. Conflicting numbers/times on closely overlapping notes (>= 3 shared stems)
            let a_nums = extract_numbers(&a.quote);
            let b_nums = extract_numbers(&b.quote);
            if !a_nums.is_empty() && !b_nums.is_empty() && a_nums != b_nums && shared_stems.len() >= 3 {
                disagreements.push(Disagreement {
                    summary: format!(
                        "These two notes have different numbers or times for the same detail.{newer_hint}"
                    ),
                    memory_a_id: a.memory_id.clone(),
                    memory_a_quote: a.quote.clone(),
                    memory_a_label: a.plain_label.clone(),
                    memory_b_id: b.memory_id.clone(),
                    memory_b_quote: b.quote.clone(),
                    memory_b_label: b.plain_label.clone(),
                });
                continue;
            }

            // 4. Conflicting proper names or locations on singular relations ("lives in X", "is named X")
            let a_lc = a.quote.to_ascii_lowercase();
            let b_lc = b.quote.to_ascii_lowercase();
            let shares_exclusive_relation = EXCLUSIVE_VALUE_RELATIONS
                .iter()
                .any(|rel| a_lc.contains(rel) && b_lc.contains(rel));
            if shares_exclusive_relation && shared_stems.len() >= 2 {
                let a_names = extract_proper_name_stems(&a.quote);
                let b_names = extract_proper_name_stems(&b.quote);
                let a_only: Vec<_> = a_names.difference(&b_names).collect();
                let b_only: Vec<_> = b_names.difference(&a_names).collect();
                if !a_only.is_empty() && !b_only.is_empty() {
                    disagreements.push(Disagreement {
                        summary: format!(
                            "These two notes give different names or places for the same detail.{newer_hint}"
                        ),
                        memory_a_id: a.memory_id.clone(),
                        memory_a_quote: a.quote.clone(),
                        memory_a_label: a.plain_label.clone(),
                        memory_b_id: b.memory_id.clone(),
                        memory_b_quote: b.quote.clone(),
                        memory_b_label: b.plain_label.clone(),
                    });
                }
            }
        }
    }
    disagreements
}

fn compute_confidence(
    passages: &[Passage],
    disagreements: &[Disagreement],
    not_found: &Option<NotFoundInfo>,
    top_score: f32,
) -> Confidence {
    if passages.is_empty() {
        return Confidence::Low;
    }
    let has_green = passages.iter().any(|p| p.trust_label == TrustLabel::Green);
    if !disagreements.is_empty() {
        return if has_green {
            Confidence::Medium
        } else {
            Confidence::Low
        };
    }
    if not_found.is_some() {
        // Part of the question isn't covered, so the passages are only related.
        return Confidence::Low;
    }
    if has_green && top_score >= 0.45 {
        Confidence::High
    } else if top_score >= 0.25 {
        Confidence::Medium
    } else {
        Confidence::Low
    }
}

fn build_suggested_ai_line(
    passages: &[Passage],
    disagreements: &[Disagreement],
    not_found: &Option<NotFoundInfo>,
) -> Option<String> {
    if passages.is_empty() {
        return Some(
            "I don't know that yet. Tell me what you'd like me to remember, and I'll save it to your notebook."
                .to_string(),
        );
    }
    if !disagreements.is_empty() {
        return Some(
            "I found two notes that disagree a little. Tell me which one is right and I'll set the old one aside."
                .to_string(),
        );
    }
    if not_found.is_some() {
        return Some(
            "I don't know that part yet. I found a related note, but it may not be what you asked about. Want to tell me?"
                .to_string(),
        );
    }
    if let Some(first) = passages.first() {
        if first.trust_label == TrustLabel::Yellow {
            return Some(
                "I think this is still true, though it's an older note. Let me know if you want me to confirm it!"
                    .to_string(),
            );
        }
        return Some(format!(
            "I checked your notebook ({}). Next time you can just ask me to pick up right where we left off.",
            first.plain_label
        ));
    }
    None
}
