# Stash — Launch Decision Pack

**Prices and platform policies checked on:** December 13, 2026  
**Scope:** Research and options only (no accounts created, no certificates purchased, no code changed).

---

## Quick Summary of One-Sentence Recommendations

- **a. Name:** Choose **PocketPerch** with **Pip** the pocket-owl librarian, because it sounds warm and approachable to beginners, fits the owl notebook theme naturally, and showed no active software app clash on the public web.
- **b. License:** Choose **Apache-2.0**, because it lets beginners, educators, and package managers trust and share the free app without friction while giving you explicit patent protection and keeping your app name and mascot branding protected.
- **c. ChatGPT:** Keep the **zero-tunnel paste-a-starter-note + "Bring your memories" import flow** at launch, because every live ChatGPT connector or Custom GPT Action today requires exposing a beginner's private notebook to the public internet over HTTPS.
- **d. Code Signing:** Use **Microsoft Azure Artifact Signing Basic ($9.99/month)** for direct `.exe` downloads alongside **free Microsoft Store publishing ($0)** to avoid "Unknown publisher" blocks on Windows, and wait to buy the **$99/year Apple Developer Program** until the Mac version ships.
- **e. Downloads & Updates:** Launch on **Microsoft Store** (for zero-warning beginner installs and automatic Store updates) plus **GitHub Releases** (powering a single download button on your website and Tauri v2's Ed25519-signed `latest.json` auto-updater), and submit to **`winget`** once the final name and publisher signature are locked.

---

## a. Product & Owl Mascot Name

**Decided December 22, 2026: the public name is Stash**, with Pip as the mascot. The options below are the research from before that choice.

> **Important disclaimer:** The notes below reflect a **public-web search scan only** (web search, app storefronts, and public software domains checked on December 13, 2026). **This is NOT a legal trademark search or legal advice.** Before locking in a final brand name, run a formal trademark clearance search (such as USPTO, UK IPO, and EUIPO) or consult a trademark professional.

### Naming Direction Options (3 Broad Directions)

1. **Cozy Owl-Home Compound Names** (*PocketPerch, LanternPerch, OwlNook*): Warm, memorable, visually tied to an owl mascot, and far less likely to collide with existing developer tools.
2. **Nature & Notebook Compound Names** (*Featherleaf, QuillPerch, TuftNote, PlumePocket*): Gentle bookish feel suited to older users and non-technical beginners, with clean domain availability patterns.
3. **Everyday Utility Words** (*Stash, PerchNote, HootBook, Tuckaway*): Short and punchy, **but heavily crowded** in existing Windows/macOS/iOS note and productivity software.

### 10 Original App + Owl Mascot Name Ideas (Checked on the Public Web)

| # | App Name Idea | Owl Mascot Name | Why It Suits Beginners | Obvious Public-Web Clashes Checked (Dec 13, 2026) |
| --- | --- | --- | --- | --- |
| 1 | **PocketPerch** | **Pip** (or **Pebble**) | Sounds like a friendly little owl sitting in your coat pocket holding your notes. Easy to spell and say out loud. | **No active software clash found.** (*PaperPerch* exists as a local shopping app, and *Perch* alone is a gym velocity-tracking system, neither in personal notes/AI.) |
| 2 | **QuillPerch** | **Pip** (or **Quill**) | Combines a writer's notebook quill with an owl's perch; immediately feels like a helpful librarian. | **No active software clash found** in public web or app-store results. |
| 3 | **Featherleaf** | **Clover** (or **Pip**) | Calm, stationery-shop warmth ("feather" + notebook "leaf"); zero tech jargon. | **No active software app clash found.** |
| 4 | **LanternPerch** | **Ember** (or **Pip**) | Evokes a small owl holding a warm lantern so your AI isn't guessing in the dark. | **No active software clash found** (only generic domain-generator listings). |
| 5 | **TuftNote** | **Tuft** (ear-tufted owl) | Short (two syllables), playful reference to an owl's ear tufts + notes. | **No active software clash found** in public search results. |
| 6 | **PlumePocket** | **Pip** (or **Sunny**) | Alliterative, friendly "pocket notebook" feel without sounding technical. | **No active software clash found.** |
| 7 | **TruePerch** | **Thistle** (or **Pip**) | Highlights honesty ("True" trust labels: *I know this* / *I think this*) + owl perch. | **No standalone software clash found** (shares "Perch" root with sports-tech *Perch*). |
| 8 | **OwlNook** | **Ollie** (or **Wren**) | Instantly tells beginners it's a cozy reading nook looked after by an owl. | **Minor adjacency:** No exact *OwlNook* desktop app found, though *Nooks Owl* exists on Google Play as a social voice-chat app and Barnes & Noble owns the *NOOK* e-reader brand. |
| 9 | **PerchNote** | **Maple** | Clear "owl perch + notes" meaning. | **Direct clash — avoid:** `perchnote.com` is already an active local-first macOS AI meeting-notes app that integrates with Claude and local models. |
| 10 | **HootBook** *(also checked: Tuckaway)* | **Hoot** / **Tuck** | Playful owl/storage names that come to mind first. | **Direct clashes — avoid:** `hootbook.ai` is already an active local-first AI note-taking app for Windows and macOS; *Tuckaway* (`gettuckaway.com` / Microsoft Store) is already used by a Windows clipboard manager and multiple iOS organizer apps. |

*(Note: Keeping `"Stash"` itself also collides with well-known developer and consumer tools including Atlassian's former Bitbucket Server name, Stash investing at `stash.com`, and multiple developer CLI utilities.)*

**Sources checked:** Public product pages at `https://perchnote.com`, `https://hootbook.ai`, `https://gettuckaway.com`, `https://gethearthnote.com`, `https://kindkeep.app`, and Microsoft Store / Apple App Store / Google Play public web listings (checked December 13, 2026).

**Recommendation:** Choose **PocketPerch** with **Pip** the pocket-owl librarian, because it sounds warm and approachable to beginners, fits the owl notebook theme naturally, and showed no active software app clash on the public web.

---

## b. Software License (Explained for a Non-Lawyer)

**Decided December 22, 2026: the MIT License** ([LICENSE](../LICENSE)). The comparison below is the research from before that choice.

*Plain-language note: Every option below costs **$0**. None of them give away your app's name or mascot logo automatically, though Apache-2.0 states that protection explicitly.*

| Option | Cost | What Others Can Do | What They Must Do | Trade-Offs for a Free Beginner App |
| --- | --- | --- | --- | --- |
| **1. MIT License** | $0 | Anyone can read, inspect, modify, distribute, or bundle your code (even inside paid commercial apps). | Keep your copyright line and short license notice. | **Simplest and shortest** (half a page). Maximum community trust, **but** no explicit patent-lawsuit shield and no explicit clause stating your brand name isn't licensed. ([opensource.org/license/mit](https://opensource.org/license/mit)) |
| **2. Apache License 2.0** | $0 | Same freedom to read, use, modify, and share as MIT. | Keep notices, mark modified files, and cannot sue users over patents contributed in the code. | **Best balance for modern open-source apps.** Explicitly states **Section 6 (Trademarks)**: others cannot use your product name or Pip mascot to pass off knock-offs as yours. Accepted everywhere (`winget`, Homebrew, GitHub). ([opensource.org/license/apache-2-0](https://opensource.org/license/apache-2-0)) |
| **3. GNU GPL-3.0** | $0 | Anyone can inspect, modify, and share the app. | **"Share-alike" (copyleft):** Anyone distributing a modified version or app built from your code must also release their full source code under GPL-3.0. | Stops companies from wrapping your code into a closed-source paid product, **but** scares off contributors or ecosystems that avoid copyleft, and makes future Apple App Store distribution legally complicated due to App Store DRM terms. ([opensource.org/license/gpl-3-0](https://opensource.org/license/gpl-3-0)) |
| **4. Source-Available** *(e.g., Functional Source License `FSL-1.1-Apache-2.0` or PolyForm Noncommercial `1.0.0`)* | $0 | Users can read the code on GitHub to verify privacy, and use the app free for personal use (or non-competing use under FSL). | Competitors cannot sell it or offer a competing commercial product (FSL converts to Apache-2.0 after 2 years; PolyForm restricts all commercial use permanently). | Protects against commercial clones, **but it is NOT "Open Source" under OSI rules**—meaning some package directories, Linux/Mac packagers, and privacy-minded reviewers treat it with more skepticism than MIT/Apache-2.0, and PolyForm Noncommercial blocks someone from even using the notebook for their own small business or freelance work. ([fsl.software](https://fsl.software), [polyformproject.org/licenses/noncommercial/1.0.0](https://polyformproject.org/licenses/noncommercial/1.0.0)) |

**Recommendation:** Choose **Apache-2.0**, because it lets beginners, educators, and package managers trust and share the free app without friction while giving you explicit patent protection and keeping your app name and mascot branding protected.

---

## c. How ChatGPT Can Reach a Local Notebook Today

Unlike **Claude Desktop**—which spawns a local helper executable (`stash-mcp.exe`) privately on the user's own computer over local `stdio` pipes with **zero internet traffic**—OpenAI's ChatGPT runs its tool calls from **OpenAI's cloud servers**. That single architectural fact shapes all three real options today:

| Option | Needs Public Server or Tunnel? | Cost (Checked Dec 13, 2026) | What It Means for Privacy | What It Means for Beginners |
| --- | --- | --- | --- | --- |
| **1. ChatGPT Custom MCP Connectors** *(Settings → Apps & Connectors / Developer Mode)* | **Yes — mandatory public HTTPS endpoint** (Streamable HTTP / SSE). ChatGPT **cannot** launch a local `stdio` binary or call `http://localhost`. | • **Tunnel:** Cloudflare Tunnel ($0 + ~$10/yr custom domain) or `ngrok` ($0 for 1 random `*.ngrok-free.app` URL capped at 20k req/mo, or $8–$20/mo paid).<br>• **User plan:** Requires eligible paid ChatGPT plan with Developer Mode / custom connectors enabled. | **High risk if misconfigured:** Opening a public HTTPS tunnel into a user's personal memory database exposes their home PC port to the internet unless OAuth/Bearer auth is configured and maintained carefully. | **Not beginner-friendly:** Asking someone who has never opened a terminal to set up DNS, TLS tunnels, OAuth tokens, and Developer Mode warnings defeats the entire promise of the app. |
| **2. Custom GPT with Actions** *(OpenAPI HTTPS Webhook)* | **Yes — mandatory public HTTPS (TLS 1.2+, port 443, valid public SSL cert).** | • Same tunnel or cloud-relay cost ($0–$20/mo).<br>• Requires paid ChatGPT Plus/Team/Pro to build/use custom actions, plus a public HTTPS Privacy Policy URL if shared in the GPT Store. | **Breaks "stays on your PC" if relayed through a central cloud server**, or carries the same home-tunnel security risks if self-tunneled per user. | **High friction:** Requires a paid ChatGPT subscription plus per-user webhook/auth pairing; free ChatGPT users cannot use arbitrary private local actions cleanly. |
| **3. Current Approach: Paste-a-Starter-Note + "Bring Your Memories" Import** | **No server and no tunnel.** 100% local on the user's device. | **$0** for you and **$0** for the user (works on free and paid ChatGPT accounts alike). | **Best privacy:** Zero open ports, zero public endpoints, zero third-party tunnel providers. Only the short note the user chooses to copy enters their chat. | **Effortless for beginners:** One button copies a tidy, trust-labeled summary ready to paste into ChatGPT Custom Instructions or any chat, and "Bring your memories" lets them paste ChatGPT's memory list straight into their notebook. Trade-off: ChatGPT cannot save new memories back automatically mid-chat. |

**Sources:**
- OpenAI Help Center — Connecting custom MCP servers & Connected Apps in ChatGPT: `https://help.openai.com/en/articles/connecting-custom-mcp-servers-in-chatgpt` and `https://help.openai.com/en/articles/connected-apps-in-chatgpt`
- OpenAI Platform Docs — Custom GPT Actions production & HTTPS requirements: `https://platform.openai.com/docs/actions/production`
- Cloudflare Tunnel pricing & docs: `https://developers.cloudflare.com/cloudflare-one/connections/connect-networks/`
- ngrok pricing & free-tier limits: `https://ngrok.com/pricing`

**Recommendation:** Keep the **zero-tunnel paste-a-starter-note + "Bring your memories" import flow** at launch, because every live ChatGPT connector or Custom GPT Action today requires exposing a beginner's private notebook to the public internet over HTTPS.

---

## d. Code Signing (Windows Now, and Mac Later)

When a beginner downloads an unsigned installer on Windows, **Microsoft Defender SmartScreen** blocks it with a scary blue/red *"Windows protected your PC — Unknown publisher"* screen (hiding *"Run anyway"* behind *"More info"*). On macOS, **Gatekeeper** blocks unsigned internet downloads even more strictly (*"Apple could not verify…"*).

Here is what each option costs and what it actually changes as of **December 13, 2026**:

| Option | Current Price (Checked Dec 13, 2026) | What Changes for the "Unknown Publisher" / SmartScreen Warning | Pros & Cons |
| --- | --- | --- | --- |
| **1. Unsigned Direct Download (`.exe` / `.dmg`)** | **$0** | **Nothing improves:** Windows shows `"Publisher: Unknown publisher"` and blocks launch behind SmartScreen; macOS Gatekeeper blocks the app outright unless bypassed in System Settings. | Fine for your own testing, **unacceptable for non-technical beginners**, who rightly close the installer when Windows warns them away. |
| **2. Microsoft Azure Artifact Signing** *(formerly Azure Trusted Signing — Basic Tier, Windows)* | **$9.99 / month** *(includes 5,000 signatures/month; $0.005/extra)* | Replaces `"Unknown publisher"` with your **verified publisher name**. **Important 2025/2026 rule:** Neither Azure Artifact Signing nor expensive EV certs grant *instant* SmartScreen bypass anymore—new `.exe` releases still show a SmartScreen prompt briefly until download reputation builds, though reputation accrues cleanly under your verified identity. | **Best price-to-trust for direct Windows `.exe` builds.** Cloud HSM managed by Microsoft (no physical USB dongle shipped in the mail), easy CI integration, cancel or pause anytime. Requires identity validation (individual or organization). |
| **3. Microsoft Store Distribution Signing** *(Windows)* | **$0** *(Microsoft eliminated the ~$19 individual Partner Center fee; requires government ID + selfie check)* | **Completely removes the SmartScreen "Unknown publisher" warning.** Microsoft automatically signs/certifies Store deliveries so beginners click **Get / Install** with zero scary dialogs. | Free, trusted by beginners, and handles Windows updates automatically. Trade-off: initial Store certification review takes ~1–3 business days per submission, and direct `.exe` downloads from your own website still need Option 2 if offered outside the Store. |
| **4. Traditional CA Windows OV/EV Cert + Apple Developer Program (Mac Later)** | • **Windows OV:** ~$150–$300/yr<br>• **Windows EV:** ~$300–$900+/yr (+ FIPS USB token/HSM)<br>• **Mac (Apple Developer Program):** **$99 USD/year** | • **Windows OV/EV:** Shows verified publisher name, **but Microsoft removed instant EV SmartScreen bypass**, so a $600/yr EV cert behaves no better on SmartScreen than $9.99/mo Azure Artifact Signing.<br>• **Mac ($99/yr):** Unlocks **Developer ID Application** signing + **Apple Notarization**, removing macOS Gatekeeper blocks completely. | **Skip traditional Windows EV certs** (expensive hardware dongle with no SmartScreen advantage left). **Do budget $99/yr for Apple Developer Program** when you are ready to ship the macOS `.dmg`, as Apple offers no cheaper notarization path outside fee waivers for nonprofits/schools. |

**Sources:**
- Microsoft Azure Artifact Signing (Trusted Signing) pricing: `https://azure.microsoft.com/en-us/pricing/details/artifact-signing/`
- Microsoft Learn — Publish Windows apps & free individual Partner Center onboarding: `https://learn.microsoft.com/en-us/windows/apps/publish/`
- Microsoft Defender SmartScreen reputation overview: `https://learn.microsoft.com/en-us/windows/security/operating-system-security/virus-and-threat-protection/microsoft-defender-smartscreen/`
- Apple Developer Program membership & notarization requirements: `https://developer.apple.com/programs/` and `https://developer.apple.com/documentation/security/notarizing-macos-software-before-distribution`

**Recommendation:** Use **Microsoft Azure Artifact Signing Basic ($9.99/month)** for direct `.exe` downloads alongside **free Microsoft Store publishing ($0)** to avoid "Unknown publisher" blocks on Windows, and wait to buy the **$99/year Apple Developer Program** until the Mac version ships.

---

## e. Downloads and Automatic Updates

### Comparing the 4 Distribution Channels

| Channel | Cost (Dec 13, 2026) | Beginner Experience | Update Experience | Trade-Offs |
| --- | --- | --- | --- | --- |
| **1. GitHub Releases** | **$0** (public repo) | Confusing if you send beginners to the raw GitHub Releases page (full of source archives and filenames), **great** if your website's big "Download for Windows" button links straight to the `.exe` asset URL on GitHub Releases. | Free, fast global CDN hosting for both your `.exe` installer and Tauri's `latest.json` auto-update manifest. | Zero hosting bill, easy automation via `tauri-apps/tauri-action`, requires public repo for free unlimited release bandwidth. ([docs.github.com — Releases](https://docs.github.com/en/repositories/releasing-projects-on-github/about-releases)) |
| **2. Your Own Website** *(e.g., Cloudflare Pages / Netlify / Vercel static site)* | **$0** hosting + **~$10–$15/yr** domain name | **Essential as the friendly front door:** One warm page with Pip, 3 screenshots, and one clear download button (pointing either to Microsoft Store or your GitHub Release `.exe`). | Can host `latest.json` directly, or point to GitHub Releases / Cloudflare R2 for binary downloads. | Don't serve large multi-megabyte binary bursts directly from free static-site tiers that cap bandwidth—let GitHub Releases or Microsoft Store carry the binary traffic while your site serves the friendly landing page. |
| **3. Microsoft Store** | **$0** individual developer account | **Friendliest for non-technical Windows beginners:** Familiar **Install** button, zero SmartScreen warnings, clean Start-menu install/uninstall. | **Built-in automatic background updates** managed by Windows Store—no custom updater code needed for Store users. | Review queue (~1–3 days) on each release; verify that your Win32/MSIX packaging keeps `stash-mcp.exe` at a stable user-accessible path for Claude Desktop's config (`%LOCALAPPDATA%\Programs\...` Win32 installer submission in Store preserves this cleanly). ([learn.microsoft.com — Publish](https://learn.microsoft.com/en-us/windows/apps/publish/)) |
| **4. `winget` (`winget-pkgs`)** | **$0** | **Not for beginners** (requires typing `winget install ...` in a terminal), **great for power users and IT helpers** setting up a relative's PC. | Users update via `winget upgrade` (or your in-app updater). | Requires submitting a YAML manifest PR to `microsoft/winget-pkgs` pointing to a signed public HTTPS installer URL. Worth adding after launch, never as the primary beginner path. ([github.com/microsoft/winget-pkgs](https://github.com/microsoft/winget-pkgs)) |

### How Auto-Updates Work with Tauri v2 (`tauri-plugin-updater`) and What It Needs

If you distribute direct `.exe` (and later `.dmg`) downloads outside the Microsoft Store, **Tauri v2's official updater plugin** gives users a calm *"A fresh update is ready — click Update to restart"* prompt inside the app without ever phoning home with analytics:

1. **Mandatory Ed25519 Update Keypair (separate from Windows/Apple OS certificates):**
   - Tauri v2 **enforces cryptographic signature verification** on every update and does not allow disabling it.
   - You run `npx tauri signer generate -w ~/.tauri/myapp.key` once locally.
   - The **public key** goes into `src-tauri/tauri.conf.json` (`plugins.updater.pubkey`).
   - The **private key** (`TAURI_SIGNING_PRIVATE_KEY`) stays strictly secret (offline or in CI secrets) and signs every release build (`bundle.createUpdaterArtifacts: true`), producing a `.sig` signature file alongside the installer.
2. **A Static `latest.json` File Over HTTPS (Zero Backend Server Required):**
   - Every release uploads the signed installer plus a small `latest.json` file (for example at `https://github.com/<owner>/<repo>/releases/latest/download/latest.json`).
   - `latest.json` lists the latest `version`, plain-English release `notes`, `pub_date`, and per-platform (`windows-x86_64`, and later `darwin-aarch64` / `darwin-x86_64`) download `url` + the raw inline text of `.sig` in `"signature"`.
3. **Privacy-Respecting Update Checks:**
   - The app simply fetches that static `latest.json` file over HTTPS (or only when the user clicks *"Check for updates"* in Settings, if you want zero automatic network requests by default!).
4. **OS Code Signing Still Matters for Updates:**
   - On Windows, the downloaded NSIS update `.exe` should also be signed with the same Windows publisher identity (e.g., Azure Artifact Signing) so SmartScreen doesn't interrupt the update install. Since our NSIS installer already installs both `stash-desktop.exe` and `stash-mcp.exe` side-by-side and preserves `%LOCALAPPDATA%` notebook data, an in-place NSIS update upgrades both the app and the Claude helper seamlessly.

**Sources:**
- Tauri v2 Updater Plugin official documentation: `https://v2.tauri.app/plugin/updater/`
- Tauri v2 GitHub Actions release pipeline (`tauri-action`): `https://v2.tauri.app/distribute/pipelines/github/`

**Recommendation:** Launch on **Microsoft Store** (for zero-warning beginner installs and automatic Store updates) plus **GitHub Releases** (powering a single download button on your website and Tauri v2's Ed25519-signed `latest.json` auto-updater), and submit to **`winget`** once the final name and publisher signature are locked.
