#!/usr/bin/env node
/**
 * Syncs static shell files (`src-tauri/tauri.conf.json`, `index.html`, and `site/index.html`)
 * from the single source of truth `brand.json`.
 *
 * Rust (`crates/stash-core/src/brand.rs`) and React (`src/brand.ts`) read
 * `brand.json` directly at compile/bundle time.
 */
import { existsSync, readFileSync, writeFileSync } from "node:fs";
import path from "node:path";

const root = process.cwd();
const checkOnly = process.argv.includes("--check");
const brand = JSON.parse(readFileSync(path.join(root, "brand.json"), "utf8"));

const tauriPath = path.join(root, "src-tauri", "tauri.conf.json");
const tauriRaw = readFileSync(tauriPath, "utf8");
const tauriConf = JSON.parse(tauriRaw);

let drift = false;
if (tauriConf.productName !== brand.appName) {
  drift = true;
  tauriConf.productName = brand.appName;
}
if (tauriConf.app?.windows?.[0] && tauriConf.app.windows[0].title !== brand.windowTitle) {
  drift = true;
  tauriConf.app.windows[0].title = brand.windowTitle;
}

const htmlPath = path.join(root, "index.html");
const htmlRaw = readFileSync(htmlPath, "utf8");
const expectedTitleTag = `<title>${brand.windowTitle}</title>`;
const nextHtml = htmlRaw.replace(/<title>.*?<\/title>/, expectedTitleTag);
if (nextHtml !== htmlRaw) {
  drift = true;
}

const sitePath = path.join(root, "site", "index.html");
let siteRaw = "";
let nextSite = "";
if (existsSync(sitePath)) {
  siteRaw = readFileSync(sitePath, "utf8");
  nextSite = siteRaw
    .replace(/<title>.*?<\/title>/, expectedTitleTag)
    .replace(/(<[^>]+data-brand="app-name"[^>]*>)[^<]*(<\/[^>]+>)/g, `$1${brand.appName}$2`)
    .replace(/(<[^>]+data-brand="tagline"[^>]*>)[^<]*(<\/[^>]+>)/g, `$1${brand.tagline}$2`)
    .replace(/(<[^>]+data-brand="mascot-name"[^>]*>)[^<]*(<\/[^>]+>)/g, `$1${brand.mascotName}$2`)
    .replace(
      /aria-label="[^"]*the [^"]* holding an open notebook"/,
      `aria-label="${brand.mascotName} the ${brand.mascotSpecies} holding an open notebook"`,
    );
  if (nextSite !== siteRaw) {
    drift = true;
  }
}

if (checkOnly) {
  if (drift) {
    console.error(
      "Brand drift detected between brand.json and static shell/site files. Run `npm run sync-brand`.",
    );
    process.exit(1);
  }
  console.log("Brand sync check passed.");
  process.exit(0);
}

writeFileSync(tauriPath, `${JSON.stringify(tauriConf, null, 2)}\n`, "utf8");
writeFileSync(htmlPath, nextHtml, "utf8");
if (existsSync(sitePath)) {
  writeFileSync(sitePath, nextSite, "utf8");
}
console.log(`Synced static shell and site files to brand "${brand.appName}" (${brand.windowTitle}).`);
