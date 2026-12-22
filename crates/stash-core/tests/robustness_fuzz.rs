//! Fuzz-style robustness tests for `ask()`, storage mutations, and `preview_import`.
//!
//! Throws deterministic pseudo-random, huge, malformed, null-byte, emoji, combining-mark,
//! right-to-left / bidi, CJK, and SQL/FTS5-operator strings at `stash-core` to prove nothing
//! panics or corrupts the notebook.

use stash_core::{MemoryFilter, Notebook, SearchMode};

struct SplitMix64(u64);

impl SplitMix64 {
    fn next_u64(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    fn next_usize(&mut self, bound: usize) -> usize {
        if bound == 0 {
            0
        } else {
            (self.next_u64() as usize) % bound
        }
    }
}

fn generate_random_unicode(rng: &mut SplitMix64, max_chars: usize) -> String {
    const ALPHABET: &[char] = &[
        'a', 'Z', '0', '9', ' ', '\t', '\n', '\r', '\0', '\'', '’', '‘', '“', '”', '"', '*', '-',
        '•', ';', '.', '!', '?', '(', ')', '[', ']', '{', '}', ':', '\\', '/', '%', '_',
        // Emoji & ZWJ components
        '🦉', '🌿', '🍅', '💊', '\u{200D}', '\u{FE0F}', '👨', '👩', '👧',
        // Right-to-left Arabic & Hebrew + bidi overrides
        'م', 'ر', 'ح', 'ب', 'ا', 'ש', 'ל', 'ו', 'ם', '\u{200F}', '\u{202E}', '\u{202C}',
        // Combining diacritics & accented scripts
        '\u{0301}', '\u{0308}', '\u{0327}', 'é', 'ß', 'Ł', 'İ',
        // CJK & Devanagari
        '記', '憶', 'フ', 'ク', 'ロ', 'उ', 'ल',
    ];
    let len = rng.next_usize(max_chars + 1);
    let mut s = String::new();
    for _ in 0..len {
        let ch = ALPHABET[rng.next_usize(ALPHABET.len())];
        s.push(ch);
    }
    s
}

fn adversarial_corpus() -> Vec<String> {
    vec![
        String::new(),
        "   \t\r\n  ".to_string(),
        "\0".to_string(),
        "before\0after".to_string(),
        "\0\0\0\"NEAR/1\" * OR AND NOT ()".to_string(),
        "\"\"\" ''' ’’’ “” () [] {} * : ^ ~ - + OR AND NOT NEAR/2".to_string(),
        "'; DROP TABLE memories; DELETE FROM memories_fts; --".to_string(),
        "🦉👨‍👩‍👧‍👦🏳️‍🌈 Pip’s pocket notebook — 100% local 🌱✨".to_string(),
        "\u{202E}مرحبا بالعالم — حساسية البنسلين שלום עולם\u{202C}".to_string(),
        "Z\u{0300}\u{0301}\u{0302}\u{0303}\u{0308}\u{0327}a\u{030A}\u{0328}l\u{0336}g\u{0311}o".to_string(),
        "日本語のメモ：ピーナッツアレルギーがあります。日曜日にパンを焼きます。".to_string(),
        "\u{FEFF}\u{200B}\u{200C}\u{200D}\u{2060}".to_string(),
        "x".repeat(499),
        "x".repeat(500),
        "x".repeat(501),
        "🦉".repeat(500),
        "🦉".repeat(501),
        "m".repeat(2_000),
        "m".repeat(2_001),
        "huge ".repeat(20_000), // 100,000 chars
    ]
}

#[test]
fn fuzz_ask_storage_and_import_never_panic_on_malformed_huge_or_odd_unicode() {
    let workspace_root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(|p| p.parent())
        .expect("workspace root");
    let sandbox = workspace_root.join(".tmp").join(format!(
        "fuzz-core-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&sandbox);
    std::fs::create_dir_all(&sandbox).unwrap();

    let nb = Notebook::open_in_dir(&sandbox).unwrap();

    // Seed diverse Unicode memories first (RTL, emoji, CJK, safety notes, curly quotes)
    let unicode_memories = [
        "🦉 Maya’s owl mascot loves cherry tomatoes & basil 🌱.",
        "حساسية من الفول السوداني — never serve peanuts at book club.",
        "שלום! Sister Ruth’s violin lesson is every Thursday at 18:30.",
        "日曜日の朝にローズマリーのサワードウパンを焼きます。",
        "Café Crème naïve résumé — Dr. Søren Lindqvist’s clinic.",
    ];
    let mut saved_ids = Vec::new();
    for text in unicode_memories {
        let m = nb.remember(text, "Unicode seed 🦉", None).unwrap();
        saved_ids.push(m.id);
    }

    let mut inputs = adversarial_corpus();
    let mut rng = SplitMix64(0x57A5_4200_F00D_CAFE);
    for _ in 0..450 {
        let max_len = match rng.next_usize(6) {
            0 => 8,
            1 => 64,
            2 => 520,
            3 => 2_100,
            4 => 6_000,
            _ => 128,
        };
        inputs.push(generate_random_unicode(&mut rng, max_len));
    }

    for (idx, sample) in inputs.iter().enumerate() {
        // 1. Fuzz ask() in both Hybrid and Keyword modes
        let res_hybrid = nb.ask_with_mode(sample, SearchMode::Hybrid);
        let res_kw = nb.ask_with_mode(sample, SearchMode::Keyword);

        if sample.contains('\0') || sample.trim().chars().count() > 500 {
            assert!(res_hybrid.is_err());
            assert!(res_kw.is_err());
        } else {
            assert!(res_hybrid.is_ok(), "ask(Hybrid) unexpectedly failed on idx {idx}");
            assert!(res_kw.is_ok(), "ask(Keyword) unexpectedly failed on idx {idx}");
        }

        // 2. Fuzz remember, list_memories search filter, preview_import, handoff, mistake, confirm/forget/restore
        let _ = nb.list_memories(MemoryFilter::Active, Some(sample));
        let _ = nb.preview_import(sample);

        if idx % 5 == 0 {
            if let Ok(mem) = nb.remember(sample, "Fuzz source", None) {
                saved_ids.push(mem.id);
            }
        } else if idx % 5 == 1 {
            let _ = nb.add_handoff_note("Planner", "Writer", sample, sample, sample);
        } else if idx % 5 == 2 {
            let _ = nb.log_mistake(sample, "Researcher", sample, sample);
        } else if idx % 5 == 3 {
            let _ = nb.confirm(sample);
            let _ = nb.forget(sample);
            let _ = nb.restore(sample);
        } else {
            let _ = nb.save_imported_memories(&[sample.clone()]);
        }
    }

    // Reopen from disk to prove SQLite integrity check (`PRAGMA quick_check(1)`) and queries stay healthy
    drop(nb);
    let reopened = Notebook::open_in_dir(&sandbox).expect("reopen notebook cleanly after fuzzing");
    let ans = reopened
        .ask("What should I serve at book club?")
        .expect("normal safety query after fuzzing");
    assert!(
        ans.passages.iter().any(|p| p.quote.contains("peanuts")),
        "RTL + English allergy note must still surface intact"
    );

    let _ = std::fs::remove_dir_all(&sandbox);
}
