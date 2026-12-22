# Renaming the App Later

Today the app is named **Stash**, the owl librarian mascot is **Pip**, the AI helper key is **`stash-notebook`**, and the default Windows data folder sits under **`StashMemory\Stash`**.

Because the final public name has not been chosen yet, every user-facing brand value lives in **one single source file** at the root of the project: [`brand.json`](../brand.json).

---

## Exactly which file to edit

Edit **[`brand.json`](../brand.json)** at the project root:

```json
{
  "appName": "Stash",
  "tagline": "Friendly AI Memory",
  "windowTitle": "Stash — Friendly AI Memory",
  "mascotName": "Pip",
  "mascotSpecies": "pocket owl",
  "aiHelperKey": "stash-notebook",
  "mcpBinaryStem": "stash-mcp",
  "mcpServerInfoName": "stash-memory",
  "dataDirQualifier": "app",
  "dataDirOrganization": "StashMemory",
  "dataDirApplication": "Stash",
  "legacyDataDirs": [
    {
      "qualifier": "app",
      "organization": "StashMemory",
      "application": "Stash"
    }
  ]
}
```

### How each part picks up the change

1. **Rust core, AI server, and desktop backend (`crates/stash-core/src/brand.rs`):** embeds `brand.json` directly at compile time via `include_str!("../../../brand.json")`.
2. **React UI (`src/brand.ts`):** imports `brand.json` directly at bundle time and renders `BRAND.appName`, `BRAND.mascotName`, `BRAND.tagline`, and `BRAND.windowTitle`.
3. **Static shell titles (`src-tauri/tauri.conf.json`, `index.html`, and `site/index.html`):** run one command after editing `brand.json`:
   ```powershell
   npm run sync-brand
   ```
   Automated tests fail if `tauri.conf.json` or `index.html` ever drifts out of sync with `brand.json`.

> **Important:** When changing `dataDirOrganization` or `dataDirApplication`, **keep** the existing `{ "qualifier": "app", "organization": "StashMemory", "application": "Stash" }` entry inside `legacyDataDirs`. That list tells the app which older folder names to check when migrating existing users.

---

## What happens to existing users after a rename

### 1. Existing notebooks move over automatically (with a backup first)

If `dataDirOrganization` or `dataDirApplication` changes (for example from `StashMemory\Stash` to `PocketPerch\PocketPerch`), existing users **never** start an empty notebook beside their old one:

1. On startup, `Notebook::resolve_data_dir()` checks whether the new default folder already has a notebook.
2. If the new folder does not have one yet, it checks every folder listed in `legacyDataDirs`.
3. When it finds the user's previous notebook:
   - **Backup first:** it opens and verifies the existing database (`PRAGMA quick_check(1)`), then writes and verifies a clean `pre-rename-backup-YYYY-MM-DD.db` snapshot inside the old folder's `backups/` directory before touching anything.
   - **Carry backups forward:** it copies the user's existing daily backups (`notebook-*.db`) into the new folder's `backups/` directory.
   - **Move the notebook:** it copies the verified database to the new folder, verifies the new file passes SQLite integrity checks, preserves any custom folder pointer (`data-location.json`), and removes the live `stash-notebook.db` from the old folder (leaving `backups/pre-rename-backup-YYYY-MM-DD.db` behind as an extra safety net).

If the user had chosen a custom notebook folder in **Settings**, that custom folder pointer is also carried over untouched.

### 2. Connected AI apps update our own entry and never touch anyone else's

If `aiHelperKey` changes (for example from `"stash-notebook"` to `"pocketperch-notebook"`):

1. Clicking **Connect** in the **Connect** screen backs up the AI app's settings file first.
2. It looks through existing entries using `is_our_entry` — which checks whether an entry's `command` launches our `stash-mcp` helper program.
3. Any older entry under a previous key that launches `stash-mcp` is cleanly replaced with the new `aiHelperKey`, so the AI app does not run two copies of the same helper.
4. **Safety guarantee:** Any entry whose `command` does **not** run `stash-mcp` — even if it is named `"stash"`, `"stash-notebook"`, or the new key name — is **never** modified, overwritten, or removed.
