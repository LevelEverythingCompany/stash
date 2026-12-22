//! Scale benchmark for Stash Round 5:
//! 5,000 fictional Markdown notes of ~1,500 words each (~7.5 million words)
//! PLUS 50,000 fictional short memories in a temporary `.tmp/` sandbox.
//!
//! Targets verified:
//! - `ask()` across 5,000 notes + 50,000 memories: < 300 ms
//! - Full re-index of 5,000 notes (with progress callback): < 2 minutes (< 120,000 ms)
//! - Single changed note incremental re-index: < 1 second (< 1,000 ms)
//! - Cold app startup (`open_in_dir` + initial Today/Settings/Memories load): < 3 seconds (< 3,000 ms)

use std::fs;
use std::path::PathBuf;
use std::time::Instant;

use chrono::{Duration, Utc};
use stash_core::{MemoryFilter, NoteFilter, Notebook, SearchMode, TrustLabel};

const SUBJECTS: &[&str] = &[
    "Maya", "Theo", "Clara", "Devon", "Jonas", "Nora", "Leo", "Elena", "Ruby", "Omar",
    "Hazel", "Felix", "Iris", "Marco", "Priya", "Zane", "Owen", "Hannah", "Harper", "Toby",
    "Rowan", "Freya", "Callum", "Sienna", "Arthur", "Beatrice", "Cedric", "Daphne", "Ezra", "Gemma",
];

const DOMAINS: &[&str] = &[
    "Horticulture", "Joinery", "Ceramics", "Beekeeping", "Astronomy", "Bookbinding",
    "Cycling", "Baking", "Watercolour", "Orchard", "Darkroom", "Sailing",
    "Weaving", "Masonry", "Botany", "Acoustics", "Meteorology", "Clockmaking",
    "Printmaking", "Mycology",
];

const PARAGRAPH_SENTENCES: &[&str] = &[
    "Careful seasonal observation keeps workshop timber, garden beds, and studio tools reliable across damp winters and warm summers.",
    "Record measurements promptly on clean ledger cards before stacking materials along theventilated north shelving rack.",
    "Check brass fasteners, linen bindings, and rubber gaskets during the first weekend of every quarter so wear stays predictable.",
    "Store dry pigments, mineral clays, and seed envelopes inside airtight glass jars away from direct afternoon sunlight.",
    "Label every drawer clearly with waterproof ink and date stamps so helpers can pick up tasks smoothly without guessing.",
    "Rinse brushes, sieves, and measuring cylinders in rainwater butts before hanging them on oak pegs above the slate bench.",
    "Keep sparenotebooks, graphite pencils, and callipers beside the main workbench for quick afternoon calibration checks.",
    "Compare autumn harvest yields against spring soil amendments to refine compost ratios for the following growing year.",
];

fn build_1500_word_note(idx: usize) -> (String, String) {
    let domain = DOMAINS[idx % DOMAINS.len()];
    let subj = SUBJECTS[idx % SUBJECTS.len()];
    let folder = if idx % 5 == 0 {
        format!("Projects/{domain} Project {:02}", idx % 25)
    } else {
        format!("{domain}/Binder-{:02}", idx % 25)
    };
    let rel_path = format!("{folder}/Field-Note-{idx:05}.md");

    let mut out = String::with_capacity(11_500);
    out.push_str("---\n");
    out.push_str(&format!("title: \"{domain} Field Note {idx:05}\"\n"));
    if idx % 5 == 0 {
        out.push_str(&format!("project: \"{domain} Project {:02}\"\n", idx % 25));
    }
    out.push_str(&format!(
        "tags: [{}, archive, cycle-{}]\n",
        domain.to_ascii_lowercase(),
        idx % 40
    ));
    out.push_str("created: 2026-11-10T09:00:00Z\n");
    out.push_str("updated: 2026-12-12T15:00:00Z\n");
    out.push_str("source: you\n");
    out.push_str(if idx % 7 == 0 {
        "trust: unconfirmed\n"
    } else {
        "trust: verified\nverified_at: 2026-12-12\n"
    });
    out.push_str("---\n\n");

    let sections = [
        "Background and Materials",
        "Preparation Checklist",
        "Calibration Measurements",
        "Seasonal Maintenance",
        "Workshop Observations",
        "Next Quarter Notes",
    ];

    // 6 sections x ~250 words each = ~1,500 words per note!
    for (s_idx, sec_title) in sections.iter().enumerate() {
        out.push_str(&format!("## {sec_title}\n\n"));
        for p in 0..2 {
            out.push_str(&format!(
                "In notebook entry {idx} section {s_idx}.{p}, {subj} documented {domain} procedures for batch {} using bench gauge {}. ",
                (idx * 7 + s_idx) % 900,
                (idx + p * 13) % 120
            ));
            for k in 0..6 {
                let s = PARAGRAPH_SENTENCES[(idx + s_idx + p + k) % PARAGRAPH_SENTENCES.len()];
                out.push_str(s);
                out.push(' ');
            }
            out.push_str("\n\n");
        }
        if s_idx == 1 {
            out.push_str(&format!(
                "- [ ] Review {domain} calibration sheet for batch {}\n\n",
                idx % 300
            ));
        }
    }

    (rel_path, out)
}

fn main() {
    let sandbox_dir = PathBuf::from(".tmp").join("bench-notes-5k");
    let _ = fs::remove_dir_all(&sandbox_dir);
    fs::create_dir_all(&sandbox_dir).expect("create .tmp/bench-notes-5k");

    let now = Utc::now();
    println!("====================================================");
    println!("Stash Scale Benchmark: 5,000 x 1,500-word Notes + 50,000 Memories");
    println!("Sandbox: .tmp/bench-notes-5k");
    println!("====================================================");

    // 1. Seed 50,000 fictional memories
    let t_mem = Instant::now();
    {
        let nb = Notebook::open_in_dir(&sandbox_dir).expect("open sandbox notebook");
        nb.with_batch_transaction(|batch_nb| {
            for i in 0..49_998 {
                let subj = SUBJECTS[i % SUBJECTS.len()];
                let dom = DOMAINS[i % DOMAINS.len()];
                let text = format!(
                    "Memory #{i}: {subj} catalogued {dom} specimen tray {} on shelf {}.",
                    i % 400,
                    (i % 24) + 1
                );
                let label = if i % 10 == 0 {
                    TrustLabel::Yellow
                } else {
                    TrustLabel::Green
                };
                batch_nb.remember_with_label(
                    &text,
                    "Fictional archive",
                    label,
                    None,
                    now - Duration::days((i % 120) as i64),
                )?;
            }
            batch_nb.remember_with_label(
                "Household severe sesame allergy — never bring tahini or sesame oil into the kitchen.",
                "Kitchen safety card",
                TrustLabel::Green,
                None,
                now - Duration::days(3),
            )?;
            batch_nb.remember_with_label(
                "Front porch lantern spare bulbs are 4W warm-white filament LEDs kept in the green tin.",
                "Home cupboard",
                TrustLabel::Green,
                None,
                now - Duration::days(5),
            )?;
            Ok(())
        })
        .expect("seed 50k memories");
    }
    let seed_mem_s = t_mem.elapsed().as_secs_f64();
    println!("[1/6] Seeded 50,000 fictional memories in {:.2} s", seed_mem_s);

    // 2. Write 5,000 fictional ~1,500-word Markdown files (~7.5M words) into `<sandbox>/Notes/`
    let t_write_files = Instant::now();
    let notes_root = sandbox_dir.join("Notes");
    fs::create_dir_all(&notes_root).unwrap();
    let mut approx_note_words = 0usize;

    for i in 0..4_998 {
        let (rel, content) = build_1500_word_note(i);
        if i == 0 {
            approx_note_words = content.split_whitespace().count();
        }
        let full = notes_root.join(rel.replace('/', std::path::MAIN_SEPARATOR_STR));
        if let Some(parent) = full.parent() {
            fs::create_dir_all(parent).unwrap();
        }
        fs::write(&full, content.as_bytes()).unwrap();
    }

    // Plant 2 needle-in-a-haystack 1,500-word notes with distinct factual sections
    let (_, mut boiler_note) = build_1500_word_note(4_998);
    boiler_note.push_str(
        "\n## Boiler Cold Filling Pressure\n\nTop up the Vaillant ecoTEC boiler filling loop until the cold water pressure gauge reads exactly 1.4 bar, then close both quarter-turn valves.\n",
    );
    let boiler_path = notes_root.join("Home").join("Boiler Service Manual.md");
    fs::create_dir_all(boiler_path.parent().unwrap()).unwrap();
    fs::write(&boiler_path, boiler_note.as_bytes()).unwrap();

    let (_, mut glaze_note) = build_1500_word_note(4_999);
    glaze_note.push_str(
        "\n## Celadon Glaze Cone 6 Hold\n\nFire the celadon stoneware batch to cone 6 with a 18-minute soak hold at 1222 degrees Celsius.\n",
    );
    let glaze_path = notes_root
        .join("Projects")
        .join("Pottery Kiln")
        .join("Celadon Glaze Log.md");
    fs::create_dir_all(glaze_path.parent().unwrap()).unwrap();
    fs::write(&glaze_path, glaze_note.as_bytes()).unwrap();

    let write_files_s = t_write_files.elapsed().as_secs_f64();
    println!(
        "[2/6] Generated 5,000 Markdown files (~{} words each, ~{:.2}M note words) in {:.2} s",
        approx_note_words,
        (approx_note_words as f64 * 5_000.0) / 1_000_000.0,
        write_files_s
    );

    // 3. Full re-index of all 5,000 notes with progress reporting (target: < 120s)
    let t_reindex = Instant::now();
    let mut progress_ticks = 0usize;
    let indexed_count = {
        let nb = Notebook::open_in_dir(&sandbox_dir).expect("open for full reindex");
        nb.rebuild_notes_index_with_progress(|done, total| {
            progress_ticks += 1;
            if done % 1000 == 0 || done == total {
                println!("      Re-index progress: {done}/{total} notes...");
            }
        })
        .expect("full 5,000-note rebuild")
    };
    let full_reindex_s = t_reindex.elapsed().as_secs_f64();
    println!(
        "[3/6] Full re-index of {} notes: {:.2} s ({} progress callbacks) [Target: < 120.0 s]",
        indexed_count, full_reindex_s, progress_ticks
    );

    // 4. Cold app start (open_in_dir + Today summary + Settings + Notes list) (target: < 3.0s)
    let t_start = Instant::now();
    let nb = Notebook::open_in_dir(&sandbox_dir).expect("cold start open_in_dir");
    let open_ms = t_start.elapsed().as_secs_f64() * 1000.0;
    let _summary = nb.today_summary_at(now).expect("today_summary");
    let _settings = nb.get_settings().expect("get_settings");
    let _active_mems = nb
        .list_memories_at(MemoryFilter::Active, None, now)
        .expect("list_memories");
    let _notes_list = nb
        .list_notes_at(NoteFilter::Active, None, None, None, now)
        .expect("list_notes");
    let cold_app_start_ms = t_start.elapsed().as_secs_f64() * 1000.0;
    println!(
        "[4/6] Cold app start (open {:.1} ms + full Today/Memories/Notes initial load): {:.1} ms [Target: < 3000.0 ms]",
        open_ms, cold_app_start_ms
    );

    // 5. Re-index after ONE changed note on disk (target: < 1,000 ms)
    let updated_boiler = boiler_note.replace("1.4 bar", "1.5 bar");
    // Ensure mtime advances or file length changes so incremental stat check catches it immediately
    fs::write(
        &boiler_path,
        format!("{updated_boiler}\n<!-- updated check -->\n").as_bytes(),
    )
    .unwrap();

    let t_inc = Instant::now();
    let changed_files = nb
        .sync_notes_index_incremental()
        .expect("incremental 1-note reindex");
    let one_note_reindex_ms = t_inc.elapsed().as_secs_f64() * 1000.0;
    println!(
        "[5/6] Incremental re-index after 1 changed note (changed={}): {:.2} ms [Target: < 1000.0 ms]",
        changed_files, one_note_reindex_ms
    );

    // 6. Measure `ask()` across 5,000 notes + 50,000 memories (~8M+ total words) (target: < 300 ms)
    let queries = [
        (
            "Long-note section hit (boiler)",
            "What pressure should the Vaillant ecoTEC boiler gauge read when cold?",
            Some("1.5 bar"),
        ),
        (
            "Project note section hit (kiln)",
            "How long is the cone 6 soak hold for the celadon stoneware glaze?",
            Some("18-minute soak"),
        ),
        (
            "Short memory hit among 5,000 notes",
            "What spare bulbs fit the front porch lantern?",
            Some("4W warm-white"),
        ),
        (
            "Safety allergy recall across 8M words",
            "What tahini dip can I serve on tonight's dinner platter?",
            Some("sesame allergy"),
        ),
        (
            "Related-only unstated property",
            "What colour is the Vaillant ecoTEC boiler casing?",
            None,
        ),
        (
            "Clean Grey miss across 8M words",
            "When does our scuba diving drysuit zipper need waxing?",
            None,
        ),
    ];

    println!("[6/6] Running ask() queries across 5,000 notes + 50,000 memories:");
    let mut ask_timings: Vec<f64> = Vec::new();
    for (idx, (label, q, expected_sub)) in queries.iter().enumerate() {
        let q_t0 = Instant::now();
        let res = nb
            .ask_with_options(q, SearchMode::Hybrid, now)
            .expect("ask at scale");
        let elapsed_ms = q_t0.elapsed().as_secs_f64() * 1000.0;
        ask_timings.push(elapsed_ms);

        if let Some(sub) = expected_sub {
            assert!(
                res.passages
                    .iter()
                    .any(|p| p.quote.to_lowercase().contains(&sub.to_lowercase())),
                "Query '{label}' missed expected substring '{sub}'! Got: {:?}",
                res.passages.iter().map(|p| &p.quote).collect::<Vec<_>>()
            );
        }
        println!(
            "      Q{} ({:<38}): {:>6.2} ms | passages={} | searched={} words | saved={} words",
            idx + 1,
            label,
            elapsed_ms,
            res.passages.len(),
            res.savings.searched_words,
            res.savings.saved_words
        );
    }

    let first_cold_cache_ask_ms = ask_timings[0];
    let mut warm_timings = ask_timings[1..].to_vec();
    warm_timings.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let warm_median_ms = warm_timings[warm_timings.len() / 2];
    let max_ask_ms = ask_timings.iter().copied().fold(0.0f64, f64::max);

    println!("----------------------------------------------------");
    println!(
        "Summary: cold-cache first ask = {:.2} ms | warm median ask = {:.2} ms | max ask = {:.2} ms [Target: < 300.0 ms]",
        first_cold_cache_ask_ms, warm_median_ms, max_ask_ms
    );
    println!("====================================================");

    drop(nb);
    let _ = fs::remove_dir_all(&sandbox_dir);

    assert!(
        full_reindex_s < 120.0,
        "Full re-index exceeded 120s: {full_reindex_s:.2}s"
    );
    assert!(
        one_note_reindex_ms < 1000.0,
        "Single-note incremental re-index exceeded 1000ms: {one_note_reindex_ms:.2}ms"
    );
    assert!(
        cold_app_start_ms < 3000.0,
        "Cold app start exceeded 3000ms: {cold_app_start_ms:.1}ms"
    );
    assert!(
        max_ask_ms < 300.0,
        "ask() exceeded 300ms target: {max_ask_ms:.2}ms"
    );
}
