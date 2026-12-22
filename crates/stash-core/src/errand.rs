//! Errands (round 7): one call does a common job, and its first line says what it ran.

use chrono::{DateTime, Utc};
use rusqlite::params;
use serde::{Deserialize, Serialize};

use crate::error::Result;
use crate::models::TrustLabel;
use crate::storage::{check_max_chars, Notebook};

pub const MAX_ERRAND_CHARS: usize = 500;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ErrandKind {
    UpToSpeed,
    BeforeChange,
    IsItDone,
    WhyDidWe,
    WhoIsOn,
    WrapUp,
    Ask,
}

impl ErrandKind {
    pub fn ran_label(self) -> &'static str {
        match self {
            ErrandKind::UpToSpeed => "get up to speed",
            ErrandKind::BeforeChange => "before you change",
            ErrandKind::IsItDone => "is it done",
            ErrandKind::WhyDidWe => "why did we",
            ErrandKind::WhoIsOn => "who is on",
            ErrandKind::WrapUp => "wrap up",
            ErrandKind::Ask => "ask",
        }
    }

    fn needs_project(self) -> bool {
        matches!(
            self,
            ErrandKind::UpToSpeed | ErrandKind::BeforeChange | ErrandKind::IsItDone | ErrandKind::WrapUp
        )
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ErrandResult {
    pub kind: ErrandKind,
    pub project: Option<String>,
    pub text: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProjectReference {
    pub note_path: String,
    pub note_title: String,
    pub section: String,
    pub snippet: String,
}

/// Which job a request asks for, from its wording.
pub fn classify_errand(request: &str) -> ErrandKind {
    let r = format!(" {} ", request.to_lowercase().split_whitespace().collect::<Vec<_>>().join(" "));
    let has = |phrases: &[&str]| phrases.iter().any(|p| r.contains(p));
    if has(&[" before i change ", " before i edit ", " before changing ", " about to change ", " before i touch ", " before you change "]) {
        ErrandKind::BeforeChange
    } else if has(&[" up to speed ", " catch me up ", " pick up ", " pick back up ", " where was i ", " where did we leave "]) {
        ErrandKind::UpToSpeed
    } else if (has(&[" is it done", " done yet", " finished yet", " is the ", " are we done"])
        && has(&[" done", " finished"]))
        || (r.trim_start().starts_with("is ") && has(&[" done", " finished", " complete"]))
    {
        ErrandKind::IsItDone
    } else if has(&[" why did we ", " why do we ", " why did i ", " why was ", " why is "]) {
        ErrandKind::WhyDidWe
    } else if has(&[" who else is on", " who's on", " who is on", " who's working", " who is working", " anyone else working"]) {
        ErrandKind::WhoIsOn
    } else if has(&[" wrap up", " wrap-up", " end of session", " hand off", " handoff ", " finish for the day"]) {
        ErrandKind::WrapUp
    } else {
        ErrandKind::Ask
    }
}

fn snippet_around(text: &str, needle_lower: &str) -> String {
    let flat = text.split_whitespace().collect::<Vec<_>>().join(" ");
    let lower = flat.to_lowercase();
    let Some(pos) = lower.find(needle_lower) else {
        return flat.chars().take(160).collect();
    };
    let start = flat[..pos].char_indices().rev().nth(60).map(|(i, _)| i).unwrap_or(0);
    let tail: String = flat[start..].chars().take(180).collect();
    if start > 0 { format!("…{tail}") } else { tail }
}

impl Notebook {
    /// The longest known project name inside the request (ignoring case), or `given` if it names one.
    pub fn match_project_in(&self, request: &str, given: Option<&str>) -> Result<Option<String>> {
        let projects = self.list_projects()?;
        if let Some(g) = given.map(str::trim).filter(|g| !g.is_empty()) {
            if let Some(p) = projects.iter().find(|p| p.name.eq_ignore_ascii_case(g)) {
                return Ok(Some(p.name.clone()));
            }
        }
        let lower = request.to_lowercase();
        Ok(projects
            .into_iter()
            .filter(|p| !p.name.trim().is_empty() && lower.contains(&p.name.to_lowercase()))
            .max_by_key(|p| p.name.chars().count())
            .map(|p| p.name))
    }

    /// Notes outside the project that name it or link to it ("what refers to X").
    pub fn notes_referring_to_project_at(&self, project: &str, _now: DateTime<Utc>) -> Result<Vec<ProjectReference>> {
        let needle = project.trim();
        if needle.chars().count() < 3 {
            return Ok(Vec::new());
        }
        let like = format!("%{}%", needle.replace('\\', "\\\\").replace('%', "\\%").replace('_', "\\_"));
        let hide = self.ai_view() as i64;
        let mut stmt = self.conn.prepare(
            "SELECT n.rel_path, n.title, s.heading, s.content
             FROM note_sections s JOIN notes_index n ON n.rel_path = s.note_path
             WHERE (n.replaced_by IS NULL OR n.replaced_by = '')
               AND (n.project IS NULL OR n.project != ?1 COLLATE NOCASE)
               AND (s.content LIKE ?2 ESCAPE '\\' OR n.title LIKE ?2 ESCAPE '\\')
               AND (?3 = 0 OR COALESCE(n.privacy, 'normal') != 'needs-redaction')
             ORDER BY n.updated_at DESC
             LIMIT 40",
        )?;
        let rows = stmt
            .query_map(params![needle, like, hide], |r| {
                Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?, r.get::<_, String>(2)?, r.get::<_, String>(3)?))
            })?
            .collect::<std::result::Result<Vec<_>, _>>()?;
        let lower = needle.to_lowercase();
        let mut out: Vec<ProjectReference> = Vec::new();
        for (path, title, heading, content) in rows {
            if out.iter().any(|r| r.note_path == path) {
                continue;
            }
            out.push(ProjectReference {
                note_path: path,
                note_title: title,
                section: heading,
                snippet: snippet_around(&content, &lower),
            });
            if out.len() >= 10 {
                break;
            }
        }
        Ok(out)
    }

    pub fn errand_at(&self, request: &str, project: Option<&str>, now: DateTime<Utc>) -> Result<ErrandResult> {
        let request = request.trim();
        check_max_chars(request, "request", MAX_ERRAND_CHARS)?;
        let kind = classify_errand(request);
        let proj = self.match_project_in(request, project)?;

        if kind.needs_project() && proj.is_none() {
            let names: Vec<String> = self.list_projects()?.into_iter().map(|p| p.name).take(15).collect();
            let text = format!(
                "Ran: {} (no project matched)\nI couldn't tell which project you mean.{}",
                kind.ran_label(),
                if names.is_empty() {
                    " There are no projects in the notebook yet.".to_string()
                } else {
                    format!(" Projects in the notebook: {}. Try again with one of these names.", names.join(", "))
                }
            );
            return Ok(ErrandResult { kind, project: None, text });
        }

        let mut lines: Vec<String> = Vec::new();
        match kind {
            ErrandKind::UpToSpeed => {
                let p = proj.clone().unwrap_or_default();
                let detail = self.get_project_detail_at(&p, false, now)?;
                lines.push(format!("Ran: get up to speed on {} (project, latest handoff, watch out, proof)", detail.summary.name));
                lines.push(format!("PROJECT: {} (Status: {})", detail.summary.name, detail.summary.status));
                lines.push(format!("Goal: {}", if detail.summary.goal.is_empty() { "(not set yet)" } else { &detail.summary.goal }));
                lines.push(format!("Next step: {}", if detail.summary.next_step.is_empty() { "(not set yet)" } else { &detail.summary.next_step }));
                if detail.open_tasks.is_empty() {
                    lines.push("Open tasks: none right now.".into());
                } else {
                    lines.push(format!("Open tasks ({}):", detail.open_tasks.len()));
                    for t in detail.open_tasks.iter().take(10) {
                        lines.push(format!("- [ ] {} (in {})", t.text, t.note_title));
                    }
                }
                let changed = if detail.changed_since_last_view.is_empty() { &detail.newest_notes } else { &detail.changed_since_last_view };
                if !changed.is_empty() {
                    lines.push(if detail.changed_since_last_view.is_empty() { "Recent notes:".into() } else { "Changed since the user last looked:".into() });
                    for n in changed.iter().take(5) {
                        lines.push(format!("- {} ({}, {}, {})", n.title, n.path, n.plain_label, n.age_text));
                    }
                }
                if let Some(h) = self.latest_handoff_for_project_at(&p, now)? {
                    lines.push(format!("Latest handoff ({}, from {}): \"{}\" Next step: \"{}\"", h.age_text, h.from_helper, h.summary, h.next_step));
                }
                let w = self.watch_out_at(&p, now)?;
                let active_do_nots = w.do_nots.iter().filter(|d| d.status == "active").count();
                lines.push(format!(
                    "Watch out: {} do-not(s), {} past mistake(s). Run \"before I change {}\" before changing anything.",
                    active_do_nots,
                    w.mistakes.len(),
                    detail.summary.name
                ));
                let claims = self.list_claims_at(Some(&p), false, now)?;
                let proven = claims.iter().filter(|c| c.status == "proven").count();
                let unproven = claims.iter().filter(|c| c.status == "needs_proof").count();
                let disproved = claims.iter().filter(|c| c.status == "disproved").count();
                lines.push(format!("Proof: {proven} proven, {unproven} not proven yet, {disproved} disproved."));
            }
            ErrandKind::BeforeChange => {
                let p = proj.clone().unwrap_or_default();
                lines.push(format!("Ran: before you change {p} (watch out, what refers to it)"));
                let w = self.watch_out_at(&p, now)?;
                let do_nots: Vec<_> = w.do_nots.iter().filter(|d| d.status == "active").collect();
                if do_nots.is_empty() {
                    lines.push("Do-nots: none recorded.".into());
                } else {
                    lines.push("Do-nots (follow every one):".into());
                    for d in do_nots {
                        lines.push(format!("- {} Why: {}", d.rule, d.reason));
                    }
                }
                if !w.mistakes.is_empty() {
                    lines.push("Past mistakes (don't repeat):".into());
                    for m in w.mistakes.iter().take(8) {
                        lines.push(format!("- [{}] {} Instead: {}", m.topic, m.what_happened, m.what_to_do_instead));
                    }
                }
                if !w.disproved_claims.is_empty() {
                    lines.push("Shown to be wrong:".into());
                    for c in w.disproved_claims.iter().take(5) {
                        lines.push(format!("- {}", c.text));
                    }
                }
                let refs = self.notes_referring_to_project_at(&p, now)?;
                if refs.is_empty() {
                    lines.push("What refers to it: no notes outside the project mention it.".into());
                } else {
                    lines.push("What refers to it (notes outside the project that mention it; changes may affect these):".into());
                    for r in refs {
                        lines.push(format!("- {} ({}, section: {}): \"{}\"", r.note_title, r.note_path, r.section, r.snippet));
                    }
                }
            }
            ErrandKind::IsItDone => {
                let p = proj.clone().unwrap_or_default();
                let detail = self.get_project_detail_at(&p, false, now)?;
                lines.push(format!("Ran: is it done for {} (proof board, open tasks)", detail.summary.name));
                lines.push(format!("Status: {}", detail.summary.status));
                let claims = self.list_claims_at(Some(&p), false, now)?;
                for (status, heading) in [("proven", "Proven"), ("needs_proof", "Not proven yet"), ("disproved", "Disproved")] {
                    let group: Vec<_> = claims.iter().filter(|c| c.status == status).collect();
                    if !group.is_empty() {
                        lines.push(format!("{heading}:"));
                        for c in group.iter().take(10) {
                            lines.push(format!("- {}", c.text));
                        }
                    }
                }
                if claims.is_empty() {
                    lines.push("No claims recorded, so nothing is proven either way.".into());
                }
                if detail.open_tasks.is_empty() {
                    lines.push("Open tasks: none.".into());
                } else {
                    lines.push(format!("Open tasks ({}), so it isn't finished:", detail.open_tasks.len()));
                    for t in detail.open_tasks.iter().take(10) {
                        lines.push(format!("- [ ] {}", t.text));
                    }
                }
            }
            ErrandKind::WhyDidWe => {
                lines.push("Ran: why did we".into());
                let res = self.why_did_we_at(request, now)?;
                if res.decisions.is_empty() {
                    lines.push("I couldn't find a recorded decision about that. Ask the user rather than guessing.".into());
                }
                for d in res.decisions.iter().take(5) {
                    lines.push(format!("- {} ({}, {})", d.quote, d.where_from, d.date_text));
                }
            }
            ErrandKind::WhoIsOn => {
                lines.push("Ran: who is on".into());
                let list = self.who_is_on_at(now)?;
                let active: Vec<_> = list.iter().filter(|h| h.active).collect();
                if active.is_empty() {
                    lines.push("No other helpers are working right now.".into());
                }
                for h in active {
                    let what = match (&h.working_project, &h.working_on) {
                        (Some(p), Some(w)) => format!("on {p}: {w}"),
                        (None, Some(w)) => w.clone(),
                        (Some(p), None) => format!("on {p}"),
                        _ => "nothing said yet".into(),
                    };
                    lines.push(format!("- {} ({}, last seen {})", h.label, what, h.last_seen_text));
                }
            }
            ErrandKind::WrapUp => {
                let p = proj.clone().unwrap_or_default();
                lines.push(format!("Ran: wrap up {p} (draft handoff)"));
                lines.push(self.draft_handoff_at(&p, now)?);
            }
            ErrandKind::Ask => {
                lines.push("Ran: ask".into());
                let res = self.ask_with_budget(request, None)?;
                if res.passages.is_empty() {
                    if let Some(nf) = &res.not_found {
                        lines.push(nf.message.clone());
                    }
                }
                for p in &res.passages {
                    let color = match p.trust_label {
                        TrustLabel::Green => "Green",
                        TrustLabel::Yellow => "Yellow",
                        TrustLabel::Grey => "Grey",
                    };
                    let notice = p.privacy_notice.as_deref().map(|n| format!(" [{n}]")).unwrap_or_default();
                    lines.push(format!("- [{color}: {}] \"{}\" ({}){notice}", p.plain_label, p.quote, p.source));
                }
                if res.hidden_for_privacy > 0 {
                    lines.push(crate::errand::hidden_notes_line(res.hidden_for_privacy));
                }
            }
        }
        Ok(ErrandResult { kind, project: proj, text: lines.join("\n") })
    }
}

/// The sentence an AI gets when "has secrets" notes were left out of an answer.
pub fn hidden_notes_line(n: usize) -> String {
    format!(
        "{n} note{} marked \"has secrets\" {} left out. Ask the user if you need something from {}.",
        if n == 1 { "" } else { "s" },
        if n == 1 { "was" } else { "were" },
        if n == 1 { "it" } else { "them" }
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn requests_are_routed_by_their_wording() {
        assert_eq!(classify_errand("get me up to speed on the pond pump"), ErrandKind::UpToSpeed);
        assert_eq!(classify_errand("Catch me up on Kitchen"), ErrandKind::UpToSpeed);
        assert_eq!(classify_errand("before I change the Pond Pump"), ErrandKind::BeforeChange);
        assert_eq!(classify_errand("is the kitchen project done?"), ErrandKind::IsItDone);
        assert_eq!(classify_errand("Is Kitchen finished"), ErrandKind::IsItDone);
        assert_eq!(classify_errand("why did we pick the blue tiles"), ErrandKind::WhyDidWe);
        assert_eq!(classify_errand("who else is on this?"), ErrandKind::WhoIsOn);
        assert_eq!(classify_errand("wrap up Kitchen"), ErrandKind::WrapUp);
        assert_eq!(classify_errand("where are the spare keys"), ErrandKind::Ask);
        assert_eq!(classify_errand("is the oven gas or electric"), ErrandKind::Ask);
    }
}
