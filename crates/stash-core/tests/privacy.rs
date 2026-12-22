//! Round 7 rules Q and R: "has secrets" notes never reach an AI, private notes carry a notice,
//! and no AI write can change a note's privacy.

use chrono::Utc;
use stash_core::{NotePrivacy, PRIVATE_NOTE_NOTICE};
use stash_core::{Notebook, SaveNoteInput};

fn input(path: &str, body: &str, privacy: Option<NotePrivacy>) -> SaveNoteInput {
    SaveNoteInput {
        path: path.into(),
        title: None,
        body: body.into(),
        project: Some("Home".into()),
        tags: None,
        source: None,
        trust: None,
        replaced_by: None,
        goal: None,
        status: None,
        next_step: None,
        privacy,
    }
}

fn notebook() -> (tempfile::TempDir, Notebook) {
    let dir = tempfile::TempDir::new().unwrap();
    let nb = Notebook::open_in_dir(dir.path()).unwrap();
    (dir, nb)
}

#[test]
fn has_secrets_notes_are_hidden_only_from_the_ai_view() {
    let (_d, nb) = notebook();
    nb.save_note(input("Home/Alarm.md", "# Alarm\n\n## Fob\nThe spare alarm fob is in the blue tin.", Some(NotePrivacy::NeedsRedaction)))
        .unwrap();
    let app = nb.ask("Where is the spare alarm fob?").unwrap();
    assert!(app.passages.iter().any(|p| p.quote.contains("blue tin")));

    nb.set_ai_view(true);
    let ai = nb.ask("Where is the spare alarm fob?").unwrap();
    assert!(ai.passages.iter().all(|p| !p.quote.contains("blue tin")));
    assert_eq!(ai.hidden_for_privacy, 1);
    assert!(nb.read_note_section_or_outline("Home/Alarm.md", None, false, 2000).is_err());
    let listed = nb
        .list_notes(stash_core::NoteFilter::All, None, None, None)
        .unwrap();
    assert!(listed.iter().all(|n| n.path != "Home/Alarm.md"));
}

#[test]
fn private_notes_are_answered_with_a_notice_and_the_label_survives_saves() {
    let (_d, nb) = notebook();
    nb.save_note(input("Health/Physio.md", "# Physio\n\n## Exercises\nDo the knee stretches twice a day.", Some(NotePrivacy::Private)))
        .unwrap();
    nb.set_ai_view(true);
    let res = nb.ask("How often should I do the knee stretches?").unwrap();
    let p = res.passages.iter().find(|p| p.quote.contains("twice a day")).expect("answered");
    assert_eq!(p.privacy_notice.as_deref(), Some(PRIVATE_NOTE_NOTICE));

    // A later save with no privacy given (as every AI write does) keeps the label.
    let doc = nb
        .save_note(input("Health/Physio.md", "# Physio\n\n## Exercises\nDo the knee stretches three times a day.", None))
        .unwrap();
    assert_eq!(doc.summary.privacy, NotePrivacy::Private);
    let on_disk = std::fs::read_to_string(nb.notes_dir().join("Health/Physio.md")).unwrap();
    assert!(on_disk.contains("privacy: private"), "{on_disk}");
}

#[test]
fn stash_style_labels_in_frontmatter_are_understood() {
    let (_d, nb) = notebook();
    let dir = nb.notes_dir().join("Imported");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("Keys.md"), "---\ntitle: Keys\nprivacy: needs-redaction\n---\n# Keys\n\nThe garage key is under the pot.\n").unwrap();
    nb.sync_notes_index_incremental().unwrap();
    nb.set_ai_view(true);
    let res = nb.ask("Where is the garage key?").unwrap();
    assert!(res.passages.iter().all(|p| !p.quote.contains("under the pot")));
    let _ = Utc::now();
}
