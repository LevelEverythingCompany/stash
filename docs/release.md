# Cutting a Release & Turning On Auto-Updates Later

**Version 0.1.0 is unsigned.** Wherever the installer is offered, say so next to its SHA-256. Also say that Windows may warn about an unknown publisher and that Smart App Control may block it. Never tell people to turn off Windows security.

Right now, auto-updates and code signing are **switched completely OFF** and **no keys exist anywhere in this project**. With no updater public key configured, the app never contacts any update server — not even once.

This guide walks through:
1. How to cut and verify a local release today with one command.
2. How to generate a Tauri v2 updater keypair safely on your own computer (outside the project folder).
3. Where to put the public half when you are ready to turn auto-updates on.

---

## 1. Cut a verified local release today (one command)

1. Update the version number in `package.json`, `Cargo.toml`, `src-tauri/tauri.conf.json`, and `installer/windows/stash-installer.nsi` (starting at `0.1.0`).
2. Add a plain-English `## [x.y.z] - YYYY-MM-DD` section at the top of [`CHANGELOG.md`](../CHANGELOG.md).
3. Commit everything, then choose one:

   | Command | Folder | Use |
   | --- | --- | --- |
   | `node scripts/release.mjs --unsigned-release` | `release-public-unsigned\` | An unsigned release, on purpose. Refused if anything is uncommitted or the release notes leave out a warning. |
   | `node scripts/release.mjs` | `release-signed\` | A signed release. Needs signing set up (below). |
   | `node scripts/release.mjs --unsigned` | `release-unsigned\` | A test build. Don't publish it. |

What `scripts/release.mjs` does automatically:
- Creates a throwaway `.tmp/` sandbox so your personal notebook and AI app settings are never touched.
- Runs brand sync check, `cargo test --workspace`, `npm run test` (UI + WCAG AA + secret-guard unit tests), `npm run eval` and the notes, team, round 7 and round 8 evaluations, `npx tsc --noEmit`, `npm audit`, `npm run secret-guard`, and `npm run secret-guard:history`.
- Builds the one-download Windows installer (`npm run build:installer`).
- Copies the installer into the folder above alongside `RELEASE-NOTES-<version>.md`, `BUILD-MANIFEST.json` and `SHA256SUMS.txt`.
- Packs `THIRD-PARTY-NOTICES.txt` into the installer, and stops if the built programs contain your own user folder path.

- For a signed release, opens the finished installer and checks every program and library in it. If any is unsigned, untrusted, has no timestamp or has a different publisher, nothing is staged. Checksums are made only after that.

Nothing is uploaded or published anywhere. Signing sends file fingerprints to Microsoft's signing service, not the files.

### Signing the installer (optional)

`scripts/sign.mjs` signs the app, the connector, the uninstaller, the setup file and the two helper files the installer unpacks. It uses Microsoft Artifact Signing. You need an account with a **Public Trust** certificate profile, Microsoft's Artifact Signing Client Tools, the Windows SDK's `signtool.exe`, and 7-Zip for the final check.

1. Outside this project, save a `metadata.json`. It holds no password:
   ```json
   {
     "Endpoint": "https://<region>.codesigning.azure.net",
     "CodeSigningAccountName": "<account>",
     "CertificateProfileName": "<profile>"
   }
   ```
2. Sign in to Azure yourself, with an account that has the **Artifact Signing Certificate Profile Signer** role.
3. In the same PowerShell window, set the two paths and run the release:
   ```powershell
   $env:STASH_SIGN_METADATA = "C:\path\to\metadata.json"
   $env:STASH_SIGN_DLIB = "C:\path\to\x64\Azure.CodeSigning.Dlib.dll"
   node scripts/release.mjs
   ```

Microsoft's certificates last three days, so every signature also gets a timestamp, which keeps it valid afterwards. `BUILD-MANIFEST.json` records `"signed": true`.

Signing does not remove every warning. A new app can still show "Windows protected your PC" until enough people have downloaded it.

---

## 2. Create your updater keypair safely (outside the project)

> **Never create or store a private key inside the project folder.** Both `.gitignore` and `scripts/secret-guard.mjs` will block PEM private keys, minisign/rsign secret keys, `.pfx`/`.p12` certificates, and `TAURI_SIGNING_PRIVATE_KEY` values from ever being committed.

When you are ready to offer automatic updates:

1. Create a private key folder **outside** the repository on your own machine (for example `%USERPROFILE%\.stash-signing-keys\`):
   ```powershell
   New-Item -ItemType Directory -Force -Path "$env:USERPROFILE\.stash-signing-keys"
   ```
2. Run Tauri's built-in offline key generator pointing to that outside folder, and choose a strong password when prompted:
   ```powershell
   npx tauri signer generate -w "$env:USERPROFILE\.stash-signing-keys\updater.secret"
   ```
3. This creates two files in `%USERPROFILE%\.stash-signing-keys\`:
   - `updater.secret` — **your private key**. Back it up in your password manager (along with its password). Never share it and never copy it into the repository.
   - `updater.secret.pub` — **your public key** (safe to paste into `src-tauri/updater.config.json`).

---

## 3. Where the public half goes (turning updates ON later)

The updater has two independent safety locks so it cannot turn on by accident:

1. **Configuration lock (`src-tauri/updater.config.json`):**
   Open [`src-tauri/updater.config.json`](../src-tauri/updater.config.json):
   ```json
   {
     "enabled": false,
     "pubkey": "REPLACE_WITH_TAURI_UPDATER_PUBLIC_KEY",
     "endpoints": [
       "REPLACE_WITH_HTTPS_UPDATER_JSON_URL"
     ]
   }
   ```
   When you are ready:
   - Paste the contents of `updater.secret.pub` into `"pubkey"`.
   - Replace `"endpoints"` with the real `https://...` URL where you will host `latest.json` (for example a GitHub Releases `latest.json` asset). Plain `http://`, `localhost`, `example.com`, and `REPLACE_WITH_...` placeholders are automatically rejected by `src-tauri/src/updater.rs`.
   - Change `"enabled"` from `false` to `true`.

2. **Compile-time feature lock (`src-tauri/Cargo.toml`):**
   By default (`default = []`), `tauri-plugin-updater` is not even compiled into the binary, keeping zero HTTP client crates in the offline build. Once `"pubkey"` and `"endpoints"` are filled in, enable the `updater` feature in `src-tauri/Cargo.toml` (`default = ["updater"]`) and update [`docs/privacy.md`](./privacy.md) so the privacy policy reflects the update check URL before shipping that version.

---

## 4. Signing an update when cutting a future release

On your release machine (or inside `.github/workflows/release.yml` once you add repository secrets on GitHub), provide the private key through environment variables in your current shell session only — never in a file inside the repo:

```powershell
$env:TAURI_SIGNING_PRIVATE_KEY = Get-Content -Raw "$env:USERPROFILE\.stash-signing-keys\updater.secret"
$env:TAURI_SIGNING_PRIVATE_KEY_PASSWORD = "<type-at-prompt-never-save-in-scripts>"
```

Then build your release artifacts and upload the installer, its `.sig` signature, `SHA256SUMS.txt`, and `latest.json` to your chosen download host.
