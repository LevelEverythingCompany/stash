//! Round 7 fuzzing: the secret scanner, capture filing, skill names and errand routing must never
//! crash on odd text (emoji, accents, other scripts, broken frontmatter, very long lines), and
//! filing must never change the inbox files.

use std::fs;

use chrono::{Duration, TimeZone, Utc};
use stash_core::secrets::{has_secrets, mask_secrets};
use stash_core::skills::normalize_skill_name;
use stash_core::{classify_errand, Notebook};

/// A small fixed-seed generator so every run tests the same inputs.
struct Rng(u64);
impl Rng {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        self.0 >> 33
    }
    fn pick<'a>(&mut self, items: &[&'a str]) -> &'a str {
        items[(self.next() as usize) % items.len()]
    }
}

const PIECES: &[&str] = &[
    "password", "Password:", "pin", " is ", " was ", "=", ":", "token", "api key", "door code",
    "sk-", "sk_live_", "AKIA", "ghp_", "github_pat_", "xoxb-", "AIza", "eyJ", ".", "-----BEGIN ",
    "PRIVATE KEY-----", "-----END ", "4111 1111 1111 1111", "1234", "Blue-Heron-77", "é", "ß",
    "日本語", "🙂", "👩‍👩‍👧", "\n", "\r\n", "\t", " ", "  ", "\"", "'", "`", "abcdefghijklmnopqrstuvwxyz",
    "ABCDEFGHIJKLMNOP", "0123456789", "---\n", "title: ", "privacy: ", "secret", "Ω≈ç√", "\u{200b}",
];

fn random_text(rng: &mut Rng, max_pieces: usize) -> String {
    let n = 1 + (rng.next() as usize) % max_pieces;
    (0..n).map(|_| rng.pick(PIECES)).collect()
}

#[test]
fn the_secret_scanner_never_crashes_and_is_stable() {
    let mut rng = Rng(7);
    for _ in 0..20_000 {
        let text = random_text(&mut rng, 30);
        let (masked, _) = mask_secrets(&text);
        let _ = has_secrets(&text);
        // Masking again finds nothing new: the placeholder itself is never a secret.
        let (again, more) = mask_secrets(&masked);
        assert_eq!(more, 0, "masking twice changed {masked:?} (from {text:?})");
        assert_eq!(again, masked);
    }
    // One very long line.
    let long = "word password: x1y 🙂 ".repeat(50_000);
    let (masked, n) = mask_secrets(&long);
    assert!(n > 0 && !masked.contains("x1y"));
}

#[test]
fn names_and_requests_never_crash() {
    let mut rng = Rng(11);
    for _ in 0..5_000 {
        let text = random_text(&mut rng, 12);
        if let Ok(name) = normalize_skill_name(&text) {
            assert!(name.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-'));
            assert!(!name.starts_with('-') && !name.ends_with('-') && name.len() <= 64);
        }
        let _ = classify_errand(&text);
    }
}

#[test]
fn capture_files_odd_names_and_text_without_touching_the_inbox() {
    let dir = tempfile::TempDir::new().unwrap();
    let nb = Notebook::open_in_dir(dir.path()).unwrap();
    let inbox = nb.capture_folder().unwrap().0;
    fs::create_dir_all(&inbox).unwrap();
    let names = [
        "Café plan.md", "日本語メモ.txt", "emoji 🙂 list.md", "CON notes.md", "dots...md", "a b  c.md",
        " leading space.md", "UPPER.MD", "semi;colon.md", "percent 100%.md", "hash #1.md",
    ];
    let mut rng = Rng(23);
    for name in names {
        fs::write(inbox.join(name), random_text(&mut rng, 40)).unwrap();
    }
    fs::write(inbox.join("not utf8.md"), [0xff, 0xfe, 0x00, 0x41]).unwrap();
    fs::write(inbox.join("empty.md"), "").unwrap();
    fs::write(inbox.join("broken frontmatter.md"), "---\ntitle: [unclosed\nprivacy: \"\n").unwrap();

    let before: Vec<(String, Vec<u8>)> = {
        let mut v: Vec<_> = fs::read_dir(&inbox)
            .unwrap()
            .flatten()
            .map(|e| (e.file_name().to_string_lossy().to_string(), fs::read(e.path()).unwrap()))
            .collect();
        v.sort();
        v
    };
    let t0 = Utc.with_ymd_and_hms(2026, 12, 1, 9, 0, 0).unwrap();
    let r = nb.file_capture_inbox_at(t0).unwrap();
    assert_eq!(r.new_notes + r.skipped, before.len(), "{r:?}");
    let again = nb.file_capture_inbox_at(t0 + Duration::minutes(6)).unwrap();
    assert_eq!(again.new_notes + again.new_versions, 0, "{again:?}");

    let after: Vec<(String, Vec<u8>)> = {
        let mut v: Vec<_> = fs::read_dir(&inbox)
            .unwrap()
            .flatten()
            .map(|e| (e.file_name().to_string_lossy().to_string(), fs::read(e.path()).unwrap()))
            .collect();
        v.sort();
        v
    };
    assert_eq!(before, after, "filing must never change the inbox");
}
