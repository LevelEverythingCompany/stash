//! Runs the team quality checks (why_did_we, watch_out, check_facts) from a JSON case file.
//!
//!   cargo run --release -p stash-core --example run_team_evals -- evals/team-holdout.json
//!
//! Each case gets its own empty notebook in a temporary folder. Notes are written as Markdown
//! files and their file time is set to the note's `updated:` date, so the notebook sees them as
//! last touched then. The text checked is exactly what an AI is shown.

use std::env;
use std::fs;
use std::path::PathBuf;
use std::time::SystemTime;

use chrono::{DateTime, Utc};
use serde::Deserialize;
use stash_core::{Actor, Notebook};
use tempfile::TempDir;

#[derive(Deserialize)]
struct CaseFile {
    cases: Vec<Case>,
}

#[derive(Deserialize)]
struct Note {
    path: String,
    content: String,
}

#[derive(Deserialize)]
struct Handoff {
    from: String,
    to: String,
    topic: String,
    summary: String,
    next_step: String,
    created: String,
}

#[derive(Deserialize)]
struct DoNotSeed {
    project: String,
    rule: String,
    reason: String,
    status: String,
}

#[derive(Deserialize)]
struct MistakeSeed {
    topic: String,
    helper: String,
    what_happened: String,
    what_to_do_instead: String,
}

#[derive(Deserialize)]
struct ClaimSeed {
    text: String,
    project: Option<String>,
    status: String,
    evidence: Option<String>,
    created: Option<String>,
}

#[derive(Deserialize)]
struct Call {
    tool: String,
    question: Option<String>,
    project: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Case {
    id: String,
    now: String,
    #[serde(default)]
    notes: Vec<Note>,
    #[serde(default)]
    handoffs: Vec<Handoff>,
    #[serde(default, alias = "do_nots")]
    do_nots: Vec<DoNotSeed>,
    #[serde(default)]
    mistakes: Vec<MistakeSeed>,
    #[serde(default)]
    claims: Vec<ClaimSeed>,
    call: Call,
    #[serde(default)]
    expect_contains: Vec<String>,
    #[serde(default)]
    expect_not_contains: Vec<String>,
    #[serde(default)]
    expect_order: Vec<String>,
}

fn parse_time(raw: &str) -> DateTime<Utc> {
    DateTime::parse_from_rfc3339(raw)
        .expect("case times must be RFC 3339")
        .with_timezone(&Utc)
}

fn updated_from_frontmatter(content: &str) -> Option<DateTime<Utc>> {
    content
        .lines()
        .take_while(|l| !l.starts_with("# "))
        .find_map(|l| l.strip_prefix("updated:"))
        .and_then(|v| DateTime::parse_from_rfc3339(v.trim()).ok())
        .map(|d| d.with_timezone(&Utc))
}

fn run_case(case: &Case) -> Result<String, String> {
    let dir = TempDir::new().map_err(|e| e.to_string())?;
    let nb = Notebook::open_in_dir(dir.path()).map_err(|e| e.to_string())?;
    let now = parse_time(&case.now);
    let notes_dir: PathBuf = nb.notes_dir();
    for n in &case.notes {
        let path = notes_dir.join(&n.path);
        fs::create_dir_all(path.parent().unwrap()).map_err(|e| e.to_string())?;
        fs::write(&path, &n.content).map_err(|e| e.to_string())?;
        if let Some(updated) = updated_from_frontmatter(&n.content) {
            let f = fs::File::options().write(true).open(&path).map_err(|e| e.to_string())?;
            f.set_modified(SystemTime::from(updated)).map_err(|e| e.to_string())?;
        }
    }
    nb.sync_notes_index_incremental().map_err(|e| e.to_string())?;
    for h in &case.handoffs {
        nb.add_handoff_note_at(&h.from, &h.to, &h.topic, &h.summary, &h.next_step, parse_time(&h.created))
            .map_err(|e| e.to_string())?;
    }
    for m in &case.mistakes {
        nb.log_mistake_at(&m.topic, &m.helper, &m.what_happened, &m.what_to_do_instead, now)
            .map_err(|e| e.to_string())?;
    }
    for d in &case.do_nots {
        let actor = if d.status == "active" {
            Actor::User
        } else {
            Actor::Helper(nb.touch_helper_at("Eval helper", now).map_err(|e| e.to_string())?)
        };
        let made = nb.add_do_not_at(&actor, &d.project, &d.rule, &d.reason, now).map_err(|e| e.to_string())?;
        if d.status == "rejected" {
            nb.user_decide_do_not_at(&made.id, false, now).map_err(|e| e.to_string())?;
        }
    }
    for c in &case.claims {
        let made = nb
            .add_claim_at(&Actor::User, &c.text, c.project.as_deref(), None, c.created.as_deref().map(parse_time).unwrap_or(now))
            .map_err(|e| e.to_string())?;
        if c.status != "needs_proof" {
            nb.user_set_claim_status_at(&made.id, &c.status, c.evidence.as_deref(), now)
                .map_err(|e| e.to_string())?;
        }
    }

    let out = match case.call.tool.as_str() {
        "why_did_we" => {
            let q = case.call.question.as_deref().unwrap_or("");
            Notebook::render_why(&nb.why_did_we_at(q, now).map_err(|e| e.to_string())?)
        }
        "watch_out" => {
            let p = case.call.project.as_deref().unwrap_or("");
            Notebook::render_watch_out(&nb.watch_out_at(p, now).map_err(|e| e.to_string())?)
        }
        "check_facts" => Notebook::render_fact_findings(
            &nb.check_facts_at(case.call.project.as_deref(), None, now)
                .map_err(|e| e.to_string())?,
        ),
        other => return Err(format!("unknown tool {other}")),
    };
    Ok(out)
}

fn main() {
    let path = env::args().nth(1).unwrap_or_else(|| "evals/team-cases.json".to_string());
    let raw = fs::read_to_string(&path).unwrap_or_else(|e| panic!("can't read {path}: {e}"));
    let file: CaseFile = serde_json::from_str(&raw).expect("valid case file");
    let mut passed = 0;
    for case in &file.cases {
        let mut problems = Vec::new();
        match run_case(case) {
            Err(e) => problems.push(format!("error: {e}")),
            Ok(out) => {
                let lower = out.to_lowercase();
                for want in &case.expect_contains {
                    if !lower.contains(&want.to_lowercase()) {
                        problems.push(format!("missing \"{want}\""));
                    }
                }
                for bad in &case.expect_not_contains {
                    if lower.contains(&bad.to_lowercase()) {
                        problems.push(format!("should not contain \"{bad}\""));
                    }
                }
                let mut last = 0usize;
                for item in &case.expect_order {
                    match lower[last..].find(&item.to_lowercase()) {
                        Some(i) => last += i + item.len(),
                        None => problems.push(format!("out of order or missing: \"{item}\"")),
                    }
                }
                if !problems.is_empty() {
                    problems.push(format!("output was:\n{out}"));
                }
            }
        }
        if problems.is_empty() {
            passed += 1;
            println!("PASS {}", case.id);
        } else {
            println!("FAIL {}\n  {}", case.id, problems.join("\n  "));
        }
    }
    println!("\nTeam checks: {passed}/{} passed ({path})", file.cases.len());
    if passed != file.cases.len() {
        std::process::exit(1);
    }
}
