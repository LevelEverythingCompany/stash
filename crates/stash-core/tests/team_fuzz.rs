//! Round 6 fuzz: hostile, huge and odd text thrown at every team function and at the fact
//! checker's note scanning. Nothing may panic, and the notebook must keep working.

use chrono::{Duration, TimeZone, Utc};
use stash_core::{Actor, Notebook};

struct Rng(u64);
impl Rng {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }
    fn pick(&mut self, n: usize) -> usize {
        (self.next() as usize) % n.max(1)
    }
}

const PIECES: &[&str] = &[
    "", " ", "\0", "\n", "'; DROP TABLE claims; --", "\" OR 1=1", "NEAR(", "*", "%", "_", "..\\..\\", "../",
    "C:\\", "C:/", "\\\\server\\share", "[[", "]]", "[x](", ")", "🦉", "\u{202E}", "\u{200D}", "é", "記憶",
    "next week", "expires on", "3 March 2026", "2026-02-30", "31 February 2026", "March 99, 2026", "0 May 2026",
    "Decision", "Why", "you", "everyone", "Helper-A", "Never", "because", "9999-99-99", "-", "--",
];

fn noise(rng: &mut Rng, max_pieces: usize) -> String {
    let n = rng.pick(max_pieces + 1);
    (0..n).map(|_| PIECES[rng.pick(PIECES.len())]).collect::<Vec<_>>().join(if rng.pick(2) == 0 { " " } else { "" })
}

#[test]
fn team_functions_never_panic_on_hostile_input() {
    let nb = Notebook::open_in_memory().unwrap();
    let mut rng = Rng(0x5EED_0006);
    let mut now = Utc.with_ymd_and_hms(2026, 12, 16, 9, 0, 0).unwrap();
    let mut ids: Vec<String> = Vec::new();
    for round in 0..600 {
        now += Duration::seconds(7);
        let name = noise(&mut rng, 3);
        let key = nb.touch_helper_at(&name, now).unwrap();
        assert!(key.len() <= 40 && key.chars().all(|c| c.is_ascii_alphanumeric() || c == '-'), "{key}");
        let actor = if rng.pick(3) == 0 { Actor::User } else { Actor::Helper(key.clone()) };
        let id = if ids.is_empty() { noise(&mut rng, 2) } else { ids[rng.pick(ids.len())].clone() };
        match round % 12 {
            0 => {
                if let Ok(m) = nb.post_message_at(&actor, &noise(&mut rng, 2), &noise(&mut rng, 3), &noise(&mut rng, 8), Some(&noise(&mut rng, 2)), rng.pick(2) == 0, None, now) {
                    ids.push(m.id);
                }
            }
            1 => {
                if let Ok(m) = nb.post_message_at(&actor, "", "", &noise(&mut rng, 5), None, false, Some(&id), now) {
                    ids.push(m.id);
                }
            }
            2 => {
                let _ = nb.inbox_for_helper_at(&key, now);
                let _ = nb.unread_count_for_helper(&key);
            }
            3 => {
                if let Ok(c) = nb.add_claim_at(&actor, &noise(&mut rng, 6), Some(&noise(&mut rng, 2)), Some(&noise(&mut rng, 2)), now) {
                    ids.push(c.id);
                }
            }
            4 => {
                let _ = nb.helper_claim_verdict_at(&key, &id, rng.pick(2) == 0, &noise(&mut rng, 4), now);
                let _ = nb.user_set_claim_status_at(&id, &noise(&mut rng, 1), Some(&noise(&mut rng, 3)), now);
                let _ = nb.user_resolve_claim_verdict_at(&id, rng.pick(2) == 0, now);
            }
            5 => {
                if let Ok(d) = nb.add_do_not_at(&actor, &noise(&mut rng, 2), &noise(&mut rng, 4), &noise(&mut rng, 3), now) {
                    ids.push(d.id);
                }
            }
            6 => {
                let _ = nb.user_decide_do_not_at(&id, rng.pick(2) == 0, now);
                let _ = nb.watch_out_at(&noise(&mut rng, 3), now).map(|w| Notebook::render_watch_out(&w));
            }
            7 => {
                let _ = nb.why_did_we_at(&noise(&mut rng, 6), now).map(|w| Notebook::render_why(&w));
            }
            8 => {
                let _ = nb.check_facts_at(Some(&noise(&mut rng, 2)), Some(&noise(&mut rng, 2)), now);
                let _ = nb.dismiss_fact_finding_at(&noise(&mut rng, 3), now);
            }
            9 => {
                let _ = nb.set_working_on_at(&key, Some(&noise(&mut rng, 2)), &noise(&mut rng, 4), now);
                let _ = nb.user_update_helper(&key, Some(&noise(&mut rng, 2)), Some(rng.pick(2) == 0), Some(rng.pick(5) == 0));
            }
            10 => {
                let _ = nb.remove_team_message_at(&id, now);
                let _ = nb.restore_team_message(&id);
                let _ = nb.remove_claim_at(&id, now);
                let _ = nb.restore_claim(&id);
                let _ = nb.mark_message_done_at(&actor, &id, now);
                let _ = nb.claims_in_text_at(&noise(&mut rng, 8), now);
            }
            _ => {
                let _ = nb.draft_handoff_at(&noise(&mut rng, 2), now);
                let _ = nb.who_is_on_at(now);
                let _ = nb.list_team_messages_at(rng.pick(2) == 0, now).map(|ms| {
                    for m in ms {
                        let _ = Notebook::render_message_for_ai(&m);
                    }
                });
            }
        }
    }
    // Still healthy afterwards.
    let m = nb
        .post_message_at(&Actor::User, "everyone", "Still fine", "The notebook still works.", None, false, None, now)
        .unwrap();
    assert_eq!(nb.get_message_at(&m.id, now).unwrap().unwrap().body, "The notebook still works.");
}

#[test]
fn the_fact_checker_never_panics_on_odd_notes() {
    let dir = tempfile::TempDir::new().unwrap();
    let nb = Notebook::open_in_dir(dir.path()).unwrap();
    let mut rng = Rng(0xFAC7_0006);
    let notes = nb.notes_dir();
    std::fs::create_dir_all(&notes).unwrap();
    for i in 0..60 {
        let mut body = String::from("---\ntitle: Odd ");
        body.push_str(&i.to_string());
        body.push_str("\nupdated: 2025-01-01T00:00:00Z\n---\n# Odd\n\n");
        for _ in 0..rng.pick(6) {
            body.push_str("## ");
            body.push_str(&noise(&mut rng, 3));
            body.push('\n');
            body.push_str(&noise(&mut rng, 12));
            body.push_str("\n\n");
        }
        std::fs::write(notes.join(format!("Odd {i}.md")), body).unwrap();
    }
    nb.sync_notes_index_incremental().unwrap();
    let now = Utc.with_ymd_and_hms(2026, 12, 16, 9, 0, 0).unwrap();
    let findings = nb.check_facts_at(None, None, now).unwrap();
    let _ = Notebook::render_fact_findings(&findings);
    let _ = nb.notes_needing_review_at(now).unwrap();
    for _ in 0..50 {
        let _ = nb.why_did_we_at(&noise(&mut rng, 5), now);
    }
}
