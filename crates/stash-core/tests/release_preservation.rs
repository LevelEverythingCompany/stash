//! Release regressions: move files, recover notes, and preserve AI provenance.
use chrono::Utc;
use stash_core::{Notebook, PortableImportMode};
use std::fs;

fn exported(nb: &Notebook) -> serde_json::Value {
    serde_json::from_slice(&nb.export_portable_bundle().unwrap().1).unwrap()
}

#[test]
fn add_to_an_empty_notebook_keeps_the_complete_correction_chain() {
    use stash_core::TrustLabel;
    let source = tempfile::tempdir().unwrap();
    let destination = tempfile::tempdir().unwrap();
    let original = Notebook::open_in_dir(source.path()).unwrap();
    let t0 = Utc::now() - chrono::Duration::days(3);
    let old = original
        .remember_with_label(
            "The fictional garden budget is 75 coins.",
            "Fictional user",
            TrustLabel::Green,
            None,
            t0,
        )
        .unwrap();
    let middle = original
        .correct_at(
            &old.id,
            "The fictional garden budget is 120 coins.",
            Some("Fictional correction"),
            t0 + chrono::Duration::days(1),
        )
        .unwrap();
    let latest = original
        .correct_at(
            &middle.id,
            "The fictional garden budget is 140 coins.",
            Some("Fictional final correction"),
            t0 + chrono::Duration::days(2),
        )
        .unwrap();
    let bytes = original.export_portable_bundle().unwrap().1;
    let expected: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
    let moved = Notebook::open_in_dir(destination.path()).unwrap();
    let result = moved
        .import_portable_bundle(&bytes, PortableImportMode::Add)
        .unwrap();
    assert_eq!(result.added_memories, 3, "a correction cannot be skipped just because its imported predecessor has the same updated timestamp");
    assert_eq!(exported(&moved)["memories"], expected["memories"]);
    let duplicate = moved
        .import_portable_bundle(&bytes, PortableImportMode::Add)
        .unwrap();
    assert_eq!(duplicate.added_memories, 0);
    assert_eq!(exported(&moved)["memories"], expected["memories"]);

    // Repair the dangling-link state created by the earlier shipped candidate.
    let conn = rusqlite::Connection::open(moved.db_path()).unwrap();
    conn.execute("DELETE FROM memories WHERE id=?1", [&latest.id])
        .unwrap();
    drop(conn);
    assert_eq!(
        moved
            .import_portable_bundle(&bytes, PortableImportMode::Add)
            .unwrap()
            .added_memories,
        1
    );
    assert_eq!(exported(&moved)["memories"], expected["memories"]);
}

#[test]
fn portable_round_trip_keeps_all_bytes_and_replace_clears_old_files() {
    let source = tempfile::tempdir().unwrap();
    add_long_note(source.path());
    fs::create_dir_all(source.path().join("Notes/.forgotten")).unwrap();
    fs::write(
        source.path().join("Notes/.forgotten/fictional.json"),
        b"{\"fictional\":true}",
    )
    .unwrap();
    fs::write(source.path().join("Notes/diagram.bin"), [0, 255, 12]).unwrap();
    let original = Notebook::open_in_dir(source.path()).unwrap();
    let (_, bytes) = original.export_portable_bundle().unwrap();
    let value: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(value["format"], stash_core::PORTABLE_FORMAT_V2);
    let dest = tempfile::tempdir().unwrap();
    let moved = Notebook::open_in_dir(dest.path()).unwrap();
    fs::create_dir_all(dest.path().join("Notes")).unwrap();
    fs::write(dest.path().join("Notes/Old.md"), "local old note").unwrap();
    let result = moved
        .import_portable_bundle(&bytes, PortableImportMode::Replace)
        .unwrap();
    assert_eq!(result.added_note_files, 3);
    assert!(!dest.path().join("Notes/Old.md").exists());
    for path in [
        "Projects/Fictional Observatory/Project.md",
        ".forgotten/fictional.json",
        "diagram.bin",
    ] {
        assert_eq!(
            fs::read(source.path().join("Notes").join(path)).unwrap(),
            fs::read(dest.path().join("Notes").join(path)).unwrap()
        );
    }
    // Replace saved the old Markdown in the same safety backup as the database.
    drop(moved);
    let restored = Notebook::restore_from_latest_backup(dest.path()).unwrap();
    let live = rusqlite::Connection::open(restored.db_path()).unwrap();
    assert_eq!(
        live.query_row(
            "SELECT COUNT(*) FROM sqlite_master WHERE name='backup_note_files'",
            [],
            |r| r.get::<_, i64>(0)
        )
        .unwrap(),
        0
    );
    assert_eq!(
        fs::read_to_string(restored.notes_dir().join("Old.md")).unwrap(),
        "local old note"
    );
}

#[test]
fn unsafe_or_conflicting_bundle_is_rejected_without_mutation() {
    let dir = tempfile::tempdir().unwrap();
    add_long_note(dir.path());
    let nb = Notebook::open_in_dir(dir.path()).unwrap();
    let before = fs::read(
        dir.path()
            .join("Notes/Projects/Fictional Observatory/Project.md"),
    )
    .unwrap();
    let original = exported(&nb);
    for path in [
        "../escape.md",
        "/absolute.md",
        "Q:/escape.md",
        "CON.md",
        "name. /bad.md",
    ] {
        let mut bad = original.clone();
        bad["noteFiles"][0]["path"] = path.into();
        assert!(
            nb.import_portable_bundle(
                &serde_json::to_vec(&bad).unwrap(),
                PortableImportMode::Replace
            )
            .is_err(),
            "{path}"
        );
    }
    let mut conflict = original.clone();
    conflict["noteFiles"][0]["text"] = "Different contents.".into();
    assert!(nb
        .import_portable_bundle(
            &serde_json::to_vec(&conflict).unwrap(),
            PortableImportMode::Add
        )
        .is_err());
    let mut missing = original.clone();
    missing.as_object_mut().unwrap().remove("noteFiles");
    assert!(nb
        .import_portable_bundle(
            &serde_json::to_vec(&missing).unwrap(),
            PortableImportMode::Replace
        )
        .is_err());
    let mut collision = original.clone();
    let mut alias = collision["noteFiles"][0].clone();
    alias["path"] = "projects/fictional observatory/project.MD".into();
    collision["noteFiles"].as_array_mut().unwrap().push(alias);
    assert!(nb
        .import_portable_bundle(
            &serde_json::to_vec(&collision).unwrap(),
            PortableImportMode::Replace
        )
        .is_err());
    assert_eq!(
        fs::read(
            dir.path()
                .join("Notes/Projects/Fictional Observatory/Project.md")
        )
        .unwrap(),
        before
    );
}

#[test]
fn failed_sql_import_rolls_back_markdown_tree_too() {
    let src = tempfile::tempdir().unwrap();
    add_long_note(src.path());
    let source = Notebook::open_in_dir(src.path()).unwrap();
    // Abort a setting write after Notes have been staged and swapped.
    let dest = tempfile::tempdir().unwrap();
    let nb = Notebook::open_in_dir(dest.path()).unwrap();
    fs::create_dir_all(nb.notes_dir()).unwrap();
    fs::write(nb.notes_dir().join("Old.md"), "old local contents").unwrap();
    let conn = rusqlite::Connection::open(nb.db_path()).unwrap();
    conn.execute_batch("CREATE TRIGGER reject_import BEFORE INSERT ON settings BEGIN SELECT RAISE(ABORT, 'fictional write failure'); END;").unwrap();
    let bytes = source.export_portable_bundle().unwrap().1;
    assert!(nb
        .import_portable_bundle(&bytes, PortableImportMode::Replace)
        .is_err());
    assert_eq!(
        fs::read_to_string(nb.notes_dir().join("Old.md")).unwrap(),
        "old local contents"
    );
    assert!(!nb
        .notes_dir()
        .join("Projects/Fictional Observatory/Project.md")
        .exists());
}

#[test]
fn legacy_import_and_db_only_recovery_leave_existing_markdown_alone() {
    let dir = tempfile::tempdir().unwrap();
    add_long_note(dir.path());
    let nb = Notebook::open_in_dir(dir.path()).unwrap();
    let mut legacy = exported(&nb);
    legacy["format"] = stash_core::PORTABLE_FORMAT_V1.into();
    legacy.as_object_mut().unwrap().remove("noteFiles");
    nb.import_portable_bundle(
        &serde_json::to_vec(&legacy).unwrap(),
        PortableImportMode::Replace,
    )
    .unwrap();
    let backup = nb.write_fresh_daily_backup_at(Utc::now()).unwrap().unwrap();
    let old = rusqlite::Connection::open(&backup).unwrap();
    old.execute_batch("DROP TABLE backup_note_files; DROP TABLE backup_note_snapshot;")
        .unwrap();
    drop(old);
    drop(nb);
    let restored = Notebook::restore_from_latest_backup(dir.path()).unwrap();
    assert!(restored
        .notes_dir()
        .join("Projects/Fictional Observatory/Project.md")
        .exists());
}

#[test]
fn ai_section_read_is_yellow_while_verified_user_section_stays_green() {
    use stash_core::{NotePrivacy, NoteSource, NoteTrust, SaveNoteInput, TrustLabel};
    let dir = tempfile::tempdir().unwrap();
    let nb = Notebook::open_in_dir(dir.path()).unwrap();
    nb.save_note(SaveNoteInput {
        path: "Plan.md".into(),
        title: Some("Plan".into()),
        body: "# Plan\n\n## Human\nThe telescope is brass.\n".into(),
        project: None,
        tags: None,
        source: Some(NoteSource::You),
        trust: Some(NoteTrust::Verified),
        replaced_by: None,
        goal: None,
        status: None,
        next_step: None,
        privacy: Some(NotePrivacy::Private),
    })
    .unwrap();
    nb.ai_append_to_note("Plan.md", Some("Suggestion"), "Try the moonflower chart.\n\n## Nested\nAnother AI suggestion.\n\n# Escape attempt\nStill AI text.").unwrap();
    nb.set_ai_view(true);
    for section in ["Suggestion", "Nested", "Escape attempt"] {
        let res = nb
            .read_note_section_or_outline("Plan.md", Some(section), false, 4000)
            .unwrap();
        assert_eq!(res.effective_trust_label, TrustLabel::Yellow, "{section}");
        assert_eq!(res.trust, NoteTrust::Unconfirmed);
        assert!(res.source_label.contains("your AI"));
        assert_eq!(res.privacy, NotePrivacy::Private);
    }
    let human = nb
        .read_note_section_or_outline("Plan.md", Some("Human"), false, 4000)
        .unwrap();
    assert_eq!(human.effective_trust_label, TrustLabel::Green);
    let full = nb
        .read_note_section_or_outline("Plan.md", None, true, 4000)
        .unwrap();
    assert_eq!(full.effective_trust_label, TrustLabel::Yellow);
    assert!(full.plain_label.contains("AI additions"));
    assert_eq!(
        nb.get_note("Plan.md").unwrap().unwrap().summary.trust,
        NoteTrust::Verified
    );
    assert!(nb
        .ai_append_to_note("Plan.md", Some("bad\n## heading"), "test")
        .is_err());
    assert!(
        !Notebook::list_valid_backups(dir.path()).is_empty(),
        "the first saved Markdown note starts automatic daily protection without a restart"
    );
}

fn add_long_note(root: &std::path::Path) -> std::path::PathBuf {
    let dir = root.join("Notes/Projects/Fictional Observatory");
    fs::create_dir_all(&dir).unwrap();
    let path = dir.join("Project.md");
    fs::write(&path, "---\ntitle: Fictional Observatory\nprivacy: private\n---\n# Fictional Observatory\n\n## Plan\nUse the moonflower calibration chart.\n\n- [ ] Calibrate the brass telescope\n").unwrap();
    path
}

#[test]
fn moving_the_notebook_preserves_long_notes_and_project_tasks() {
    let source = tempfile::tempdir().unwrap();
    add_long_note(source.path());
    let original = Notebook::open_in_dir(source.path()).unwrap();
    original.sync_notes_index_incremental().unwrap();
    let (_, bytes) = original.export_portable_bundle().unwrap();
    let destination = tempfile::tempdir().unwrap();
    let moved = Notebook::open_in_dir(destination.path()).unwrap();
    moved
        .import_portable_bundle(&bytes, PortableImportMode::Add)
        .unwrap();
    let expected = destination
        .path()
        .join("Notes/Projects/Fictional Observatory/Project.md");
    assert!(
        expected.exists(),
        "Move-my-notebook export/import silently omits the long project note and its task"
    );
    assert!(fs::read_to_string(expected)
        .unwrap()
        .contains("moonflower calibration chart"));
}

#[test]
fn daily_notebook_recovery_restores_long_note_files() {
    let data = tempfile::tempdir().unwrap();
    let note_path = add_long_note(data.path());
    let nb = Notebook::open_in_dir(data.path()).unwrap();
    nb.sync_notes_index_incremental().unwrap();
    let backup = nb.write_fresh_daily_backup_at(Utc::now()).unwrap();
    assert!(backup.is_some(), "daily backup was not created");
    drop(nb);
    fs::remove_file(&note_path).unwrap();
    fs::write(
        data.path().join("stash-notebook.db"),
        b"fictional damaged database",
    )
    .unwrap();
    let _restored = Notebook::restore_from_latest_backup(data.path()).unwrap();
    assert!(
        note_path.exists(),
        "Restore-from-daily-backup recovers SQLite but does not recover a missing long-note file"
    );
}

#[test]
fn a_notes_only_notebook_receives_automatic_daily_backups() {
    let data = tempfile::tempdir().unwrap();
    add_long_note(data.path());
    let nb = Notebook::open_in_dir(data.path()).unwrap();
    nb.sync_notes_index_incremental().unwrap();
    let backup = nb.ensure_daily_backup_at(Utc::now()).unwrap();
    assert!(
        backup.is_some(),
        "A notebook containing long notes but no short memories receives no automatic daily backup"
    );
}

#[test]
fn completed_backup_wins_over_a_leftover_refresh_fallback() {
    let dir = tempfile::tempdir().unwrap();
    let note = add_long_note(dir.path());
    let nb = Notebook::open_in_dir(dir.path()).unwrap();
    let now = Utc::now();
    let old = nb
        .write_fresh_daily_backup_at(now - chrono::Duration::days(1))
        .unwrap()
        .unwrap();
    fs::write(&note, "# Newer plan\n\nUse the silver calibration chart.").unwrap();
    nb.write_fresh_daily_backup_at(now).unwrap();
    let fallback = nb.data_dir().join("backups").join(format!(
        "notebook-{}-before-refresh-fictional.db",
        now.format("%Y-%m-%d")
    ));
    fs::copy(old, fallback).unwrap();
    drop(nb);
    let restored = Notebook::restore_from_latest_backup(dir.path()).unwrap();
    assert!(fs::read_to_string(
        restored
            .notes_dir()
            .join("Projects/Fictional Observatory/Project.md")
    )
    .unwrap()
    .contains("silver calibration chart"));
}
