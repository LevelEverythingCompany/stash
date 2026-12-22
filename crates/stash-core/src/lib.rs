//! Stash core notebook storage and librarian engine.
//!
//! Built clean-room for local-first, beginner-friendly AI memory.

mod answer_shape;
pub mod brand;
pub mod capture;
pub mod errand;
pub mod connect;
pub mod crew;
pub mod demo;
pub mod embedding;
pub mod error;
pub mod folder_import;
pub mod import;
pub mod librarian;
pub mod models;
pub mod notes;
mod note_archive;
pub use note_archive::NoteFileEntry;
pub mod portable;
pub mod secrets;
pub mod skills;
pub mod storage;
pub mod team;

pub const APP_NAME: &str = "Stash";

pub use brand::{brand, BrandConfig, LegacyDataDirSpec};
pub use connect::{
    build_manual_ai_settings_snippet, check_ai_app_status_at, check_ai_app_status_at_with_key,
    check_claude_and_helper_status, check_claude_status_at, check_claude_status_at_with_key,
    connect_ai_app_at, connect_ai_app_at_with_key, connect_ai_app_checked_at, connect_claude_at,
    connect_claude_at_with_key, connect_claude_checked_at, current_ai_helper_key,
    default_ai_app_config_path, default_claude_config_path, disconnect_ai_app_at,
    disconnect_ai_app_at_with_key, disconnect_claude_at, disconnect_claude_at_with_key,
    is_our_entry, resolve_mcp_binary_path, verify_ai_helper_starts, AiAppConnectionStatus, AiAppId,
    ClaudeConnectionStatus, CLAUDE_SERVER_KEY,
};
pub use crew::{find_crew_helper, starter_crew, CrewHelper};
pub use demo::seed_demo_notebook;
pub use error::{
    classify_io_error, classify_sqlite_error, sanitize_plain_message, ErrorKindTag, Result,
    StashError, MSG_AI_START_FAILED, MSG_CLAUDE_NOT_INSTALLED, MSG_CORRUPT_NOTEBOOK,
    MSG_DISK_FULL, MSG_NOTEBOOK_LOCKED,
};
pub use folder_import::{
    format_plain_byte_size, preview_notes_folder_import, FolderImportPreview, FolderImportProgress,
    FolderImportResult, SkippedFileEntry,
};
pub use import::{
    normalize_memory_key, split_pasted_memories, ImportCommitResult, ImportPreview, ProposedMemory,
    IMPORTED_SOURCE_LABEL, MAX_IMPORT_PASTE_CHARS, MAX_IMPORT_PROPOSALS,
};
pub use librarian::{DEFAULT_ASK_WORD_BUDGET, MAX_ASK_WORD_BUDGET, MIN_ASK_WORD_BUDGET};
pub use models::{
    AppSettings, AskResult, Confidence, Disagreement, HandoffNote, Memory, MemoryFilter,
    MistakeEntry, NotFoundInfo, NotebookHealth, NotebookProblemKind, Passage, PassageKind,
    SearchMode, SearchSavings, TextSize, TodaySummary, TrustLabel,
};
pub use notes::{
    convert_wikilinks_to_markdown, effective_note_trust, extract_note_links,
    is_hidden_or_system_entry, is_shortcut_extension, is_symlink_or_reparse,
    sanitize_segment_for_note_name, serialize_frontmatter_and_body, validate_relative_note_path,
    ForgottenNoteSummary, NoteDocument, NoteFilter, NoteFrontmatter, NotePrivacy, NoteReadResult,
    NoteSectionOutline, NoteSource, NoteSummary, NoteTaskItem, NoteTrust, PendingAiNoteProposal,
    ProjectDetail, ProjectSummary, ProjectTaskEntry, SaveNoteInput, PRIVATE_NOTE_NOTICE,
    AI_NOTE_WRITE_LIMIT_PER_MINUTE, DEFAULT_READ_NOTE_FULL_MAX_WORDS, FORGOTTEN_NOTES_DIRNAME,
    MAX_AI_NOTE_WRITE_CHARS, MAX_NOTE_CHARS, MAX_NOTE_PATH_CHARS, MAX_NOTE_TITLE_CHARS,
    NOTES_DIRNAME, PROJECTS_SUBDIR, PROJECT_OVERVIEW_FILENAME,
};
pub use portable::{
    inspect_portable_bundle, parse_and_validate_portable_bundle, PortableHandoffEntry,
    PortableImportMode, PortableImportResult, PortableMemoryEntry, PortableMistakeEntry,
    PortableNotebookBundle, PortableNotebookPreview, MAX_PORTABLE_BUNDLE_BYTES,
    PORTABLE_FILE_EXTENSION, PORTABLE_FORMAT_V1, PORTABLE_FORMAT_V2,
};
pub use capture::{CaptureReport, CaptureSettings, CaptureSkip};
pub use errand::{classify_errand, hidden_notes_line, ErrandKind, ErrandResult, ProjectReference};
pub use skills::{
    format_skill_for_ai, format_skills_for_ai, SkillDocument, SkillSource, SkillStatus, SkillSummary,
    SkillsForAi,
};
pub use team::{
    helper_key_from_reported, helper_message_notice, Actor, Claim, DecisionItem, DoNot, FactFinding,
    HelperStatus, ReviewItem, TeamMessage, WatchOut, WhyResult, USER_MESSAGE_NOTICE,
};
pub use storage::{
    DB_FILENAME,
    NewMemoryInput, Notebook, AI_FORGET_LIMIT_PER_MINUTE, AI_REMEMBER_LIMIT_PER_MINUTE,
    AI_SOURCE_LABEL, DEFAULT_AGEING_DAYS, FORGOTTEN_RETENTION_DAYS, MAX_MEMORY_CHARS,
    MAX_NOTE_FIELD_CHARS, MAX_QUESTION_CHARS,
};

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::{Duration, Utc};
    use tempfile::TempDir;

    #[test]
    fn remembers_green_and_rejects_storing_grey() {
        let nb = Notebook::open_in_memory().unwrap();
        let mem = nb
            .remember("Maya grows cherry tomatoes on her sunny balcony.", "Direct note", None)
            .unwrap();
        assert_eq!(mem.effective_label, TrustLabel::Green);
        assert_eq!(mem.plain_label, "I know this");
        assert!(!mem.is_replaced);

        // Grey ("I don't know this yet") must NEVER be stored as a fact.
        let err = nb
            .remember_with_label(
                "Unknown favorite color",
                "Guess",
                TrustLabel::Grey,
                None,
                Utc::now(),
            )
            .unwrap_err();
        assert!(matches!(err, StashError::InvalidInput(_)));
    }

    #[test]
    fn green_memory_ages_to_yellow_and_reconfirm_restores_green() {
        let nb = Notebook::open_in_memory().unwrap();
        let now = Utc::now();
        let old_time = now - Duration::days(95);

        let saved = nb
            .remember_with_label(
                "Sam keeps spare wood glue on the top shelf.",
                "Workshop chat",
                TrustLabel::Green,
                None,
                old_time,
            )
            .unwrap();

        // At current time (> 90 days default), it should automatically read as Yellow.
        let fetched = nb.get_memory_at(&saved.id, now).unwrap().unwrap();
        assert_eq!(fetched.stored_label, TrustLabel::Green);
        assert_eq!(fetched.effective_label, TrustLabel::Yellow);
        assert_eq!(fetched.plain_label, "I think this");
        assert!(fetched.aged_to_yellow);

        // Raising ageing threshold to 120 days makes it Green again without mutating history.
        nb.set_ageing_days(120).unwrap();
        let fetched_120 = nb.get_memory_at(&saved.id, now).unwrap().unwrap();
        assert_eq!(fetched_120.effective_label, TrustLabel::Green);

        // Resetting back to 90 days and re-confirming restores Green permanently.
        nb.set_ageing_days(90).unwrap();
        let confirmed = nb.confirm_at(&saved.id, now).unwrap();
        assert_eq!(confirmed.effective_label, TrustLabel::Green);
        assert!(!confirmed.aged_to_yellow);
    }

    #[test]
    fn replacement_hides_old_memory_and_links_both_ways() {
        let nb = Notebook::open_in_memory().unwrap();
        let old = nb
            .remember("Book club meets on Mondays at 6 PM.", "Initial chat", None)
            .unwrap();
        let updated = nb
            .correct(
                &old.id,
                "Book club meets on Thursdays at 7 PM.",
                Some("Updated directly"),
            )
            .unwrap();

        assert_eq!(updated.replaces_id.as_deref(), Some(old.id.as_str()));
        assert!(!updated.is_replaced);

        let old_reloaded = nb.get_memory(&old.id).unwrap().unwrap();
        assert!(old_reloaded.is_replaced);
        assert_eq!(
            old_reloaded.replaced_by_id.as_deref(),
            Some(updated.id.as_str())
        );

        // Active list excludes replaced; Replaced filter includes it.
        let active = nb.list_memories(MemoryFilter::Active, None).unwrap();
        assert_eq!(active.len(), 1);
        assert_eq!(active[0].id, updated.id);

        let replaced = nb.list_memories(MemoryFilter::Replaced, None).unwrap();
        assert_eq!(replaced.len(), 1);
        assert_eq!(replaced[0].id, old.id);

        // Librarian ask() must return the new memory and never the replaced one.
        let answer = nb.ask("When does book club meet?").unwrap();
        assert_eq!(answer.passages.len(), 1);
        assert_eq!(answer.passages[0].quote, "Book club meets on Thursdays at 7 PM.");
    }

    #[test]
    fn librarian_returns_small_exact_quotes_with_savings_and_grey_on_miss() {
        let nb = Notebook::open_in_memory().unwrap();
        for i in 0..12 {
            nb.remember(
                &format!("Garden note #{i}: raised cedar beds need steady morning sunlight and rich compost for tomatoes."),
                "Garden journal",
                None,
            )
            .unwrap();
        }
        nb.remember(
            "Elena bakes cardamom buns on rainy Sundays using fresh-ground green cardamom pods.",
            "Baking chat",
            None,
        )
        .unwrap();

        let answer = nb.ask("What does Elena bake on rainy Sundays?").unwrap();
        assert!(!answer.passages.is_empty());
        assert!(answer.passages.len() <= 6);
        assert_eq!(
            answer.passages[0].quote,
            "Elena bakes cardamom buns on rainy Sundays using fresh-ground green cardamom pods."
        );
        assert_eq!(answer.passages[0].source, "Baking chat");
        assert_eq!(answer.passages[0].plain_label, "I know this");
        assert_eq!(answer.confidence, Confidence::High);
        assert!(answer.savings.saved_words > 0);
        assert!(answer.savings.searched_words > answer.savings.returned_words);

        // Cap check: even when 12 notes match "garden tomatoes", ask() returns at most 6 passages!
        let garden_answer = nb.ask("Tell me about the garden tomatoes and cedar beds").unwrap();
        assert!(garden_answer.passages.len() >= 3);
        assert!(garden_answer.passages.len() <= 6);

        // Grey check: unrelated question returns 0 passages and Grey "I don't know this yet"
        let miss = nb.ask("What is the spacecraft launch trajectory to Jupiter?").unwrap();
        assert!(miss.passages.is_empty());
        assert_eq!(miss.confidence, Confidence::Low);
        let nf = miss.not_found.expect("expected grey not_found");
        assert_eq!(nf.trust_label, TrustLabel::Grey);
        assert_eq!(nf.plain_label, "I don't know this yet");
    }

    #[test]
    fn hybrid_and_keyword_modes_both_work() {
        let nb = Notebook::open_in_memory().unwrap();
        nb.remember(
            "Nora tracks her watercolor painting supplies in a blue tin box.",
            "Art notes",
            None,
        )
        .unwrap();

        let hybrid = nb
            .ask_with_mode("Where are Nora's watercolor supplies?", SearchMode::Hybrid)
            .unwrap();
        assert_eq!(hybrid.passages.len(), 1);
        assert_eq!(hybrid.search_mode, SearchMode::Hybrid);

        let keyword = nb
            .ask_with_mode("Where are Nora's watercolor supplies?", SearchMode::Keyword)
            .unwrap();
        assert_eq!(keyword.passages.len(), 1);
        assert_eq!(keyword.search_mode, SearchMode::Keyword);
    }

    #[test]
    fn librarian_detects_disagreements_and_warns_about_mistakes() {
        let nb = Notebook::open_in_memory().unwrap();
        nb.remember("Liam loves drinking dark roast coffee every morning.", "Old chat", None)
            .unwrap();
        nb.remember("Liam avoids drinking coffee because it upsets his stomach.", "Recent chat", None)
            .unwrap();
        nb.log_mistake(
            "coffee recommendation",
            "Researcher",
            "Suggested espresso blends without checking caffeine sensitivity.",
            "Always check whether herbal tea is preferred before suggesting coffee.",
        )
        .unwrap();

        let ans = nb.ask("What coffee does Liam drink?").unwrap();
        assert_eq!(ans.passages.len(), 2);
        assert!(!ans.disagreements.is_empty(), "expected disagreement to be detected");
        assert!(!ans.warnings.is_empty(), "expected mistake warning to surface");
        assert_ne!(ans.confidence, Confidence::High);
    }

    #[test]
    fn persists_to_disk_and_seeds_fictional_demo() {
        let tmp = TempDir::new().unwrap();
        {
            let nb = Notebook::open_in_dir(tmp.path()).unwrap();
            seed_demo_notebook(&nb).unwrap();
        }

        // Reopen from disk to prove SQLite persistence
        let nb2 = Notebook::open_in_dir(tmp.path()).unwrap();
        let summary = nb2.today_summary().unwrap();
        assert!(summary.total_green_memories >= 4);
        assert!(summary.total_yellow_memories >= 2);
        assert_eq!(summary.replaced_memories.len(), 1);
        assert!(!nb2.list_handoff_notes().unwrap().is_empty());
        assert!(!nb2.list_mistakes().unwrap().is_empty());

        // Export & wipe
        let md = nb2.export_markdown().unwrap();
        assert!(md.contains("My Stash Notebook"));
        assert!(md.contains("cherry tomatoes"));

        nb2.delete_everything().unwrap();
        assert!(nb2.list_memories(MemoryFilter::All, None).unwrap().is_empty());
    }

    #[test]
    fn forget_removes_memory_and_cleans_search_index() {
        let nb = Notebook::open_in_memory().unwrap();
        let mem = nb
            .remember("Toby practices acoustic guitar every Saturday morning.", "Hobby note", None)
            .unwrap();
        assert_eq!(nb.ask("acoustic guitar").unwrap().passages.len(), 1);

        assert!(nb.forget(&mem.id).unwrap());
        assert!(nb.get_memory(&mem.id).unwrap().is_none());
        let after = nb.ask("acoustic guitar").unwrap();
        assert!(after.passages.is_empty());
        assert_eq!(after.not_found.unwrap().trust_label, TrustLabel::Grey);
    }

    #[test]
    fn detects_conflicting_days_and_partial_missing_topics() {
        let nb = Notebook::open_in_memory().unwrap();
        nb.remember(
            "Neighborhood ceramics class meets on Tuesdays at the community center.",
            "Spring flyer",
            None,
        )
        .unwrap();
        nb.remember(
            "Neighborhood ceramics class meets on Fridays at the community center.",
            "Text message",
            None,
        )
        .unwrap();

        let ans = nb
            .ask("When does neighborhood ceramics class meet and what is the pottery kiln temperature?")
            .unwrap();
        assert_eq!(ans.passages.len(), 2);
        assert!(!ans.disagreements.is_empty());
        let nf = ans.not_found.expect("expected partial missing topic");
        assert_eq!(nf.trust_label, TrustLabel::Grey);
        assert!(nf.missing_topics.iter().any(|t| t.contains("kiln") || t.contains("temperature")));
    }

    #[test]
    fn a_nearby_note_is_not_passed_off_as_the_answer() {
        let nb = Notebook::open_in_memory().unwrap();
        nb.remember("My dog is called Biscuit.", "user told me", None).unwrap();
        nb.remember("My sister Mia's birthday is 4 March.", "user told me", None).unwrap();
        nb.remember("I'm allergic to peanuts.", "user told me", None).unwrap();

        // Asking about mom must not be answered with the sister's birthday as fact
        let mom = nb.ask("What's my mom's birthday?").unwrap();
        let nf = mom.not_found.expect("mom is not in the notebook");
        assert_eq!(nf.missing_topics, vec!["mom".to_string()]);
        assert_eq!(mom.confidence, Confidence::Low);
        assert!(!nf.missing_topics.iter().any(|t| t.contains("what")));

        // Possessives and answer-type words still match cleanly
        let sister = nb.ask("What is my sister's birthday?").unwrap();
        assert!(sister.not_found.is_none());
        assert_eq!(sister.passages[0].quote, "My sister Mia's birthday is 4 March.");
        let dog = nb.ask("What is my dog\u{2019}s name?").unwrap();
        assert!(dog.not_found.is_none());
        assert_eq!(dog.passages[0].quote, "My dog is called Biscuit.");
        assert_eq!(dog.confidence, Confidence::High);
    }

    #[test]
    fn a_miss_saves_no_words() {
        let nb = Notebook::open_in_memory().unwrap();
        nb.remember("Toby practices acoustic guitar every Saturday morning.", "Hobby note", None)
            .unwrap();
        let miss = nb.ask("What car do I drive?").unwrap();
        assert!(miss.passages.is_empty());
        assert_eq!(miss.savings.saved_words, 0);
        assert_eq!(miss.savings.saved_words_today, 0);

        let hit = nb.ask("When does Toby practice guitar?").unwrap();
        assert!(hit.savings.saved_words_today == hit.savings.saved_words);
    }

    #[test]
    fn soft_forget_is_recoverable_for_30_days_then_purged() {
        let nb = Notebook::open_in_memory().unwrap();
        let t0 = Utc::now();
        let mem = nb
            .remember_with_label(
                "Harper keeps heirloom marigold seeds in a labeled glass jar.",
                "Garden note",
                TrustLabel::Green,
                None,
                t0,
            )
            .unwrap();

        // Forget moves it into Recently forgotten (hidden from active & ask)
        assert!(nb.forget_at(&mem.id, t0).unwrap());
        assert!(nb.get_memory_at(&mem.id, t0).unwrap().is_none());
        assert!(nb
            .ask_with_options("marigold seeds", SearchMode::Hybrid, t0)
            .unwrap()
            .passages
            .is_empty());

        let bin = nb.list_memories_at(MemoryFilter::Forgotten, None, t0 + Duration::days(5)).unwrap();
        assert_eq!(bin.len(), 1);
        assert!(bin[0].is_forgotten);
        assert_eq!(bin[0].forgotten_days_left, Some(25));

        // Undo restores it cleanly back into active search
        let restored = nb.restore_at(&mem.id, t0 + Duration::days(5)).unwrap();
        assert!(!restored.is_forgotten);
        assert_eq!(
            nb.ask_with_options("marigold seeds", SearchMode::Hybrid, t0 + Duration::days(5))
                .unwrap()
                .passages
                .len(),
            1
        );

        // Forget again; after 30+ days it is permanently purged
        let t1 = t0 + Duration::days(6);
        assert!(nb.forget_at(&mem.id, t1).unwrap());
        let after_31 = t1 + Duration::days(31);
        let expired_bin = nb.list_memories_at(MemoryFilter::Forgotten, None, after_31).unwrap();
        assert!(expired_bin.is_empty());
        assert!(nb.restore_at(&mem.id, after_31).is_err());
    }

    #[test]
    fn input_caps_reject_oversized_fields_with_plain_errors() {
        let nb = Notebook::open_in_memory().unwrap();

        let big_mem = "m".repeat(MAX_MEMORY_CHARS + 1);
        let err = nb.remember(&big_mem, "Direct", None).unwrap_err();
        assert!(matches!(err, StashError::InvalidInput(_)));
        assert!(err.to_string().contains("2000"));

        let big_q = "q".repeat(MAX_QUESTION_CHARS + 1);
        let q_err = nb.ask(&big_q).unwrap_err();
        assert!(matches!(q_err, StashError::InvalidInput(_)));
        assert!(q_err.to_string().contains("500"));

        let big_note = "n".repeat(MAX_NOTE_FIELD_CHARS + 1);
        let h_err = nb
            .add_handoff_note("Planner", "Writer", "Topic", &big_note, "Next")
            .unwrap_err();
        assert!(matches!(h_err, StashError::InvalidInput(_)));

        let m_err = nb
            .log_mistake("Topic", "Writer", &big_note, "Keep it short")
            .unwrap_err();
        assert!(matches!(m_err, StashError::InvalidInput(_)));
    }

    #[test]
    fn only_the_user_can_make_an_ai_memory_green() {
        let nb = Notebook::open_in_memory().unwrap();
        let t0 = Utc::now();

        // An AI-saved memory always starts yellow ("I think this").
        let saved = nb
            .ai_remember_at("Rowan's bike lock code is kept in the shed.", None, t0)
            .unwrap();
        assert_eq!(saved.stored_label, TrustLabel::Yellow);
        assert_eq!(saved.effective_label, TrustLabel::Yellow);
        assert_eq!(saved.plain_label, "I think this");

        // An AI correction is yellow too, even when it replaces a green memory.
        let user_mem = nb
            .remember("Rowan's allotment is plot 14.", "user told me", None)
            .unwrap();
        assert_eq!(user_mem.effective_label, TrustLabel::Green);
        let ai_fix = nb
            .ai_correct_at(&user_mem.id, "Rowan's allotment is plot 41.", t0)
            .unwrap();
        assert_eq!(ai_fix.effective_label, TrustLabel::Yellow);
        assert_eq!(ai_fix.source, AI_SOURCE_LABEL);

        // Tapping "Still true" in the app (the user's own confirm) makes it green.
        let confirmed = nb.confirm_at(&saved.id, t0).unwrap();
        assert_eq!(confirmed.effective_label, TrustLabel::Green);
        assert_eq!(confirmed.source, AI_SOURCE_LABEL);
    }

    #[test]
    fn ai_entry_points_enforce_source_label_and_rate_limits() {
        let nb = Notebook::open_in_memory().unwrap();
        let t0 = Utc::now();

        let mut ids = Vec::new();
        for i in 0..AI_REMEMBER_LIMIT_PER_MINUTE {
            let mem = nb
                .ai_remember_at(&format!("Fictional AI note #{i}"), None, t0)
                .unwrap();
            assert_eq!(mem.source, AI_SOURCE_LABEL);
            ids.push(mem.id);
        }

        // Next AI remember within the same minute must be rate-limited
        let flood_err = nb
            .ai_remember_at("One too many in the same minute", None, t0 + Duration::seconds(10))
            .unwrap_err();
        assert!(matches!(flood_err, StashError::RateLimited(_)));

        // Advancing past 60 seconds allows AI saves again
        let t_next = t0 + Duration::seconds(65);
        let updated = nb
            .ai_correct_at(&ids[0], "Updated fictional AI note #0", t_next)
            .unwrap();
        assert_eq!(updated.source, AI_SOURCE_LABEL);

        // AI forget rate limit stops mass deletion within a single minute
        for id in ids.iter().skip(1).take(AI_FORGET_LIMIT_PER_MINUTE) {
            assert!(nb.ai_forget_at(id, t_next).unwrap());
        }
        let wipe_err = nb
            .ai_forget_at(&updated.id, t_next + Duration::seconds(5))
            .unwrap_err();
        assert!(matches!(wipe_err, StashError::RateLimited(_)));
    }

    #[test]
    fn automatic_daily_backup_recovers_corrupted_notebook_cleanly() {
        let tmp = TempDir::new().unwrap();
        let saved_id = {
            let nb = Notebook::open_in_dir(tmp.path()).unwrap();
            let mem = nb
                .remember(
                    "Nora keeps heirloom sunflower seeds in the pantry.",
                    "Garden note",
                    None,
                )
                .unwrap();
            mem.id
        };

        // Automatic daily backup should already exist in tmp/backups/
        let backups = Notebook::list_valid_backups(tmp.path());
        assert_eq!(backups.len(), 1);

        // Corrupt the main notebook file with non-SQLite bytes
        let db_file = tmp.path().join("stash-notebook.db");
        std::fs::write(&db_file, b"corrupted-random-bytes-not-sqlite").unwrap();

        let err = match Notebook::open_in_dir(tmp.path()) {
            Ok(_) => panic!("expected corrupt notebook error"),
            Err(e) => e,
        };
        assert_eq!(err.kind_tag(), ErrorKindTag::CorruptNotebook);
        let health = Notebook::health_from_error(tmp.path(), &err);
        assert!(!health.healthy);
        assert_eq!(health.problem, NotebookProblemKind::Corrupt);
        assert!(health.has_backup);
        assert!(!health.message.contains("SQLITE"));

        // Restore from automatic daily backup brings the saved memory back
        let restored_nb = Notebook::restore_from_latest_backup(tmp.path()).unwrap();
        let reloaded = restored_nb.get_memory(&saved_id).unwrap().unwrap();
        assert!(reloaded.text.contains("heirloom sunflower seeds"));
    }

    #[test]
    fn classifies_locked_disk_full_claude_missing_and_ai_start_failure_in_plain_words() {
        // Disk full (Windows os error 112 / POSIX 28)
        let full_io = std::io::Error::from_raw_os_error(112);
        let full_err = StashError::Io(full_io);
        assert_eq!(full_err.kind_tag(), ErrorKindTag::DiskFull);
        let full_msg = full_err.friendly_message();
        assert!(full_msg.contains("out of storage space"));
        assert!(!full_msg.contains("112"));

        // Locked file (Windows os error 32)
        let lock_io = std::io::Error::from_raw_os_error(32);
        let lock_err = StashError::Io(lock_io);
        assert_eq!(lock_err.kind_tag(), ErrorKindTag::NotebookLocked);
        let lock_msg = lock_err.friendly_message();
        assert!(lock_msg.contains("another program is using it"));
        assert!(!lock_msg.contains("32"));

        // Claude not installed (parent Claude directory absent)
        let tmp = TempDir::new().unwrap();
        let missing_claude_cfg = tmp
            .path()
            .join("MissingClaudeAppFolder")
            .join("claude_desktop_config.json");
        let status = check_claude_status_at(&missing_claude_cfg);
        assert!(!status.claude_installed);
        assert!(status.status_message.contains("does not appear to be installed"));

        let missing_err = connect_claude_checked_at(
            &missing_claude_cfg,
            std::path::Path::new("nonexistent-stash-mcp-bin"),
            tmp.path(),
        )
        .unwrap_err();
        assert_eq!(missing_err.kind_tag(), ErrorKindTag::ClaudeNotInstalled);

        // AI helper failing to start (missing binary when Claude folder exists)
        let existing_claude_dir = tmp.path().join("Claude");
        std::fs::create_dir_all(&existing_claude_dir).unwrap();
        let cfg = existing_claude_dir.join("claude_desktop_config.json");
        let start_err = connect_claude_checked_at(
            &cfg,
            &tmp.path().join("missing-stash-mcp.exe"),
            tmp.path(),
        )
        .unwrap_err();
        assert_eq!(start_err.kind_tag(), ErrorKindTag::AiConnectionFailed);
        assert!(!start_err.friendly_message().contains("missing-stash-mcp.exe"));

        // Path & error-code sanitizer strips accidental raw paths
        let raw_leaky = format!("Error SQLITE_BUSY at {}sample/notebook.db (os error 5)", "/home/");
        let scrubbed = sanitize_plain_message(&raw_leaky);
        assert!(!scrubbed.contains("SQLITE_BUSY"));
        assert!(!scrubbed.contains("/home/"));
        assert!(!scrubbed.contains("os error"));
    }

    #[test]
    fn persists_text_size_accessibility_setting() {
        let tmp = TempDir::new().unwrap();
        let nb = Notebook::open_in_dir(tmp.path()).unwrap();
        assert_eq!(nb.get_settings().unwrap().text_size, TextSize::Normal);

        nb.set_text_size(TextSize::Large).unwrap();
        assert_eq!(nb.get_settings().unwrap().text_size, TextSize::Large);

        nb.set_text_size(TextSize::ExtraLarge).unwrap();
        drop(nb);

        let reopened = Notebook::open_in_dir(tmp.path()).unwrap();
        assert_eq!(reopened.get_settings().unwrap().text_size, TextSize::ExtraLarge);
    }

    #[test]
    fn own_allergy_surfaces_on_health_questions_with_no_shared_words() {
        let nb = Notebook::open_in_memory().unwrap();
        nb.remember("I'm allergic to penicillin.", "user told me", None).unwrap();
        nb.remember("I take metformin with breakfast every morning.", "user told me", None)
            .unwrap();
        nb.remember("Our boiler was serviced in October.", "user told me", None).unwrap();

        for q in [
            "Can the doctor give me amoxicillin?",
            "Which antibiotics are safe for me?",
            "What should I tell the dentist?",
        ] {
            let ans = nb.ask(q).unwrap();
            assert!(
                ans.passages.iter().any(|p| p.quote == "I'm allergic to penicillin."),
                "allergy must surface for: {q}"
            );
            assert!(
                !ans.passages.iter().any(|p| p.quote.contains("boiler")),
                "unrelated note leaked into: {q}"
            );
        }
    }

    #[test]
    fn one_differently_worded_word_does_not_make_an_answer_related_only() {
        let nb = Notebook::open_in_memory().unwrap();
        nb.remember("My library card expires in May.", "user told me", None).unwrap();
        nb.remember("I get my hair cut at Snips on Bridge Road.", "user told me", None)
            .unwrap();

        nb.remember("Our boiler was serviced in October by Hughes Heating.", "user told me", None)
            .unwrap();
        nb.remember("Graham's passport expires on 19 November 2028.", "user told me", None)
            .unwrap();

        for (q, expected) in [
            ("When does my library card run out?", "expires in May"),
            ("Which hair salon do I go to?", "Snips on Bridge Road"),
            // a thing (boiler, passport) is the topic, not just the "who"
            ("When was the boiler looked at?", "Hughes Heating"),
            ("When does Graham's passport run out?", "19 November 2028"),
        ] {
            let ans = nb.ask(q).unwrap();
            assert!(ans.passages.iter().any(|p| p.quote.contains(expected)), "{q}");
            assert!(ans.not_found.is_none(), "{q} wrongly flagged: {:?}", ans.not_found);
            assert_ne!(ans.confidence, Confidence::Low, "{q}");
        }
    }

    #[test]
    fn a_missing_person_or_thing_is_still_flagged() {
        let nb = Notebook::open_in_memory().unwrap();
        nb.remember("My sister's phone number is 07700 900123.", "user told me", None)
            .unwrap();
        nb.remember("The car MOT is due in March.", "user told me", None).unwrap();

        for (q, subject) in [
            ("What's my brother's phone number?", "brother"),
            ("When is the van MOT due?", "van"),
        ] {
            let ans = nb.ask(q).unwrap();
            let nf = ans.not_found.unwrap_or_else(|| panic!("{q} should be related only"));
            assert!(nf.missing_topics.iter().any(|t| t == subject), "{q}: {:?}", nf.missing_topics);
            assert_eq!(ans.confidence, Confidence::Low, "{q}");
        }
    }

    #[test]
    fn food_questions_surface_food_allergies_not_medicine_notes() {
        let nb = Notebook::open_in_memory().unwrap();
        nb.remember("I'm allergic to penicillin.", "user told me", None).unwrap();
        nb.remember("I'm allergic to peanuts.", "user told me", None).unwrap();

        let dinner = nb.ask("What should I cook for dinner tonight?").unwrap();
        assert!(dinner.passages.iter().any(|p| p.quote.contains("peanuts")));
        assert!(!dinner.passages.iter().any(|p| p.quote.contains("penicillin")));

        // A medicine question still gets both
        let pills = nb.ask("Can I take this medicine with food?").unwrap();
        assert!(pills.passages.iter().any(|p| p.quote.contains("penicillin")));
    }

    #[test]
    fn safety_words_match_whole_words_only() {
        let nb = Notebook::open_in_memory().unwrap();
        nb.remember("I'm allergic to penicillin.", "user told me", None).unwrap();

        // "eat" inside "theater", "pain" inside "painting", "dip" inside "diploma"
        for q in [
            "Where is the theater?",
            "When is the painting class?",
            "Where did I put my diploma?",
        ] {
            let ans = nb.ask(q).unwrap();
            assert!(ans.passages.is_empty(), "allergy should not surface for: {q}");
        }
    }

    #[test]
    fn ai_can_save_a_whole_introduction_in_one_minute() {
        let nb = Notebook::open_in_memory().unwrap();
        // A beginner describing themselves in one chat easily produces 15-20 notes.
        for i in 0..20 {
            nb.ai_remember(&format!("Fictional intro fact number {i} about kites."), None)
                .unwrap();
        }
    }

    #[test]
    fn bring_your_memories_splits_messy_paste_flags_duplicates_and_imports_yellow_only_after_review() {
        let nb = Notebook::open_in_memory().unwrap();
        nb.remember("Maya prefers oat milk in her afternoon tea.", "You told me directly", None)
            .unwrap();

        // Fictional messy paste mimicking ChatGPT's "Manage memories" dialog + bullets + duplicates
        let messy_paste = "\
            Manage memories\n\
            Saved memories\n\
            ---\n\
            • Maya prefers oat milk in her afternoon tea!  \tDelete\n\
            Updated yesterday\n\
            1. Maya lives in Bristol with her terrier Barnaby.\tDelete\n\
            - [x] Maya is allergic to kiwi fruit.\n\
            *   Maya’s sister Nora teaches cello on Wednesdays.  \n\
            2) maya is allergic to kiwi fruit!\n\
            Delete all\n\
        ";

        // 1. Preview MUST NOT write anything to the notebook
        let preview = nb.preview_import(messy_paste).unwrap();
        assert_eq!(
            nb.list_memories(MemoryFilter::All, None).unwrap().len(),
            1,
            "preview_import must never save without review"
        );
        assert_eq!(preview.duplicate_in_paste_count, 1, "second kiwi line collapsed");
        assert_eq!(preview.already_in_notebook_count, 1, "oat milk flagged as already in notebook");
        assert_eq!(preview.proposals.len(), 4);

        let oat_prop = preview
            .proposals
            .iter()
            .find(|p| p.text.contains("oat milk"))
            .expect("oat milk proposal");
        assert!(oat_prop.already_exists);
        assert!(!oat_prop.default_keep);

        let new_props: Vec<&ProposedMemory> =
            preview.proposals.iter().filter(|p| p.default_keep).collect();
        assert_eq!(new_props.len(), 3);

        // 2. Also test splitting a freeform multi-sentence paragraph (keeping "Dr." intact)
        let para_preview = nb
            .preview_import(
                "My dentist is Dr. Patel on Park Street. I prefer metric weights when baking bread; I bake sourdough every Sunday.",
            )
            .unwrap();
        assert_eq!(para_preview.proposals.len(), 3);
        assert!(para_preview.proposals[0].text.contains("Dr. Patel"));

        // 3. User edits one proposal, skips one, and accidentally passes the existing duplicate too
        let reviewed = vec![
            "Maya prefers oat milk in her afternoon tea.".to_string(),
            "Maya lives in Bristol with her golden terrier Barnaby.".to_string(),
            "Maya is allergic to kiwi fruit.".to_string(),
        ];
        let commit = nb.save_imported_memories(&reviewed).unwrap();
        assert_eq!(commit.skipped_duplicates, 1);
        assert_eq!(commit.saved.len(), 2);

        for saved in &commit.saved {
            assert_eq!(saved.stored_label, TrustLabel::Yellow);
            assert_eq!(saved.effective_label, TrustLabel::Yellow);
            assert_eq!(saved.plain_label, "I think this");
            assert_eq!(saved.source, "Imported");
        }

        // 4. Confirming an imported yellow note turns it green ("I know this")
        let confirmed = nb.confirm(&commit.saved[0].id).unwrap();
        assert_eq!(confirmed.effective_label, TrustLabel::Green);
        assert_eq!(confirmed.plain_label, "I know this");
        assert_eq!(confirmed.source, "Imported");
    }

    #[test]
    fn unstated_property_marks_related_only_while_stated_property_answers_confidently() {
        let nb = Notebook::open_in_memory().unwrap();
        nb.remember(
            "Our family car passed its annual MOT inspection in October.",
            "Notebook",
            None,
        )
        .unwrap();
        nb.remember("Our front door is painted sage green.", "Notebook", None)
            .unwrap();

        let unstated = nb.ask("What colour is the car?").unwrap();
        assert_eq!(unstated.passages.len(), 1);
        assert_eq!(unstated.confidence, Confidence::Low);
        let gap = unstated
            .not_found
            .expect("unstated property must report a Grey gap");
        assert_eq!(gap.trust_label, TrustLabel::Grey);
        assert!(
            gap.message.to_lowercase().contains("colour"),
            "gap should name the missing property: {}",
            gap.message
        );

        let stated = nb.ask("What colour is the front door?").unwrap();
        assert_eq!(stated.passages.len(), 1);
        assert!(stated.not_found.is_none());
        assert_eq!(stated.confidence, Confidence::High);
    }

    #[test]
    fn multi_fact_bullet_splits_into_separate_proposed_notes() {
        let nb = Notebook::open_in_memory().unwrap();
        let preview = nb
            .preview_import("• Is training for a 10k in April. Works as a school nurse.")
            .unwrap();
        assert_eq!(preview.proposals.len(), 2);
        assert_eq!(preview.proposals[0].text, "Is training for a 10k in April.");
        assert_eq!(preview.proposals[1].text, "Works as a school nurse.");
    }

    #[test]
    fn brand_single_source_matches_expected_today_values() {
        let b = brand();
        assert_eq!(b.app_name, "Stash");
        assert_eq!(b.app_name, APP_NAME);
        assert_eq!(b.mascot_name, "Pip");
        assert_eq!(b.ai_helper_key, "stash-notebook");
        assert_eq!(b.ai_helper_key, CLAUDE_SERVER_KEY);
        assert_eq!(b.window_title, "Stash — Friendly AI Memory");
        assert_eq!(b.data_dir_organization, "StashMemory");
        assert_eq!(b.data_dir_application, "Stash");
        assert!(b
            .legacy_data_dirs
            .iter()
            .any(|d| d.organization == "StashMemory" && d.application == "Stash"));
    }

    #[test]
    fn simulated_data_folder_rename_backs_up_first_and_moves_notebook_without_starting_empty() {
        let tmp = TempDir::new().unwrap();
        let old_dir = tmp.path().join("StashMemory").join("Stash");
        let new_dir = tmp.path().join("PocketPerch").join("PocketPerch");

        // 1. User builds up a real notebook under the old brand's folder
        let kept_id = {
            let old_nb = Notebook::open_in_dir(&old_dir).unwrap();
            let kept = old_nb
                .remember(
                    "Rowan bakes cardamom buns every Saturday morning.",
                    "You told me directly",
                    None,
                )
                .unwrap();
            let forgotten = old_nb
                .remember("Temporary grocery reminder.", "You told me directly", None)
                .unwrap();
            old_nb.forget(&forgotten.id).unwrap();
            old_nb
                .add_handoff_note(
                    "Planner",
                    "Writer",
                    "Autumn newsletter",
                    "Outlined three cosy baking tips.",
                    "Draft intro paragraph.",
                )
                .unwrap();
            old_nb.set_ageing_days(120).unwrap();
            kept.id
        };

        assert!(old_dir.join("stash-notebook.db").exists());
        assert!(!new_dir.exists());

        // 2. Simulate launching after a future data-folder rename
        let migrated_from =
            Notebook::migrate_from_legacy_dirs_if_needed(&new_dir, std::slice::from_ref(&old_dir))
                .unwrap();
        assert_eq!(migrated_from.as_deref(), Some(old_dir.as_path()));

        // 3. Old live DB was moved away, while a verified pre-rename safety backup remains in old_dir/backups
        assert!(
            !old_dir.join("stash-notebook.db").exists(),
            "old live DB must be moved so two divergent notebooks do not exist"
        );
        let pre_rename_backups: Vec<_> = std::fs::read_dir(old_dir.join("backups"))
            .unwrap()
            .flatten()
            .filter(|e| {
                e.file_name()
                    .to_string_lossy()
                    .starts_with("pre-rename-backup-")
            })
            .collect();
        assert_eq!(
            pre_rename_backups.len(),
            1,
            "must create a pre-rename safety backup in old_dir/backups before moving"
        );

        // 4. Opening new_dir finds every memory, forgotten item, handoff note, and setting intact
        let new_nb = Notebook::open_in_dir(&new_dir).unwrap();
        let active = new_nb.list_memories(MemoryFilter::Active, None).unwrap();
        assert_eq!(active.len(), 1);
        assert_eq!(active[0].id, kept_id);
        assert!(active[0].text.contains("cardamom buns"));
        assert_eq!(
            new_nb.list_memories(MemoryFilter::Forgotten, None).unwrap().len(),
            1
        );
        assert_eq!(new_nb.list_handoff_notes().unwrap().len(), 1);
        assert_eq!(new_nb.get_ageing_days().unwrap(), 120);
        assert!(
            !Notebook::list_valid_backups(&new_dir).is_empty(),
            "daily backups must also be available in the new folder"
        );

        // 5. Running migration again when new_dir already has a notebook is a safe no-op
        let second =
            Notebook::migrate_from_legacy_dirs_if_needed(&new_dir, std::slice::from_ref(&old_dir))
                .unwrap();
        assert!(second.is_none());
    }

    #[test]
    fn portable_notebook_round_trips_between_two_sandboxes_and_rejects_bad_files() {
        let tmp = TempDir::new().unwrap();
        let pc_a_dir = tmp.path().join("computer-a");
        let pc_b_dir = tmp.path().join("computer-b");
        let pc_c_dir = tmp.path().join("computer-c");

        let t0 = Utc::now() - Duration::days(10);
        let t1 = Utc::now() - Duration::days(3);
        let t2 = Utc::now() - Duration::days(1);

        // 1. Populate Computer A with green, yellow, replaced history, forgotten bin, handoffs, and mistakes
        let nb_a = Notebook::open_in_dir(&pc_a_dir).unwrap();
        let base_tea = nb_a
            .remember_with_label(
                "Clara drinks Earl Grey tea at breakfast.",
                "Morning chat",
                TrustLabel::Green,
                None,
                t0,
            )
            .unwrap();
        let corrected_tea = nb_a
            .correct_at(
                &base_tea.id,
                "Clara drinks rooibos tea at breakfast instead of Earl Grey.",
                Some("Updated by Clara"),
                t1,
            )
            .unwrap();
        let yellow_note = nb_a
            .remember_with_label(
                "Clara might enter the village pottery show in June.",
                "Imported",
                TrustLabel::Yellow,
                None,
                t1,
            )
            .unwrap();
        let forgotten_note = nb_a
            .remember_with_label(
                "Old parking permit number 441.",
                "You told me directly",
                TrustLabel::Green,
                None,
                t0,
            )
            .unwrap();
        nb_a.forget_at(&forgotten_note.id, t1).unwrap();
        nb_a.add_handoff_note_at(
            "Planner",
            "Writer",
            "Pottery exhibition bio",
            "Three short sentences highlighting stoneware mugs.",
            "Write warm bio.",
            t1,
        )
        .unwrap();
        nb_a.log_mistake_at(
            "Pottery firing",
            "Researcher",
            "Mixed up cone 6 and cone 10 temperatures.",
            "Always quote Clara's cone 6 electric kiln note.",
            t1,
        )
        .unwrap();

        // 2. Export portable bundle from Computer A and inspect its summary
        let (filename, bundle_bytes) = nb_a.export_portable_bundle_at(t2).unwrap();
        assert!(filename.starts_with("Stash-Notebook-"));
        assert!(filename.ends_with(".stashbook"));

        let preview = inspect_portable_bundle(&bundle_bytes, &filename).unwrap();
        assert_eq!(preview.active_memory_count, 2);
        assert_eq!(preview.replaced_history_count, 1);
        assert_eq!(preview.forgotten_bin_count, 1);
        assert_eq!(preview.crew_note_count, 2);

        // 3. Reject damaged, empty, binary/null, foreign, and oversized files with plain-English messages
        for (bad_label, bad_bytes) in [
            ("empty", Vec::new()),
            ("binary-null", b"not-a-notebook\0binary".to_vec()),
            ("corrupt-json", b"{ broken json".to_vec()),
            ("foreign-json", br#"{"hello":"from another app"}"#.to_vec()),
            (
                "wrong-format",
                br#"{"format":"other-app-v9","memories":[]}"#.to_vec(),
            ),
        ] {
            let err = inspect_portable_bundle(&bad_bytes, "bad.stashbook")
                .expect_err(bad_label);
            let msg = err.friendly_message();
            assert!(!msg.to_lowercase().contains("json"), "{bad_label}: {msg}");
            assert!(!msg.to_lowercase().contains("sqlite"), "{bad_label}: {msg}");
        }
        let oversized = vec![b' '; MAX_PORTABLE_BUNDLE_BYTES + 16];
        assert!(inspect_portable_bundle(&oversized, "huge.stashbook").is_err());

        // 4. Computer B already has one note; "Replace my notebook" backs up Computer B first, then replaces
        let nb_b = Notebook::open_in_dir(&pc_b_dir).unwrap();
        nb_b.remember(
            "Computer B temporary note before replace.",
            "You told me directly",
            None,
        )
        .unwrap();
        let rep_res = nb_b
            .import_portable_bundle_at(&bundle_bytes, PortableImportMode::Replace, t2)
            .unwrap();
        assert!(rep_res.backup_created, "Replace must create a safety backup first");
        let b_backups: Vec<_> = std::fs::read_dir(pc_b_dir.join("backups"))
            .unwrap()
            .flatten()
            .filter(|e| {
                e.file_name()
                    .to_string_lossy()
                    .contains("before-replace.db")
            })
            .collect();
        assert_eq!(b_backups.len(), 1);

        assert_eq!(nb_b.list_memories_at(MemoryFilter::Active, None, t2).unwrap().len(), 2);
        assert_eq!(nb_b.list_memories_at(MemoryFilter::Yellow, None, t2).unwrap().len(), 1);
        assert_eq!(nb_b.list_memories_at(MemoryFilter::Replaced, None, t2).unwrap().len(), 1);
        assert_eq!(nb_b.list_memories_at(MemoryFilter::Forgotten, None, t2).unwrap().len(), 1);
        assert_eq!(nb_b.list_handoff_notes_at(t2).unwrap().len(), 1);
        assert_eq!(nb_b.list_mistakes_at(t2).unwrap().len(), 1);
        let ask_b = nb_b.ask("What tea does Clara drink at breakfast?").unwrap();
        assert!(ask_b.passages[0].quote.contains("rooibos"));
        assert_eq!(ask_b.passages[0].memory_id, corrected_tea.id);
        let _ = yellow_note;

        // 5. Computer C tests "Add to my notebook": skips duplicates and keeps the newer correction!
        let nb_c = Notebook::open_in_dir(&pc_c_dir).unwrap();
        // Seed Computer C with the OLD base_tea note (before Computer A corrected it to rooibos!)
        // plus an already-identical yellow note and a unique local note.
        let (_, base_only_bytes) = {
            let tmp_seed = Notebook::open_in_memory().unwrap();
            // Insert exact `base_tea.id` at `t0` by round-tripping a 1-note bundle
            let single_bundle = serde_json::json!({
                "format": PORTABLE_FORMAT_V1,
                "appName": "Stash",
                "exportedAt": t0.to_rfc3339(),
                "exportedDateLabel": "2026-12-05",
                "ageingDays": 90,
                "searchMode": "hybrid",
                "textSize": "normal",
                "memories": [{
                    "id": base_tea.id,
                    "text": base_tea.text,
                    "source": base_tea.source,
                    "createdAt": t0.to_rfc3339(),
                    "updatedAt": t0.to_rfc3339(),
                    "confirmedAt": t0.to_rfc3339(),
                    "storedLabel": "green",
                    "replacesId": null,
                    "replacedById": null,
                    "deletedAt": null
                }],
                "handoffNotes": [],
                "mistakes": []
            });
            let _ = tmp_seed;
            ("seed.stashbook", serde_json::to_vec(&single_bundle).unwrap())
        };
        nb_c.import_portable_bundle_at(&base_only_bytes, PortableImportMode::Replace, t0)
            .unwrap();
        nb_c.remember_with_label(
            "Clara might enter the village pottery show in June.",
            "Imported",
            TrustLabel::Yellow,
            None,
            t0,
        )
        .unwrap();
        nb_c.remember_with_label(
            "Clara keeps spare glaze brushes in the blue tin.",
            "You told me directly",
            TrustLabel::Green,
            None,
            t0,
        )
        .unwrap();

        // Now merge Computer A's bundle (`t1` correction to rooibos + duplicate pottery note + forgotten note)
        let merge_res = nb_c
            .import_portable_bundle_at(&bundle_bytes, PortableImportMode::Add, t2)
            .unwrap();
        assert_eq!(merge_res.kept_newer_corrections, 1, "must apply Computer A's newer rooibos correction");
        assert!(merge_res.skipped_duplicates >= 2, "must skip existing base ID and duplicate pottery note");

        let active_c = nb_c.list_memories_at(MemoryFilter::Active, None, t2).unwrap();
        assert_eq!(active_c.len(), 3, "rooibos + pottery + glaze brushes");
        assert!(active_c.iter().any(|m| m.text.contains("rooibos")));
        assert!(!active_c.iter().any(|m| m.text.contains("drinks Earl Grey")));
        assert_eq!(
            nb_c.list_memories_at(MemoryFilter::Replaced, None, t2).unwrap().len(),
            1,
            "older Earl Grey note must be tucked away as replaced"
        );
    }

    #[test]
    fn ai_append_never_downgrades_a_verified_note_and_its_section_needs_a_check() {
        let sandbox = TempDir::new().unwrap();
        let nb = Notebook::open_in_dir(sandbox.path()).unwrap();
        let verified_on = Utc::now() - chrono::Duration::days(3);
        nb.save_note_at(
            SaveNoteInput {
                path: "Car.md".into(),
                title: Some("Car".into()),
                body: "## Insurance\n\nThe car insurance renews on 14 June with HarbourCover.\n".into(),
                project: None,
                tags: None,
                source: Some(NoteSource::You),
                trust: Some(NoteTrust::Verified),
                replaced_by: None,
                goal: None,
                status: None,
                next_step: None,
                privacy: None,
            },
            verified_on,
        )
        .unwrap();
        let before = nb.get_note("Car.md").unwrap().unwrap();

        nb.ai_append_to_note("Car.md", Some("Note"), "The insurer is SeaShield now.")
            .unwrap();
        let after = nb.get_note("Car.md").unwrap().unwrap();

        // The note keeps its own trust label and verification date.
        assert_eq!(after.summary.trust, NoteTrust::Verified);
        assert_eq!(after.summary.verified_at, before.summary.verified_at);
        assert_eq!(after.summary.effective_trust_label, TrustLabel::Green);
        let on_disk = std::fs::read_to_string(sandbox.path().join("Notes").join("Car.md")).unwrap();
        assert!(on_disk.contains("trust: verified"), "{on_disk}");
        assert!(on_disk.contains("The car insurance renews on 14 June"));

        // In answers, the user's section stays green and only the AI's section needs a check.
        let ans = nb.ask("When does the car insurance renew and who is the insurer?").unwrap();
        let user_part = ans.passages.iter().find(|p| p.quote.contains("14 June")).unwrap();
        assert_eq!(user_part.trust_label, TrustLabel::Green);
        if let Some(ai_part) = ans.passages.iter().find(|p| p.quote.contains("SeaShield")) {
            assert_eq!(ai_part.trust_label, TrustLabel::Yellow);
        }
    }

    #[test]
    fn a_one_line_verified_date_is_read_as_verified() {
        let sandbox = TempDir::new().unwrap();
        let notes_dir = sandbox.path().join("Notes");
        std::fs::create_dir_all(&notes_dir).unwrap();
        let recent = (Utc::now() - chrono::Duration::days(2)).format("%Y-%m-%d").to_string();
        std::fs::write(
            notes_dir.join("Boiler.md"),
            format!("---\ntitle: Boiler\nsource: you\ntrust: verified {recent}\n---\n# Boiler\n\n## Service\nHughes Heating serviced the boiler in October.\n"),
        )
        .unwrap();
        let nb = Notebook::open_in_dir(sandbox.path()).unwrap();
        nb.sync_notes_index_incremental().unwrap();
        let note = nb.get_note("Boiler.md").unwrap().unwrap();
        assert_eq!(note.summary.trust, NoteTrust::Verified);
        assert_eq!(note.summary.verified_at.as_deref(), Some(recent.as_str()));
        assert_eq!(note.summary.effective_trust_label, TrustLabel::Green);
    }

    #[test]
    fn markdown_notes_frontmatter_outside_edits_rebuild_forget_and_safety_guards() {
        let sandbox = TempDir::new().unwrap();
        let nb = Notebook::open_in_dir(sandbox.path()).unwrap();
        let now = Utc::now();

        // 1. Save a plain Markdown note with frontmatter inside a project subfolder
        let saved = nb
            .save_note_at(
                SaveNoteInput {
                    path: "Projects/Greenhouse Build/Glazing Quotes.md".into(),
                    title: Some("Glazing Quotes".into()),
                    body: "## Toughened Glass\n\nMeadow Glass quoted £420 for 4mm toughened panes.\n\n- [ ] Confirm delivery Friday\n- [x] Measure ridge beam\n\nSee [[Frame Timber]] for sill sizes.\n".into(),
                    project: Some("Greenhouse Build".into()),
                    tags: Some(vec!["greenhouse".into(), "budget".into()]),
                    source: Some(NoteSource::You),
                    trust: Some(NoteTrust::Verified),
                    replaced_by: None,
                    goal: None,
                    status: None,
                    next_step: None,
                    privacy: None,
                },
                now,
            )
            .unwrap();

        assert_eq!(saved.summary.title, "Glazing Quotes");
        assert_eq!(saved.summary.project.as_deref(), Some("Greenhouse Build"));
        assert_eq!(saved.summary.trust, NoteTrust::Verified);
        assert_eq!(saved.summary.effective_trust_label, TrustLabel::Green);
        assert_eq!(saved.summary.open_task_count, 1);
        assert_eq!(saved.open_tasks[0].text, "Confirm delivery Friday");
        assert_eq!(saved.outgoing_links, vec!["Frame Timber".to_string()]);

        // Verify real plain `.md` file exists on disk and opens cleanly as UTF-8 Markdown
        let disk_file = nb
            .notes_dir()
            .join("Projects")
            .join("Greenhouse Build")
            .join("Glazing Quotes.md");
        assert!(disk_file.exists());
        let raw_on_disk = std::fs::read_to_string(&disk_file).unwrap();
        assert!(raw_on_disk.starts_with("---\ntitle: Glazing Quotes\n"));
        assert!(raw_on_disk.contains("Meadow Glass quoted £420"));

        // 2. Simulate an OUTSIDE edit in Notepad/Obsidian (including a brand-new frontmatter-free note)
        let edited_raw = raw_on_disk.replace("£420", "£395 with free kerbside drop");
        std::fs::write(&disk_file, &edited_raw).unwrap();

        let plain_external = nb.notes_dir().join("Quick Allotment List.md");
        std::fs::write(
            &plain_external,
            "# Quick Allotment List\n\nPick up compost bags and brassica netting.\n",
        )
        .unwrap();

        // Also drop hidden/binary/oversized files into Notes/ to verify they are safely skipped
        std::fs::write(nb.notes_dir().join(".obsidian-workspace"), "hidden").unwrap();
        std::fs::write(nb.notes_dir().join("binary.md"), b"bad\0binary\0note").unwrap();
        let huge = "a".repeat(MAX_NOTE_CHARS + 10);
        std::fs::write(nb.notes_dir().join("too-big.md"), huge.as_bytes()).unwrap();

        let changed = nb.sync_notes_index_incremental().unwrap();
        assert!(changed >= 2, "must detect edited note and new external note");

        let reloaded = nb
            .get_note_at("Projects/Greenhouse Build/Glazing Quotes.md", now)
            .unwrap()
            .unwrap();
        assert!(reloaded.body.contains("£395 with free kerbside drop"));

        let all_notes = nb.list_notes_at(NoteFilter::All, None, None, None, now).unwrap();
        assert_eq!(
            all_notes.len(),
            2,
            "hidden, binary, and >500k-char files must be skipped"
        );

        // 3. Wipe the SQLite note index tables completely and prove `rebuild_notes_index` reconstructs everything
        nb.conn
            .execute_batch(
                "DELETE FROM note_sections_fts;
                 DELETE FROM note_sections;
                 DELETE FROM note_links;
                 DELETE FROM notes_index;",
            )
            .unwrap();
        assert_eq!(
            nb.conn
                .query_row("SELECT COUNT(*) FROM notes_index", [], |r| r.get::<_, i64>(0))
                .unwrap(),
            0
        );

        let mut last_progress = (0usize, 0usize);
        let rebuilt_count = nb
            .rebuild_notes_index_with_progress(|done, total| {
                last_progress = (done, total);
            })
            .unwrap();
        assert_eq!(rebuilt_count, 2);
        assert_eq!(last_progress.0, last_progress.1);

        let after_rebuild = nb
            .get_note_at("Projects/Greenhouse Build/Glazing Quotes.md", now)
            .unwrap()
            .unwrap();
        assert!(after_rebuild.body.contains("£395 with free kerbside drop"));
        assert_eq!(after_rebuild.open_tasks.len(), 1);

        // 4. Forget moves the note to `Notes/.forgotten/` for 30 days, and Undo restores it cleanly
        let outside_sentinel = sandbox.path().join("outside-sentinel.md");
        std::fs::write(&outside_sentinel, "do not touch").unwrap();

        let forgotten = nb.forget_note_at("Quick Allotment List.md", now).unwrap();
        assert!(!plain_external.exists());
        assert_eq!(nb.list_forgotten_notes_at(now).unwrap().len(), 1);
        assert!(outside_sentinel.exists(), "nothing outside Notes/ is ever touched");

        let restored = nb
            .restore_forgotten_note_at(&forgotten.trash_id, now)
            .unwrap();
        assert_eq!(restored.summary.path, "Quick Allotment List.md");
        assert!(plain_external.exists());
        assert_eq!(nb.list_forgotten_notes_at(now).unwrap().len(), 0);

        // 5. Reject path traversal, absolute paths, dot-files, reserved names, shortcuts, and >500k saves
        for bad_path in [
            "../escape.md",
            "Projects/../../escape.md",
            "/etc/passwd",
            "C:\\temp\\escape.md",
            ".secret/hidden.md",
            "CON.md",
            "shortcut.lnk",
        ] {
            assert!(
                validate_relative_note_path(bad_path).is_err(),
                "must reject unsafe path: {bad_path}"
            );
        }

        let oversized_err = nb
            .save_note_at(
                SaveNoteInput {
                    path: "Oversized.md".into(),
                    title: None,
                    body: "x".repeat(MAX_NOTE_CHARS + 1),
                    project: None,
                    tags: None,
                    source: None,
                    trust: None,
                    replaced_by: None,
                    goal: None,
                    status: None,
                    next_step: None,
                    privacy: None,
                },
                now,
            )
            .unwrap_err();
        assert!(matches!(oversized_err, StashError::InvalidInput(_)));
    }

    #[test]
    fn bring_a_notes_folder_previews_converts_wikilinks_cancels_cleanly_and_leaves_source_untouched() {
        use std::sync::atomic::{AtomicBool, Ordering};

        let workspace_tmp = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .and_then(|p| p.parent())
            .unwrap()
            .join(".tmp")
            .join(format!("folder-import-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&workspace_tmp);
        let src_vault = workspace_tmp.join("Fictional Obsidian Vault");
        let nb_dir = workspace_tmp.join("notebook");
        let nb_cancel_dir = workspace_tmp.join("notebook-cancel");
        std::fs::create_dir_all(src_vault.join(".obsidian")).unwrap();
        std::fs::create_dir_all(src_vault.join("Projects").join("Herb Spiral")).unwrap();
        std::fs::create_dir_all(src_vault.join("Recipes")).unwrap();

        // Write fictional notes + files that MUST be skipped (.obsidian, .png, binary .md, .lnk)
        let orig_herb_md = "---\ntitle: Stone Wall Layout\ntags: [herbs, masonry]\ntrust: verified\n---\n\nBuild dry-stone spiral facing south. Pair with [[Soil Mix|Sandy Herb Soil]] and [[Watering#Drip]].\n";
        std::fs::write(
            src_vault
                .join("Projects")
                .join("Herb Spiral")
                .join("Stone Wall.md"),
            orig_herb_md,
        )
        .unwrap();
        std::fs::write(
            src_vault.join("Recipes").join("Lemon Posset.txt"),
            "Simmer double cream with caster sugar for three minutes, whisk in lemon juice.\n",
        )
        .unwrap();
        std::fs::write(src_vault.join(".obsidian").join("app.json"), "{}").unwrap();
        std::fs::write(src_vault.join("sketch.png"), b"\x89PNG\r\n").unwrap();
        std::fs::write(src_vault.join("corrupt.md"), b"bad\0binary").unwrap();
        std::fs::write(src_vault.join("outside.lnk"), b"fake shortcut").unwrap();

        // 1. Preview counts accurately without changing source folder
        let preview = preview_notes_folder_import(&src_vault).unwrap();
        assert_eq!(preview.folder_name, "Fictional Obsidian Vault");
        assert_eq!(preview.note_count, 2);
        assert!(preview.subfolder_count >= 2);
        assert_eq!(preview.skipped_hidden_or_system, 1);
        assert_eq!(preview.skipped_other_formats, 1);
        assert_eq!(preview.skipped_oversized_or_binary, 1);
        assert_eq!(preview.skipped_shortcuts_or_links, 1);

        // 2. Copy into notebook: preserves structure & tags, converts [[wiki links]], marks imported+unconfirmed
        let nb = Notebook::open_in_dir(&nb_dir).unwrap();
        let mut progress_calls = 0usize;
        let res = nb
            .import_notes_folder_with_progress_at(&src_vault, None, Utc::now(), |_done, _tot, _| {
                progress_calls += 1;
            })
            .unwrap();
        assert_eq!(res.copied_notes, 2);
        assert!(!res.cancelled);
        assert!(progress_calls >= 2);

        // Source folder must be byte-for-byte untouched!
        let still_orig = std::fs::read_to_string(
            src_vault
                .join("Projects")
                .join("Herb Spiral")
                .join("Stone Wall.md"),
        )
        .unwrap();
        assert_eq!(still_orig, orig_herb_md);

        let imported_doc = nb
            .get_note("Projects/Herb Spiral/Stone Wall.md")
            .unwrap()
            .unwrap();
        assert_eq!(imported_doc.summary.source, NoteSource::Imported);
        assert_eq!(imported_doc.summary.trust, NoteTrust::Unconfirmed);
        assert_eq!(imported_doc.summary.effective_trust_label, TrustLabel::Yellow);
        assert!(
            imported_doc
                .body
                .contains("[Sandy Herb Soil](Soil%20Mix.md)"),
            "wikilink with alias must convert cleanly: {}",
            imported_doc.body
        );
        assert!(imported_doc.outgoing_links.iter().any(|l| l.contains("Soil Mix")));

        let txt_converted = nb.get_note("Recipes/Lemon Posset.md").unwrap().unwrap();
        assert!(txt_converted.body.contains("Simmer double cream"));
        assert_eq!(txt_converted.summary.trust, NoteTrust::Unconfirmed);

        // 3. Generate a 10,000-note fictional vault under `.tmp` to verify 10k preview + cancel button!
        let vault_10k = workspace_tmp.join("Fictional-10k-Vault");
        for b in 0..20 {
            std::fs::create_dir_all(vault_10k.join(format!("Folder-{b:02}"))).unwrap();
        }
        for i in 0..10_000 {
            let folder = vault_10k.join(format!("Folder-{:02}", i % 20));
            std::fs::write(
                folder.join(format!("Note-{i:05}.md")),
                format!("# Fictional Note {i}\n\n Short botanical field note {i} with [[Note-00001]].\n"),
            )
            .unwrap();
        }

        let preview_10k = preview_notes_folder_import(&vault_10k).unwrap();
        assert_eq!(preview_10k.note_count, 10_000);
        assert_eq!(preview_10k.subfolder_count, 20);

        // Test cancelling mid-import at 300 notes
        let cancel_flag = AtomicBool::new(false);
        let nb_cancel = Notebook::open_in_dir(&nb_cancel_dir).unwrap();
        let cancel_res = nb_cancel
            .import_notes_folder_with_progress_at(
                &vault_10k,
                Some(&cancel_flag),
                Utc::now(),
                |done, _total, _label| {
                    if done >= 300 {
                        cancel_flag.store(true, Ordering::Relaxed);
                    }
                },
            )
            .unwrap();
        assert!(cancel_res.cancelled);
        assert!(cancel_res.copied_notes >= 300 && cancel_res.copied_notes < 10_000);

        let _ = std::fs::remove_dir_all(&workspace_tmp);
    }
}
