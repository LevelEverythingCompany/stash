# Release blocker fixes

This lane addresses the independent review's F1–F6 findings. It does not approve public publication or sign the installer.

GUI acceptance subsequently found that Add could mistake an imported predecessor's equal update timestamp for a competing local correction. It then skipped the newest memory, leaving a dangling replacement link. The importer now recognizes an exact missing-ID continuation and retains that record even if its wording matches another active memory. A three-step chain regression checks complete metadata preservation, repeat-import idempotence and repair of the earlier dangling-head state. The earlier `5e92492` installer is superseded by the rebuilt follow-up candidate.

- **F1 — Complete move files:** format V2 includes a bounded, validated snapshot of the Notes tree. Raw file bytes preserve Markdown frontmatter, project tasks, forgotten-note sidecars and attachments. V1 imports remain supported and leave existing long notes alone. Older apps reject V2 rather than silently discarding its files. Add refuses differing contents at the same path; identical files are skipped. Replace first saves a complete backup. Files are staged before SQL writes and restored on ordinary transaction failure.
- **F2 — Recoverable daily backups:** each SQLite backup contains the Notes snapshot in `backup_note_files`, with a version marker. Notes-only and crew-only notebooks qualify. The first Markdown save starts daily protection. Fresh backups are completed before replacing an older snapshot. Recovery validates the embedded file paths, restores Notes, rebuilds the index and retains the previous tree in a uniquely named `.notes-previous-*` sibling. Legacy DB-only backups leave Notes untouched. A process interrupted during a file swap also retains the original tree for recovery.
- **F3 — Read provenance:** AI-added section reads report yellow/unconfirmed and an AI source in both MCP text and structured data. Full mixed reads warn about AI additions. Human-only verified sections keep their labels, as does the stored parent note. Nested headings in new AI additions remain under their provenance heading.
- **F4 — Matching release artifacts:** the local release gate builds fresh binaries and stages that installer after all checks pass. Checksums and `BUILD-MANIFEST.json` identify the source commit, dirty status, lockfiles and payload hashes. Previous staging is retained until the replacement is ready.
- **F5 — Working release checks:** the importable secret scanner no longer has a shebang that breaks Vite SSR. Its history check allows only Claude's exact public co-author trailer; other email and secret checks remain active. Team, round 7 and round 8 evaluations are explicit release steps.
- **F6 — Explicit erase:** the Windows erase routine includes Notes, forgotten notes, retained import/recovery trees and quarantined databases. Directory traversal checks reparse attributes and never follows a junction target. The default unchecked erase option is unchanged. Unrelated root/backup files remain.

## Final review follow-up (December 22, 2026)

A second independent review confirmed F1-F6 for the cases they cover and found further ways to lose or expose data. These are fixed, with tests in `crates/stash-core/tests/release_review.rs`, `crates/stash-mcp/tests/round7_mcp.rs` and `src-tauri/src/lib.rs`:

- **Move files:** note files are stored as text (hex when not UTF-8) instead of a JSON number per byte, which had stopped notebooks with about 4 MB of notes from being exported. Skills, do-nots, claims and team messages now move too. Add creates only missing files, and handles several corrections made elsewhere.
- **Backups:** an unreadable or linked entry in Notes no longer stops memory backups. A backup without notes is named `notebook-DATE-memories-only.db`, and Replace refuses to run without a complete one.
- **Recovery:** merges into the Notes folder instead of replacing it, so newer notes stay.
- **Choosing a folder:** uses a consistent database copy with Notes and Skills, and switches only after the copy opens.
- **AI privacy:** project fields of "Has secrets" notes are hidden, and combined replies carry the private notice.
- **Provenance:** open code fences are closed around AI additions.
- **Erase:** covers Skills, temporary backups, search-index remnants and custom folders with non-ASCII names.
- **Installer:** no build-machine paths in the programs, third-party notices included, WebView2 check, correct publisher.

Regression coverage for F1-F6 lives in `crates/stash-core/tests/release_preservation.rs`, the real-server `mcp_e2e` test and the UI guard tests. The full verification command is `npm run release:local`; its npm audit sends dependency names and versions to npm. Use fictional notebook and AI-config paths for manual/native checks. The disposable NSIS routine test is evidence for cleanup behavior, not a substitute for full clean-Windows install/upgrade/uninstall UI acceptance.

The public co-author address is documented in the [Claude Code repository's issue history](https://github.com/anthropics/claude-code/issues/96146). The exception is limited to the complete metadata trailer, not that address in note or source files.
