//! Speed check for round 7: hiding secrets in a large reply, filing a full inbox, an errand on a
//! big notebook, and an AI answer with privacy filtering on.
//!
//!   cargo run --release -p stash-core --example bench_round7

use std::fs;
use std::time::Instant;

use chrono::{Duration, Utc};
use stash_core::secrets::mask_secrets;
use stash_core::Notebook;

fn ms(t: Instant) -> f64 {
    t.elapsed().as_secs_f64() * 1000.0
}

fn main() {
    let mut all_ok = true;
    let mut check = |name: &str, took: f64, target: f64| {
        let ok = took <= target;
        all_ok &= ok;
        println!("{name}: {took:.1} ms (target {target} ms) {}", if ok { "OK" } else { "SLOW" });
    };

    // 1. A 1 MB reply, the size of a big read_note, with a few secrets in it.
    let para = "The shed light is on the left. Garden hose is in the blue box. Version 2.4.1 shipped on 3 March 2026. ";
    let mut big = para.repeat(10_000);
    big.push_str(&format!(" password: {}{} ", "Owl", "-42!"));
    let t = Instant::now();
    let (_, n) = mask_secrets(&big);
    assert_eq!(n, 1);
    check("hide secrets in a 1 MB reply", ms(t), 150.0);

    // 2. File 500 new notes from the inbox, then check again with nothing new.
    let dir = tempfile::TempDir::new().unwrap();
    let nb = Notebook::open_in_dir(dir.path()).unwrap();
    let inbox = nb.capture_folder().unwrap().0;
    fs::create_dir_all(inbox.join("Phone")).unwrap();
    for i in 0..500 {
        fs::write(inbox.join("Phone").join(format!("note {i}.md")), format!("# Note {i}\n\nShopping item {i} and the Pond Pump.\n")).unwrap();
    }
    let now = Utc::now();
    let t = Instant::now();
    let r = nb.file_capture_inbox_at(now).unwrap();
    assert_eq!(r.new_notes, 500);
    check("file 500 new inbox notes", ms(t), 15_000.0);
    let t = Instant::now();
    let r = nb.file_capture_inbox_at(now + Duration::minutes(6)).unwrap();
    assert_eq!(r.unchanged, 500);
    check("check 500 unchanged inbox notes", ms(t), 500.0);

    // 3. Errands and an AI answer on that 500+ note notebook.
    nb.save_project_overview_at("Pond Pump", "A working pump", "active", "Order the pump", None, now).unwrap();
    nb.set_ai_view(true);
    let t = Instant::now();
    let res = nb.errand_at("before I change the Pond Pump", None, now).unwrap();
    assert!(res.text.contains("What refers to it"));
    check("errand: before I change (500 notes mention it)", ms(t), 500.0);
    let t = Instant::now();
    nb.errand_at("get me up to speed on the pond pump", None, now).unwrap();
    check("errand: get up to speed", ms(t), 1_000.0);
    let t = Instant::now();
    nb.ask("Where is shopping item 250?").unwrap();
    check("AI answer with privacy filter on", ms(t), 1_000.0);
    let t = Instant::now();
    nb.list_skills_for_ai().unwrap();
    check("list skills", ms(t), 20.0);

    println!("{}", if all_ok { "All round 7 speed targets met." } else { "Some round 7 speed targets missed." });
    if !all_ok {
        std::process::exit(1);
    }
}
