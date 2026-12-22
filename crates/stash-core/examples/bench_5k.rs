use std::fs;
use std::path::PathBuf;
use std::time::Instant;

use chrono::{Duration, Utc};
use stash_core::{MemoryFilter, Notebook, SearchMode, TrustLabel};

const SUBJECTS: &[&str] = &[
    "Maya", "Theo", "Clara", "Devon", "Jonas", "Nora", "Leo", "Elena", "Ruby", "Omar",
    "Hazel", "Felix", "Iris", "Marco", "Priya", "Zane", "Owen", "Hannah", "Harper", "Toby",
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
];

fn main() {
    let sandbox_dir = PathBuf::from(".tmp").join("bench-5k-notebook");
    let _ = fs::remove_dir_all(&sandbox_dir);
    fs::create_dir_all(&sandbox_dir).expect("create .tmp bench dir");

    let nb = Notebook::open_in_dir(&sandbox_dir).expect("open bench notebook");
    let now = Utc::now();

    let seed_start = Instant::now();
    // Seed 5,000 fictional memories (using a single SQLite transaction via normal API batching or direct calls)
    nb.with_batch_transaction(|batch_nb| {
        for i in 0..4_995 {
            let subj = SUBJECTS[i % SUBJECTS.len()];
            let act = ACTIVITIES[(i / SUBJECTS.len()) % ACTIVITIES.len()];
            let loc = LOCATIONS[(i / 37) % LOCATIONS.len()];
            let text = format!(
                "Note #{i}: {subj} {act} {loc} during week {}.",
                (i % 52) + 1
            );
            let days_ago = (i % 140) as i64;
            batch_nb.remember_with_label(
                &text,
                "Fictional journal",
                TrustLabel::Green,
                None,
                now - Duration::days(days_ago),
            )?;
        }

        // Plant 5 specific needle-in-a-haystack memories among the 5,000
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
        Ok(())
    })
    .expect("seed 5,000 fictional memories");
    let seed_ms = seed_start.elapsed().as_secs_f64() * 1000.0;

    let queries = [
        ("Direct needle hit", "What paint color is on the upstairs hallway walls?"),
        ("Pet vet lookup", "Which vet clinic does our dog Biscuit visit?"),
        ("Safety allergy recall", "What dessert recipe should I bake for Nora?"),
        ("Safety medication recall", "What can Grandpa Arthur take for sore knee pain?"),
        ("Typo query (tent)", "Where is our camping dmoe tent stored?"),
        ("Broad multi-match query", "Who plants heirloom tomatoes in cedar beds?"),
        ("Clean miss query", "What is the spacecraft trajectory to Neptune?"),
        ("Near-miss query", "When is my mom's birthday?"),
    ];

    println!("====================================================");
    println!("Stash — 5,000-Memory Performance Benchmark");
    println!("Seeded 5,000 fictional memories on disk in {seed_ms:.1} ms");
    println!("----------------------------------------------------");

    let mut max_ask_ms = 0.0f64;
    let mut total_ask_ms = 0.0f64;

    for (label, q) in &queries {
        let t0 = Instant::now();
        let res = nb
            .ask_with_options(q, SearchMode::Hybrid, now)
            .expect("ask on 5k notebook");
        let elapsed_ms = t0.elapsed().as_secs_f64() * 1000.0;
        if elapsed_ms > max_ask_ms {
            max_ask_ms = elapsed_ms;
        }
        total_ask_ms += elapsed_ms;
        println!(
            "  {label:<26} {elapsed_ms:>7.2} ms | passages={} | conf={:?} | saved={}w",
            res.passages.len(),
            res.confidence,
            res.savings.saved_words
        );
    }

    let avg_ask_ms = total_ask_ms / (queries.len() as f64);

    let list_t0 = Instant::now();
    let active = nb
        .list_memories_at(MemoryFilter::Active, None, now)
        .expect("list 5k active");
    let list_ms = list_t0.elapsed().as_secs_f64() * 1000.0;

    let today_t0 = Instant::now();
    let summary = nb.today_summary_at(now).expect("today summary 5k");
    let today_ms = today_t0.elapsed().as_secs_f64() * 1000.0;

    println!("----------------------------------------------------");
    println!("  Average ask() latency:     {avg_ask_ms:>7.2} ms");
    println!("  Worst-case ask() latency:  {max_ask_ms:>7.2} ms (target: < 200.00 ms)");
    println!(
        "  list_memories(Active):     {list_ms:>7.2} ms ({} items)",
        active.len()
    );
    println!(
        "  today_summary():           {today_ms:>7.2} ms ({} active)",
        summary.total_active_memories
    );
    println!("====================================================");

    let _ = fs::remove_dir_all(&sandbox_dir);

    if max_ask_ms >= 200.0 {
        eprintln!("FAIL: worst-case ask() took {max_ask_ms:.2} ms (>= 200 ms budget)");
        std::process::exit(1);
    }
}
