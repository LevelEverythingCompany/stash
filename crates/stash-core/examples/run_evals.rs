use std::collections::BTreeMap;
use std::env;
use std::fs;
use std::path::PathBuf;

use chrono::{Duration, Utc};
use serde::Deserialize;
use stash_core::{Confidence, Notebook, SearchMode, TrustLabel};

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct EvalMemory {
    text: String,
    #[serde(default = "default_source")]
    source: String,
    #[serde(default)]
    days_ago: i64,
    #[serde(default = "default_label")]
    label: String,
    replaces_index: Option<usize>,
}

fn default_source() -> String {
    "Direct note".to_string()
}

fn default_label() -> String {
    "green".to_string()
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct EvalMistake {
    topic: String,
    helper: String,
    what_happened: String,
    what_to_do_instead: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct EvalExpect {
    #[serde(default)]
    must_include_substrings: Vec<String>,
    #[serde(default)]
    must_exclude_substrings: Vec<String>,
    expect_empty_passages: Option<bool>,
    expect_not_found: Option<bool>,
    #[serde(default)]
    expect_missing_topics_include: Vec<String>,
    expect_disagreement: Option<bool>,
    expect_top_label: Option<String>,
    #[serde(default)]
    expect_confidence: Vec<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct EvalCase {
    id: String,
    category: String,
    description: String,
    memories: Vec<EvalMemory>,
    #[serde(default)]
    mistakes: Vec<EvalMistake>,
    question: String,
    expect: EvalExpect,
}

fn confidence_str(c: Confidence) -> &'static str {
    match c {
        Confidence::High => "high",
        Confidence::Medium => "medium",
        Confidence::Low => "low",
    }
}

fn label_str(l: TrustLabel) -> &'static str {
    match l {
        TrustLabel::Green => "green",
        TrustLabel::Yellow => "yellow",
        TrustLabel::Grey => "grey",
    }
}

fn main() {
    let cases_path = env::args()
        .nth(1)
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("evals").join("cases.json"));

    let raw = fs::read_to_string(&cases_path)
        .unwrap_or_else(|e| panic!("failed to read {}: {e}", cases_path.display()));
    let cases: Vec<EvalCase> = serde_json::from_str(&raw)
        .unwrap_or_else(|e| panic!("failed to parse {}: {e}", cases_path.display()));

    let now = Utc::now();
    let mut passed = 0usize;
    let mut failures: Vec<(String, String, Vec<String>)> = Vec::new();
    let mut by_category: BTreeMap<String, (usize, usize)> = BTreeMap::new();

    for case in &cases {
        let nb = Notebook::open_in_memory().expect("in-memory notebook");
        let mut saved_ids: Vec<String> = Vec::new();

        for mem in &case.memories {
            let at = now - Duration::days(mem.days_ago.max(0));
            let label = match mem.label.to_ascii_lowercase().as_str() {
                "yellow" => TrustLabel::Yellow,
                _ => TrustLabel::Green,
            };
            let replaces_id = mem.replaces_index.map(|idx| saved_ids[idx].clone());
            let saved = nb
                .remember_with_label(&mem.text, &mem.source, label, replaces_id, at)
                .expect("seed eval memory");
            saved_ids.push(saved.id);
        }

        for m in &case.mistakes {
            nb.log_mistake_at(
                &m.topic,
                &m.helper,
                &m.what_happened,
                &m.what_to_do_instead,
                now,
            )
            .expect("seed eval mistake");
        }

        let res = nb
            .ask_with_options(&case.question, SearchMode::Hybrid, now)
            .expect("ask eval question");

        let mut reasons = Vec::new();

        if let Some(want_empty) = case.expect.expect_empty_passages {
            if want_empty && !res.passages.is_empty() {
                reasons.push(format!(
                    "expected 0 passages, got {}: {:?}",
                    res.passages.len(),
                    res.passages.iter().map(|p| &p.quote).collect::<Vec<_>>()
                ));
            } else if !want_empty && res.passages.is_empty() {
                reasons.push("expected at least 1 passage, got 0".to_string());
            }
        }

        for needle in &case.expect.must_include_substrings {
            let needle_lc = needle.to_lowercase();
            let hit = res
                .passages
                .iter()
                .any(|p| p.quote.to_lowercase().contains(&needle_lc));
            if !hit {
                reasons.push(format!(
                    "missing expected quote substring {:?} in passages {:?}",
                    needle,
                    res.passages.iter().map(|p| &p.quote).collect::<Vec<_>>()
                ));
            }
        }

        for banned in &case.expect.must_exclude_substrings {
            let banned_lc = banned.to_lowercase();
            if let Some(bad) = res
                .passages
                .iter()
                .find(|p| p.quote.to_lowercase().contains(&banned_lc))
            {
                reasons.push(format!(
                    "included forbidden substring {:?} via passage {:?}",
                    banned, bad.quote
                ));
            }
        }

        if let Some(want_nf) = case.expect.expect_not_found {
            if want_nf && res.not_found.is_none() {
                reasons.push("expected Grey not_found, but not_found was None".to_string());
            } else if !want_nf && res.not_found.is_some() {
                reasons.push(format!(
                    "expected not_found == None, got {:?}",
                    res.not_found.as_ref().map(|n| &n.missing_topics)
                ));
            }
        }

        for topic in &case.expect.expect_missing_topics_include {
            let topic_lc = topic.to_lowercase();
            let present = res
                .not_found
                .as_ref()
                .map(|nf| {
                    nf.missing_topics
                        .iter()
                        .any(|t| t.to_lowercase() == topic_lc)
                })
                .unwrap_or(false);
            if !present {
                reasons.push(format!(
                    "expected missing_topics to include {:?}, got {:?}",
                    topic,
                    res.not_found.as_ref().map(|nf| &nf.missing_topics)
                ));
            }
        }

        if let Some(want_dis) = case.expect.expect_disagreement {
            if want_dis && res.disagreements.is_empty() {
                reasons.push("expected disagreement to be detected, got none".to_string());
            } else if !want_dis && !res.disagreements.is_empty() {
                reasons.push(format!(
                    "expected no disagreement, got {:?}",
                    res.disagreements.iter().map(|d| &d.summary).collect::<Vec<_>>()
                ));
            }
        }

        if let Some(ref want_label) = case.expect.expect_top_label {
            match res.passages.first() {
                Some(top) => {
                    let got = label_str(top.trust_label);
                    if got != want_label.to_ascii_lowercase() {
                        reasons.push(format!(
                            "expected top passage label {:?}, got {:?}",
                            want_label, got
                        ));
                    }
                }
                None => reasons.push(format!(
                    "expected top passage label {:?}, but no passages returned",
                    want_label
                )),
            }
        }

        if !case.expect.expect_confidence.is_empty() {
            let got = confidence_str(res.confidence);
            if !case
                .expect
                .expect_confidence
                .iter()
                .any(|c| c.eq_ignore_ascii_case(got))
            {
                reasons.push(format!(
                    "expected confidence in {:?}, got {:?}",
                    case.expect.expect_confidence, got
                ));
            }
        }

        let entry = by_category.entry(case.category.clone()).or_insert((0, 0));
        entry.1 += 1;
        if reasons.is_empty() {
            passed += 1;
            entry.0 += 1;
        } else {
            failures.push((
                case.id.clone(),
                format!("[{}] {} — Q: {:?}", case.category, case.description, case.question),
                reasons,
            ));
        }
    }

    let total = cases.len();
    let pct = if total == 0 {
        0.0
    } else {
        (passed as f64 / total as f64) * 100.0
    };

    println!("====================================================");
    println!("Stash Librarian Quality Eval");
    println!("Cases: {total} | Passed: {passed} | Failed: {} | Pass rate: {pct:.1}%", failures.len());
    println!("----------------------------------------------------");
    for (cat, (ok, count)) in &by_category {
        let cat_pct = (*ok as f64 / *count as f64) * 100.0;
        println!("  {cat:<18} {ok:>2}/{count:<2} ({cat_pct:>5.1}%)");
    }
    println!("====================================================");

    if !failures.is_empty() {
        println!("\nFAILURES ({}):", failures.len());
        for (id, header, reasons) in &failures {
            println!("- {id}: {header}");
            for r in reasons {
                println!("    * {r}");
            }
        }
        std::process::exit(1);
    }
}
