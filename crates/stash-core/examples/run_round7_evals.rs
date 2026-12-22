//! Runs the round 7 quality checks (secret masking, privacy labels, capture, skills, errands)
//! from a JSON case file.
//!
//!   cargo run --release -p stash-core --example run_round7_evals -- evals/round7-holdout.json
//!
//! Each case gets its own empty notebook in a temporary folder. For the AI view, the text
//! checked is what an AI is shown: the same masking stash-mcp applies to every reply.
//! Placeholders such as {{FAKE_OPENAI_KEY}} are turned into made-up keys here, at run time, so
//! no key-shaped text is ever stored in the repo.

use std::env;
use std::fs;
use std::path::Path;
use std::time::Duration;

use chrono::{Duration as ChronoDuration, Utc};
use serde::Deserialize;
use stash_core::secrets::mask_secrets;
use stash_core::{format_skill_for_ai, format_skills_for_ai, hidden_notes_line, Actor, NoteFilter, Notebook};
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
struct WriteFile {
    path: String,
    #[serde(default)]
    content: Option<String>,
    #[serde(default)]
    repeat: Option<String>,
    #[serde(default)]
    times: Option<usize>,
}

#[derive(Deserialize)]
struct Step {
    #[serde(default)]
    write: Vec<WriteFile>,
}

#[derive(Deserialize)]
struct SkillSeed {
    name: String,
    description: String,
    instructions: String,
    by: String,
}

#[derive(Deserialize)]
struct ProjectSeed {
    name: String,
    #[serde(default)]
    goal: String,
    #[serde(default)]
    next_step: String,
}

#[derive(Deserialize)]
struct DoNotSeed {
    project: String,
    rule: String,
    reason: String,
    status: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Case {
    id: String,
    kind: String,
    #[serde(default)]
    text: String,
    #[serde(default)]
    view: Option<String>,
    #[serde(default)]
    notes: Vec<Note>,
    #[serde(default)]
    question: String,
    #[serde(default)]
    steps: Vec<Step>,
    #[serde(default)]
    skills: Vec<SkillSeed>,
    #[serde(default)]
    call: String,
    #[serde(default)]
    projects: Vec<ProjectSeed>,
    #[serde(default, alias = "do_nots")]
    do_nots: Vec<DoNotSeed>,
    #[serde(default)]
    request: String,
    #[serde(default)]
    expect_contains: Vec<String>,
    #[serde(default)]
    expect_not_contains: Vec<String>,
}

/// Made-up keys, built from pieces so the repo's secret guard never sees a whole one.
fn expand(text: &str) -> String {
    let openai = format!("{}{}{}", "sk-", "proj", "R7fakeABCDEFGHIJKLMNOPqrstuvwx123456");
    let aws = format!("{}{}{}", "AK", "IA", "R7FAKEEXAMPLE001");
    let pem = format!(
        "{}{}\n{}{}\n{}\n{}{}",
        "-----BEGIN ",
        "PRIVATE KEY-----",
        "MIIEvQ",
        "IBADANBgkqhkiG9w0BAQEFAASCBKcwggSjAgEAAoIBAQCfakefakefake",
        "fakefakefakefakefakefakefakefakefakefakefakefakefakefake",
        "-----END ",
        "PRIVATE KEY-----"
    );
    let github = format!("{}{}{}", "gh", "p_", "R7fakeTokenABCDEFGHIJKLMNOPQRSTUVWX12");
    text.replace("{{FAKE_OPENAI_KEY}}", &openai)
        .replace("{{FAKE_AWS_KEY}}", &aws)
        .replace("{{FAKE_PEM_BLOCK}}", &pem)
        .replace("{{FAKE_GITHUB_TOKEN}}", &github)
}

fn write_notes(nb: &Notebook, notes: &[Note], projects: &[ProjectSeed]) {
    for n in notes {
        let mut content = expand(&n.content);
        if let Some(p) = projects.iter().find(|p| n.path == format!("Projects/{}/Overview.md", p.name)) {
            if let Some(rest) = content.strip_prefix("---\n") {
                content = format!("---\ngoal: {}\nnext_step: {}\n{rest}", p.goal, p.next_step);
            }
        }
        let path = nb.notes_dir().join(&n.path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, content).unwrap();
    }
    nb.sync_notes_index_incremental().unwrap();
}

fn count_files(dir: &Path) -> usize {
    let Ok(rd) = fs::read_dir(dir) else { return 0 };
    rd.flatten()
        .map(|e| if e.path().is_dir() { count_files(&e.path()) } else { 1 })
        .sum()
}

fn ask_text(nb: &Notebook, question: &str) -> Result<String, String> {
    let res = nb.ask(question).map_err(|e| e.to_string())?;
    let mut lines = Vec::new();
    for p in &res.passages {
        let notice = p.privacy_notice.as_deref().map(|n| format!(" [{n}]")).unwrap_or_default();
        lines.push(format!("\"{}\" ({}){notice}", p.quote, p.source));
    }
    if let Some(nf) = &res.not_found {
        lines.push(nf.message.clone());
    }
    if res.hidden_for_privacy > 0 {
        lines.push(hidden_notes_line(res.hidden_for_privacy));
    }
    Ok(lines.join("\n"))
}

fn run_case(case: &Case) -> Result<String, String> {
    let dir = TempDir::new().map_err(|e| e.to_string())?;
    let nb = Notebook::open_in_dir(dir.path()).map_err(|e| e.to_string())?;
    let now = Utc::now();
    let ai_view = case.view.as_deref() != Some("app");
    match case.kind.as_str() {
        "mask" => Ok(mask_secrets(&expand(&case.text)).0),
        "ask" => {
            write_notes(&nb, &case.notes, &[]);
            nb.set_ai_view(ai_view);
            let text = ask_text(&nb, &case.question)?;
            Ok(if ai_view { mask_secrets(&text).0 } else { text })
        }
        "capture" => {
            let inbox = nb.capture_folder().map_err(|e| e.to_string())?.0;
            fs::create_dir_all(&inbox).map_err(|e| e.to_string())?;
            let mut out = Vec::new();
            for (i, step) in case.steps.iter().enumerate() {
                for w in &step.write {
                    let path = inbox.join(&w.path);
                    fs::create_dir_all(path.parent().unwrap()).map_err(|e| e.to_string())?;
                    let body = match (&w.content, &w.repeat) {
                        (Some(c), _) => expand(c),
                        (None, Some(r)) => r.repeat(w.times.unwrap_or(1)),
                        _ => String::new(),
                    };
                    fs::write(&path, body).map_err(|e| e.to_string())?;
                }
                std::thread::sleep(Duration::from_millis(30));
                let r = nb
                    .file_capture_inbox_at(now + ChronoDuration::minutes(10 * i as i64))
                    .map_err(|e| e.to_string())?;
                out.push(format!(
                    "step {}: new {}, new versions {}, unchanged {}, skipped {}",
                    i + 1,
                    r.new_notes,
                    r.new_versions,
                    r.unchanged,
                    r.skipped
                ));
            }
            let mut notes = nb.list_notes(NoteFilter::All, None, None, None).map_err(|e| e.to_string())?;
            notes.retain(|n| n.path.starts_with("Inbox/"));
            notes.sort_by(|a, b| a.path.cmp(&b.path));
            for n in notes {
                let mut line = format!(
                    "{} | {} | {} | {}",
                    n.path,
                    n.title,
                    n.trust.as_frontmatter_str(),
                    n.privacy.as_frontmatter_str()
                );
                if let Some(r) = n.replaced_by.as_deref().filter(|r| !r.is_empty()) {
                    line.push_str(&format!(" | replaced by {r}"));
                }
                out.push(line);
            }
            out.push(format!("inbox files kept: {}", count_files(&inbox)));
            Ok(out.join("\n"))
        }
        "skills" => {
            for s in &case.skills {
                if s.by == "ai" {
                    nb.propose_skill_at(&s.name, &s.description, &s.instructions, Some("Helper-A"), now)
                        .map_err(|e| e.to_string())?;
                } else {
                    nb.save_skill_at(&s.name, &s.description, &s.instructions, now).map_err(|e| e.to_string())?;
                }
            }
            let mut out = Vec::new();
            for part in case.call.split('+') {
                if part == "list" {
                    out.push(format_skills_for_ai(&nb.list_skills_for_ai().map_err(|e| e.to_string())?));
                } else if let Some(name) = part.strip_prefix("use:") {
                    match nb.get_skill(name, true) {
                        Ok(doc) => out.push(format_skill_for_ai(&doc)),
                        Err(e) => out.push(e.to_string()),
                    }
                }
            }
            Ok(mask_secrets(&out.join("\n")).0)
        }
        "errand" => {
            write_notes(&nb, &case.notes, &case.projects);
            for p in &case.projects {
                if !case.notes.iter().any(|n| n.path == format!("Projects/{}/Overview.md", p.name)) {
                    nb.save_project_overview_at(&p.name, &p.goal, "active", &p.next_step, None, now)
                        .map_err(|e| e.to_string())?;
                }
            }
            for d in &case.do_nots {
                let made = nb
                    .add_do_not_at(&Actor::User, &d.project, &d.rule, &d.reason, now)
                    .map_err(|e| e.to_string())?;
                if d.status != "active" {
                    nb.user_decide_do_not_at(&made.id, false, now).map_err(|e| e.to_string())?;
                }
            }
            nb.set_ai_view(true);
            let res = nb.errand_at(&case.request, None, now).map_err(|e| e.to_string())?;
            Ok(mask_secrets(&res.text).0)
        }
        other => Err(format!("unknown case kind '{other}'")),
    }
}

fn main() {
    let path = env::args().nth(1).unwrap_or_else(|| "evals/round7-cases.json".to_string());
    let raw = fs::read_to_string(&path).unwrap_or_else(|e| panic!("can't read {path}: {e}"));
    let file: CaseFile = serde_json::from_str(&raw).unwrap_or_else(|e| panic!("bad case file {path}: {e}"));
    let mut passed = 0;
    let mut failed: Vec<String> = Vec::new();
    for case in &file.cases {
        match run_case(case) {
            Ok(text) => {
                let missing: Vec<String> = case
                    .expect_contains
                    .iter()
                    .map(|e| expand(e))
                    .filter(|e| !text.contains(e.as_str()))
                    .collect();
                let present: Vec<String> = case
                    .expect_not_contains
                    .iter()
                    .map(|e| expand(e))
                    .filter(|e| text.contains(e.as_str()))
                    .collect();
                if missing.is_empty() && present.is_empty() {
                    passed += 1;
                } else {
                    failed.push(format!(
                        "{} [{}]\n  missing: {:?}\n  should not contain: {:?}\n  got: {}",
                        case.id,
                        case.kind,
                        missing,
                        present,
                        text.replace('\n', "\n       ")
                    ));
                }
            }
            Err(e) => failed.push(format!("{} [{}]\n  error: {e}", case.id, case.kind)),
        }
    }
    for f in &failed {
        println!("FAIL {f}\n");
    }
    println!(
        "Cases: {} | Passed: {} | Failed: {}",
        file.cases.len(),
        passed,
        failed.len()
    );
    if !failed.is_empty() {
        std::process::exit(1);
    }
}
