//! Round 7 rule S: the capture inbox files notes without ever changing the originals.

use std::fs;

use chrono::{Duration, TimeZone, Utc};
use stash_core::{NotePrivacy, NoteSource, NoteTrust, Notebook};

fn notebook() -> (tempfile::TempDir, Notebook) {
    let dir = tempfile::TempDir::new().unwrap();
    let nb = Notebook::open_in_dir(dir.path()).unwrap();
    (dir, nb)
}

fn snapshot(dir: &std::path::Path) -> Vec<(String, Vec<u8>)> {
    let mut out = Vec::new();
    let mut stack = vec![dir.to_path_buf()];
    while let Some(d) = stack.pop() {
        for e in fs::read_dir(&d).unwrap().flatten() {
            if e.path().is_dir() {
                stack.push(e.path());
            } else {
                out.push((e.path().display().to_string(), fs::read(e.path()).unwrap()));
            }
        }
    }
    out.sort();
    out
}

#[test]
fn files_new_and_changed_notes_and_leaves_the_inbox_alone() {
    let (_d, nb) = notebook();
    let t0 = Utc.with_ymd_and_hms(2026, 12, 1, 9, 0, 0).unwrap();
    let inbox = nb.capture_folder().unwrap().0;
    fs::create_dir_all(inbox.join("Phone")).unwrap();
    fs::write(inbox.join("Plan.md"), "# Plan\n\nPaint the shed in spring.\n").unwrap();
    fs::write(inbox.join("Phone/shopping.txt"), "Eggs, flour, lemons\n").unwrap();
    fs::write(inbox.join("~$Plan.md"), "lock file").unwrap();
    fs::write(inbox.join("draft.tmp"), "temp").unwrap();
    fs::write(inbox.join("photo.jpg"), [0u8, 1, 2]).unwrap();
    let before = snapshot(&inbox);

    let r1 = nb.file_capture_inbox_at(t0).unwrap();
    assert_eq!((r1.new_notes, r1.new_versions, r1.unchanged), (2, 0, 0));
    assert_eq!(r1.skipped, 3);
    let plan = nb.get_note_at("Inbox/Plan.md", t0).unwrap().expect("filed");
    assert_eq!(plan.summary.source, NoteSource::Imported);
    assert_eq!(plan.summary.trust, NoteTrust::Unconfirmed);
    assert!(nb.get_note_at("Inbox/Phone/shopping.md", t0).unwrap().is_some());

    // Running again changes nothing.
    let r2 = nb.file_capture_inbox_at(t0 + Duration::minutes(5)).unwrap();
    assert_eq!((r2.new_notes, r2.new_versions, r2.unchanged), (0, 0, 2));

    // A changed file becomes a new version; the older one is marked replaced.
    std::thread::sleep(std::time::Duration::from_millis(20));
    fs::write(inbox.join("Plan.md"), "# Plan\n\nPaint the shed in April, green.\n").unwrap();
    let r3 = nb.file_capture_inbox_at(t0 + Duration::minutes(10)).unwrap();
    assert_eq!(r3.new_versions, 1);
    let old = nb.get_note_at("Inbox/Plan.md", t0).unwrap().unwrap();
    assert_eq!(old.summary.replaced_by.as_deref(), Some("Inbox/Plan (2).md"));

    // Only the file we changed differs from the first snapshot; nothing was moved or deleted.
    let after = snapshot(&inbox);
    assert_eq!(before.len(), after.len());
    let changed: Vec<_> = before.iter().zip(&after).filter(|(a, b)| a != b).collect();
    assert_eq!(changed.len(), 1);
}

#[test]
fn a_file_with_secrets_is_filed_as_has_secrets() {
    let (_d, nb) = notebook();
    let inbox = nb.capture_folder().unwrap().0;
    fs::create_dir_all(&inbox).unwrap();
    let key = format!("{}{}", "sk-", "abcdefghijklmnopqrstuvwxyz123456");
    fs::write(inbox.join("Setup.md"), format!("# Setup\n\nThe test key is {key}\n")).unwrap();
    let r = nb.file_capture_inbox_at(Utc::now()).unwrap();
    assert_eq!(r.marked_has_secrets, vec!["Inbox/Setup.md".to_string()]);
    let doc = nb.get_note_at("Inbox/Setup.md", Utc::now()).unwrap().unwrap();
    assert_eq!(doc.summary.privacy, NotePrivacy::NeedsRedaction);
}

#[test]
fn the_capture_folder_cannot_be_inside_the_notebook() {
    let (_d, nb) = notebook();
    let notes = nb.notes_dir();
    fs::create_dir_all(notes.join("Sub")).unwrap();
    assert!(nb.set_capture_folder(&notes.join("Sub").display().to_string()).is_err());
    assert!(nb.set_capture_folder("relative/folder").is_err());
    let other = tempfile::TempDir::new().unwrap();
    let s = nb.set_capture_folder(&other.path().display().to_string()).unwrap();
    assert!(!s.is_default);
    assert!(nb.set_capture_folder("").unwrap().is_default);
}

#[test]
fn automatic_filing_waits_five_minutes_and_can_be_turned_off() {
    let (_d, nb) = notebook();
    let t0 = Utc.with_ymd_and_hms(2026, 12, 1, 9, 0, 0).unwrap();
    assert!(nb.file_capture_inbox_if_due_at(t0).unwrap().is_some());
    assert!(nb.file_capture_inbox_if_due_at(t0 + Duration::minutes(2)).unwrap().is_none());
    assert!(nb.file_capture_inbox_if_due_at(t0 + Duration::minutes(6)).unwrap().is_some());
    nb.set_capture_auto(false).unwrap();
    assert!(nb.file_capture_inbox_if_due_at(t0 + Duration::minutes(20)).unwrap().is_none());
}
