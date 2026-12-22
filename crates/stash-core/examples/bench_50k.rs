use std::fs;
use std::path::PathBuf;
use std::time::Instant;

use chrono::{Duration, Utc};
use stash_core::{MemoryFilter, Notebook, SearchMode, TrustLabel};

const SUBJECTS: &[&str] = &[
    "Maya", "Theo", "Clara", "Devon", "Jonas", "Nora", "Leo", "Elena", "Ruby", "Omar",
    "Hazel", "Felix", "Iris", "Marco", "Priya", "Zane", "Owen", "Hannah", "Harper", "Toby",
    "Rowan", "Freya", "Callum", "Sienna", "Arthur", "Beatrice", "Cedric", "Daphne", "Ezra", "Gemma",
];

const ACTIVITIES: &[&str] = &[
    "plants heirloom tomatoes and sweet basil in raised cedar beds",
    "bakes sourdough country loaves every Saturday morning",
    "practices fingerstyle acoustic guitar for thirty minutes after dinner",
    "organizes watercolor brushes and cotton paper in the studio cabinet",
    "packs a thermos of peppermint tea and roasted almonds for ridge hikes",
    "attends community pottery wheel class on Thursday evenings",
    "keeps bicycle chain lubricant and spare inner tubes on the garage pegboard",
    "waters indoor Boston ferns and pothos vines every Wednesday",
    "reads historical mystery novels from the Maple Street Library",
    "simmers vegetable broth with thyme, bay leaves, and roasted garlic",
    "catalogues vintage postage stamps in linen archival binders",
    "sketches coastal lighthouses with charcoal pencils on weekends",
];

const LOCATIONS: &[&str] = &[
    "on the sunny back porch",
    "inside the pantry linen basket",
    "near the neighborhood community garden",
    "at the Oak Station farmers market",
    "in the upstairs study bookcase",
    "beside the workshop workbench",
    "under the pergola trellis",
    "at Harbor View park pavilion",
    "in the greenhouse potting corner",
    "by the riverside walking path",
];

fn main() {
    let sandbox_dir = PathBuf::from(".tmp").join("bench-50k-notebook");
    let _ = fs::remove_dir_all(&sandbox_dir);
    fs::create_dir_all(&sandbox_dir).expect("create .tmp bench-50k dir");

    let now = Utc::now();

    // 1. Seed 50,000 fictional memories in one transaction
    let seed_t0 = Instant::now();
    {
        let nb = Notebook::open_in_dir(&sandbox_dir).expect("open bench-50k notebook");
        nb.with_batch_transaction(|batch_nb| {
            for i in 0..49_994 {
                let subj = SUBJECTS[i % SUBJECTS.len()];
                let act = ACTIVITIES[(i / SUBJECTS.len()) % ACTIVITIES.len()];
                let loc = LOCATIONS[(i / 43) % LOCATIONS.len()];
                let text = format!(
                    "Entry #{i}: {subj} {act} {loc} during season cycle {}.",
                    (i % 104) + 1
                );
                let days_ago = (i % 160) as i64;
                let label = if i % 11 == 0 {
                    TrustLabel::Yellow
                } else {
                    TrustLabel::Green
                };
                batch_nb.remember_with_label(
                    &text,
                    "Fictional archive",
                    label,
                    None,
                    now - Duration::days(days_ago),
                )?;
            }

            // Plant 6 specific needle-in-a-haystack memories among the 50,000
            batch_nb.remember_with_label(
                "Nora has a severe tree-nut allergy and carries an EpiPen — never use almond flour or walnuts.",
                "Health safety card",
                TrustLabel::Green,
                None,
                now - Duration::days(4),
            )?;
            batch_nb.remember_with_label(
                "Our golden retriever Biscuit visits Harbor View Animal Clinic every May.",
                "Pet folder",
                TrustLabel::Green,
                None,
                now - Duration::days(12),
            )?;
            batch_nb.remember_with_label(
                "Upstairs hallway walls are painted Warm Linen in eggshell finish.",
                "Home binder",
                TrustLabel::Green,
                None,
                now - Duration::days(18),
            )?;
            batch_nb.remember_with_label(
                "Grandpa Arthur takes daily warfarin blood-thinning medicine and must avoid ibuprofen.",
                "Family care note",
                TrustLabel::Green,
                None,
                now - Duration::days(6),
            )?;
            batch_nb.remember_with_label(
                "Three-person dome tent and stakes are stored in the orange dry bag in the garage loft.",
                "Camping checklist",
                TrustLabel::Green,
                None,
                now - Duration::days(25),
            )?;
            batch_nb.remember_with_label(
                "Family station wagon passed its annual safety inspection in November.",
                "Vehicle folder",
                TrustLabel::Green,
                None,
                now - Duration::days(10),
            )?;
            Ok(())
        })
        .expect("seed 50,000 fictional memories");
    }
    let seed_ms = seed_t0.elapsed().as_secs_f64() * 1000.0;

    // Remove backups created during seeding so we can measure a true first-of-day cold startup
    let _ = fs::remove_dir_all(sandbox_dir.join("backups"));

    // 2. Cold app startup (open_in_dir + exact initial App.tsx refreshAll data fetch)
    let cold_start_t0 = Instant::now();
    let nb = Notebook::open_in_dir(&sandbox_dir).expect("cold open_in_dir 50k");
    let open_only_ms = cold_start_t0.elapsed().as_secs_f64() * 1000.0;

    let today_t0 = Instant::now();
    let summary = nb.today_summary_at(now).expect("today_summary 50k");
    let today_ms = today_t0.elapsed().as_secs_f64() * 1000.0;

    let list_t0 = Instant::now();
    let all_active = nb
        .list_memories_at(MemoryFilter::Active, None, now)
        .expect("list_memories Active 50k");
    let list_active_ms = list_t0.elapsed().as_secs_f64() * 1000.0;

    let _ = nb
        .list_memories_at(MemoryFilter::Replaced, None, now)
        .expect("list Replaced 50k");
    let _ = nb
        .list_memories_at(MemoryFilter::Forgotten, None, now)
        .expect("list Forgotten 50k");
    let _ = nb.get_settings().expect("settings");
    let _ = nb.list_handoff_notes_at(now).expect("handoffs");
    let _ = nb.list_mistakes_at(now).expect("mistakes");
    let total_app_start_ms = cold_start_t0.elapsed().as_secs_f64() * 1000.0;

    // 3. Measure ask() across 10 diverse queries on 50,000 memories
    let queries = [
        ("Direct needle hit", "What paint color is on the upstairs hallway walls?"),
        ("Pet vet lookup", "Which vet clinic does our dog Biscuit visit?"),
        ("Safety allergy recall", "What dessert recipe should I bake for Nora?"),
        ("Safety medication recall", "What can Grandpa Arthur take for sore knee pain?"),
        ("Zero-word health intake", "I am filling in a new clinic medical form today — anything to list?"),
        ("Typo query (tent)", "Where is our camping dmoe tent stored?"),
        ("Unstated property gap", "What colour is our family station wagon?"),
        ("Broad multi-match query", "Who plants heirloom tomatoes in cedar beds?"),
        ("Clean miss query", "What is the spacecraft trajectory to Neptune?"),
        ("Near-miss query", "When is my mom's birthday?"),
    ];

    println!("====================================================");
    println!("Stash — 50,000-Memory Scale Benchmark");
    println!("Seeded 50,000 fictional memories on disk in {seed_ms:.1} ms");
    println!("----------------------------------------------------");

    let mut ask_timings: Vec<f64> = Vec::with_capacity(queries.len());
    for (label, q) in &queries {
        let t0 = Instant::now();
        let res = nb
            .ask_with_options(q, SearchMode::Hybrid, now)
            .expect("ask on 50k notebook");
        let elapsed_ms = t0.elapsed().as_secs_f64() * 1000.0;
        ask_timings.push(elapsed_ms);
        println!(
            "  {label:<26} {elapsed_ms:>7.2} ms | passages={} | conf={:?} | gap={}",
            res.passages.len(),
            res.confidence,
            res.not_found.is_some()
        );
    }

    ask_timings.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let avg_ask_ms = ask_timings.iter().sum::<f64>() / (ask_timings.len() as f64);
    let max_ask_ms = *ask_timings.last().unwrap_or(&0.0);

    // 4. Daily backup timing (VACUUM INTO)
    let backup_t0 = Instant::now();
    let backup_path = nb
        .write_fresh_daily_backup_at(now)
        .expect("daily backup 50k")
        .expect("backup path");
    let backup_ms = backup_t0.elapsed().as_secs_f64() * 1000.0;
    let backup_mb = fs::metadata(&backup_path)
        .map(|m| m.len() as f64 / (1024.0 * 1024.0))
        .unwrap_or(0.0);

    // 5. "Save my notebook to move it" timing (export_portable_bundle + write to disk)
    let portable_t0 = Instant::now();
    let (portable_name, portable_bytes) = nb
        .export_portable_bundle_at(now)
        .expect("export portable bundle 50k");
    let portable_path = sandbox_dir.join(&portable_name);
    fs::write(&portable_path, &portable_bytes).expect("write portable bundle 50k");
    let portable_ms = portable_t0.elapsed().as_secs_f64() * 1000.0;
    let portable_mb = portable_bytes.len() as f64 / (1024.0 * 1024.0);

    println!("----------------------------------------------------");
    println!("  Cold open_in_dir():        {open_only_ms:>7.2} ms");
    println!(
        "  today_summary():           {today_ms:>7.2} ms ({} active, {} green, {} yellow)",
        summary.total_active_memories, summary.total_green_memories, summary.total_yellow_memories
    );
    println!(
        "  list_memories(Active):     {list_active_ms:>7.2} ms ({} items)",
        all_active.len()
    );
    println!("  TOTAL cold app start:      {total_app_start_ms:>7.2} ms (target: < 3000.00 ms)");
    println!("  Average ask() latency:     {avg_ask_ms:>7.2} ms");
    println!("  Worst-case ask() latency:  {max_ask_ms:>7.2} ms (target: <  200.00 ms)");
    println!(
        "  Daily backup (50k):        {backup_ms:>7.2} ms (target: < 10000.00 ms, {backup_mb:.1} MB)"
    );
    println!(
        "  Save notebook to move it:  {portable_ms:>7.2} ms (target: < 10000.00 ms, {portable_mb:.1} MB)"
    );
    println!("====================================================");

    drop(nb);
    let _ = fs::remove_dir_all(&sandbox_dir);

    if max_ask_ms >= 200.0
        || total_app_start_ms >= 3000.0
        || backup_ms >= 10_000.0
        || portable_ms >= 10_000.0
    {
        eprintln!(
            "FAIL: 50k scale budget exceeded (ask_max={max_ask_ms:.1}ms, start={total_app_start_ms:.1}ms, backup={backup_ms:.1}ms, portable={portable_ms:.1}ms)"
        );
        std::process::exit(1);
    }
}
