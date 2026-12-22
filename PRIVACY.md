# Privacy Policy

See **[`docs/privacy.md`](docs/privacy.md)** for the full plain-English privacy policy verified by our automated network-surface audit (`src/test/privacyAudit.test.ts`).

**Summary of what our audit proves:**
- **Notes stay on this computer:** Every memory, long note, skill, colour label, 30-day Undo bin item, crew note, and daily safety backup lives in local files on your own computer.
- **No accounts and no tracking:** Zero logins, zero analytics, zero telemetry, zero crash-reporting pings, and zero external fonts or scripts.
- **Zero hidden network calls:** Neither `stash-mcp` nor the default desktop build includes any HTTP client crate, and automatic update checks are switched off until an update key and HTTPS address are configured in a future release.
- **Connected AI apps:** When you connect an AI app (like Claude Desktop, LM Studio, or Cursor), Pip answers questions with the 3 to 6 short quotes that match. The AI can also open notes, projects and the team board when it needs more, but never notes you mark **Has secrets**. Cloud AI apps process what they read under their own privacy settings; local offline models (like LM Studio) keep everything on your computer.
