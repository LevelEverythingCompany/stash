//! Round 6 speed check: 10,000 team messages, 5,000 claims, 1,000 do-nots and 500 notes.
//! Targets: inbox and who_is_on under 100 ms; check_facts on 500 notes under 3 s.
//!
//!   cargo run --release -p stash-core --example bench_team

use std::time::Instant;

use chrono::{Duration, TimeZone, Utc};
use stash_core::{Actor, Notebook};

fn main() {
    let dir = tempfile::TempDir::new().unwrap();
    let nb = Notebook::open_in_dir(dir.path()).unwrap();
    let start = Utc.with_ymd_and_hms(2026, 6, 1, 9, 0, 0).unwrap();
    let now = Utc.with_ymd_and_hms(2026, 12, 16, 9, 0, 0).unwrap();

    let t = Instant::now();
    for h in 0..12 {
        nb.touch_helper_at(&format!("Bench Helper {h}"), now).unwrap();
    }
    for i in 0..10_000 {
        let when = start + Duration::minutes(i as i64 * 20);
        let to = match i % 4 {
            0 => "everyone".to_string(),
            1 => "you".to_string(),
            _ => format!("bench-helper-{}", i % 12),
        };
        nb.post_message_at(&Actor::User, &to, "Bench", &format!("Message number {i} about the fence posts."), Some("Bench"), false, None, when)
            .unwrap();
    }
    for i in 0..5_000 {
        nb.add_claim_at(&Actor::User, &format!("Bench claim {i}: the shed roof number {i} is sound."), Some("Bench"), None, start)
            .unwrap();
    }
    for i in 0..1_000 {
        nb.add_do_not_at(&Actor::User, &format!("Project {}", i % 50), &format!("Never do bench thing {i}."), "", start)
            .unwrap();
    }
    let notes = nb.notes_dir();
    std::fs::create_dir_all(&notes).unwrap();
    for i in 0..500 {
        let body = format!(
            "---\ntitle: Bench note {i}\nupdated: 2026-01-01T00:00:00Z\n---\n# Bench note {i}\n\n## Plan\nThe plumber is coming next week. The insurance expires on 3 March 2026. See [[Bench note {}]].\n\n## Decision\nWe chose option {i} because it was cheaper.\n\n## Files\nPlans are in C:\\BenchMissing\\plan-{i}.pdf.\n",
            (i + 1) % 500
        );
        std::fs::write(notes.join(format!("Bench note {i}.md")), body).unwrap();
    }
    nb.sync_notes_index_incremental().unwrap();
    println!("Seeded in {:.1} s", t.elapsed().as_secs_f64());

    let mut ok = true;
    let mut time = |label: &str, limit_ms: f64, f: &mut dyn FnMut() -> usize| {
        let t = Instant::now();
        let n = f();
        let ms = t.elapsed().as_secs_f64() * 1000.0;
        let pass = ms <= limit_ms;
        ok &= pass;
        println!("{} {label}: {ms:.1} ms (limit {limit_ms} ms, {n} items)", if pass { "PASS" } else { "FAIL" });
    };
    time("inbox for a helper (first read)", 100.0, &mut || nb.inbox_for_helper_at("bench-helper-3", now).unwrap().len());
    time("inbox for a helper (second read)", 100.0, &mut || nb.inbox_for_helper_at("bench-helper-3", now).unwrap().len());
    time("unread count", 100.0, &mut || nb.unread_count_for_helper("bench-helper-5").unwrap());
    time("who_is_on", 100.0, &mut || nb.who_is_on_at(now).unwrap().len());
    time("watch_out", 100.0, &mut || nb.watch_out_at("Project 7", now).unwrap().do_nots.len());
    time("claim status beside 5 ask passages", 100.0, &mut || {
        nb.claims_in_passages_at(&["Bench claim 42: the shed roof number 42 is sound, said the builder.", "The fence is fine.", "Nothing here.", "Another passage about sheds.", "Roof tiles."], now).unwrap().len()
    });
    time("why_did_we", 1000.0, &mut || nb.why_did_we_at("Why did we choose option 250?", now).unwrap().decisions.len());
    time("check_facts on 500 notes", 3000.0, &mut || nb.check_facts_at(None, None, now).unwrap().len());
    time("Team board list (10,000 messages)", 1000.0, &mut || nb.list_team_messages_at(false, now).unwrap().len());
    time("Proof board list (5,000 claims)", 1000.0, &mut || nb.list_claims_at(None, false, now).unwrap().len());
    println!("\n{}", if ok { "All team speed targets met." } else { "Some team speed targets were missed." });
    if !ok {
        std::process::exit(1);
    }
}
