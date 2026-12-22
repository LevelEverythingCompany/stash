#!/usr/bin/env node
/**
 * Local Release Builder & Verifier (`scripts/release.mjs`)
 *
 * Runs every quality, accessibility, security, and secret check in an isolated
 * `.tmp/` sandbox, builds the one-download Windows installer, extracts release
 * notes from `CHANGELOG.md`, and writes the installer + SHA-256 checksums into
 * the gitignored `release-signed/` folder. On Windows every program in the
 * installer must be signed and timestamped, or nothing is staged.
 *
 * `--unsigned-release` deliberately makes a release without signatures, in
 * `release-public-unsigned/`. Everything must be committed, and the release
 * notes must warn people about it.
 *
 * `--unsigned` makes a test build in `release-unsigned/`. Don't publish it.
 *
 * Never publishes or uploads. Signs through scripts/sign.mjs. npm audit sends dependency names/versions to npm.
 */

import { execFileSync } from "node:child_process";
import { createHash } from "node:crypto";
import {
  copyFileSync,
  existsSync,
  mkdirSync,
  readdirSync,
  readFileSync,
  renameSync,
  rmSync,
  writeFileSync,
} from "node:fs";
import path from "node:path";
import { checkSigningSetup, signingEnabled } from "./sign.mjs";
import { missingUnsignedWarnings, verifyInstaller } from "./verify-signatures.mjs";

const root = process.cwd();
const pkg = JSON.parse(readFileSync(path.join(root, "package.json"), "utf8"));
const brand = JSON.parse(readFileSync(path.join(root, "brand.json"), "utf8"));
const version = pkg.version;

const options = process.argv.slice(2);
const unknown = options.filter((option) => !["--unsigned", "--unsigned-release"].includes(option));
if (unknown.length > 0 || options.length > 1) throw new Error("Use one of --unsigned-release or --unsigned, or neither for a signed release.");
const unsignedRelease = options[0] === "--unsigned-release";
const unsigned = options.length === 1;
const mustBeSigned = process.platform === "win32" && !unsigned;
const releaseName = unsignedRelease ? "release-public-unsigned" : unsigned ? "release-unsigned" : "release-signed";
const releaseDir = path.join(root, releaseName);
// Stop now rather than after several minutes of checks.
if (mustBeSigned) {
  if (!signingEnabled()) {
    throw new Error("Signing is not set up, so there is nothing to release. See docs/release.md, or choose --unsigned-release or --unsigned on purpose.");
  }
  checkSigningSetup();
}
if (unsigned && signingEnabled()) throw new Error("Clear STASH_SIGN_METADATA before making an unsigned build.");
if (unsignedRelease) {
  const uncommitted = execFileSync("git", ["status", "--porcelain"], { encoding: "utf8" }).trim();
  if (uncommitted) throw new Error("Commit every change before making a release.");
  const missing = missingUnsignedWarnings(extractReleaseNotes(readFileSync(path.join(root, "CHANGELOG.md"), "utf8"), version));
  if (missing.length > 0) throw new Error(`The release notes must say: ${missing.join("; ")}.`);
}
// A new build replaces the folder. Never take anything else in it, such as test results, along.
const ownFiles = /^(?:.*_x64-setup\.exe|RELEASE-NOTES-.*\.md|BUILD-MANIFEST\.json|SHA256SUMS\.txt)$/;
const others = existsSync(releaseDir) ? readdirSync(releaseDir).filter((name) => !ownFiles.test(name)) : [];
if (others.length > 0) throw new Error(`Move these out of ${releaseName}/ first: ${others.join(", ")}`);

const sandboxDir = path.join(root, ".tmp", "release-check-sandbox");
rmSync(sandboxDir, { recursive: true, force: true });
mkdirSync(sandboxDir, { recursive: true });

function buildEnv() {
  const env = {
    ...process.env,
    STASH_DATA_DIR: path.join(sandboxDir, "notebook-data"),
    STASH_CLAUDE_CONFIG: path.join(sandboxDir, "claude_desktop_config.json"),
    STASH_LMSTUDIO_CONFIG: path.join(sandboxDir, "lmstudio_mcp.json"),
    STASH_CURSOR_CONFIG: path.join(sandboxDir, "cursor_mcp.json"),
  };
  if (env.SSL_CERT_FILE && !env.CARGO_HTTP_CAINFO) {
    env.CARGO_HTTP_CAINFO = env.SSL_CERT_FILE;
    env.CARGO_HTTP_CHECK_REVOKE = "false";
  }
  return env;
}

function runStep(stepTitle, cmd, args) {
  console.log(`\n==> ${stepTitle}`);
  const isWin = process.platform === "win32";
  const env = buildEnv();

  if (isWin && (cmd === "cargo" || cmd === "npm" || cmd === "npx")) {
    execFileSync("cmd.exe", ["/c", "scripts\\with-msvc.cmd", cmd, ...args], {
      cwd: root,
      stdio: "inherit",
      env,
    });
  } else {
    execFileSync(cmd, args, {
      cwd: root,
      stdio: "inherit",
      env,
    });
  }
}

function extractReleaseNotes(changelogRaw, targetVersion) {
  const escaped = targetVersion.replace(/[.*+?^${}()|[\]\\]/g, "\\$&");
  const headingRegex = new RegExp(`^## \\[${escaped}\\][^\\r\\n]*`, "m");
  const match = headingRegex.exec(changelogRaw);
  if (!match) {
    throw new Error(`Could not find section "## [${targetVersion}]" in CHANGELOG.md.`);
  }
  const afterStart = changelogRaw.slice(match.index);
  const nextSectionIdx = afterStart.slice(match[0].length).search(/^## \[/m);
  const section =
    nextSectionIdx === -1
      ? afterStart.trim()
      : afterStart.slice(0, match[0].length + nextSectionIdx).trim();
  return `# ${brand.appName} ${targetVersion} — Release Notes\n\n${section}\n`;
}

function sha256File(filePath) {
  const hash = createHash("sha256");
  hash.update(readFileSync(filePath));
  return hash.digest("hex");
}

try {
  console.log(`Preparing local release staging for ${brand.appName} v${version}...`);

  const changelogPath = path.join(root, "CHANGELOG.md");
  if (!existsSync(changelogPath)) {
    throw new Error("CHANGELOG.md is missing.");
  }
  const releaseNotes = extractReleaseNotes(readFileSync(changelogPath, "utf8"), version);

  runStep("1/10 Checking brand sync", process.execPath, ["scripts/sync-brand.mjs", "--check"]);
  runStep("2/10 Running Rust workspace tests", "cargo", ["test", "--locked", "--workspace"]);
  runStep("3/10 Running UI, accessibility & guard tests", "npm", ["run", "test"]);
  runStep("4/10 Running librarian memory quality eval", "npm", ["run", "eval"]);
  runStep("5/10 Running long-notes library quality eval", "npm", ["run", "eval:notes"]);
  runStep("Running team quality eval", "npm", ["run", "eval:team"]);
  runStep("Running round 7 quality eval", "npm", ["run", "eval:round7"]);
  runStep("Running round 8 holdout regression", "cargo", ["run", "--locked", "--quiet", "-p", "stash-core", "--example", "run_note_evals", "--", "evals/round8-holdout.json"]);
  runStep("6/10 Running TypeScript type check", "npx", ["tsc", "--noEmit"]);
  runStep("7/10 Running npm dependency audit", "npm", ["audit", "--package-lock-only"]);
  runStep("8/10 Running secret-guard across tracked files", "npm", ["run", "secret-guard"]);
  runStep("9/10 Running secret-guard across full git history", "npm", [
    "run",
    "secret-guard:history",
  ]);
  runStep("10/10 Building one-download installer", "npm", ["run", "build:installer"]);

  const stagingDir = path.join(sandboxDir, "staged-release");
  mkdirSync(stagingDir, { recursive: true });

  const notesFilename = `RELEASE-NOTES-${version}.md`;
  const notesTarget = path.join(stagingDir, notesFilename);
  writeFileSync(notesTarget, releaseNotes, "utf8");

  const artifactsToHash = [];
  if (process.platform === "win32") {
    const installerName = `${brand.appName}_${version}_x64-setup.exe`;
    const builtInstaller = path.join(root, "target", "release", "bundle", "nsis", installerName);
    if (!existsSync(builtInstaller)) {
      throw new Error(`Expected built installer not found at ${builtInstaller}`);
    }
    const stagedInstaller = path.join(stagingDir, installerName);
    copyFileSync(builtInstaller, stagedInstaller);
    if (mustBeSigned) {
      // The staged copy itself, before any checksum is made from it.
      console.log(`Signatures: ${verifyInstaller(stagedInstaller)} files, all valid, trusted and timestamped.`);
    }
    artifactsToHash.push(installerName);
  }
  artifactsToHash.push(notesFilename);

  const sourceCommit = execFileSync("git", ["rev-parse", "HEAD"], { encoding: "utf8" }).trim();
  const sourceDirty = execFileSync("git", ["status", "--porcelain"], { encoding: "utf8" }).trim().length > 0;
  const payloads = {};
  for (const name of ["stash-desktop.exe", "stash-mcp.exe"]) {
    const file = path.join(root, "target", "release", "installer-files", name);
    if (existsSync(file)) payloads[name] = sha256File(file);
  }
  const manifestName = "BUILD-MANIFEST.json";
  writeFileSync(path.join(stagingDir, manifestName), `${JSON.stringify({
    version, sourceCommit, sourceDirty, signed: mustBeSigned, buildType: unsignedRelease ? "unsigned release" : unsigned ? "unsigned test build" : "signed release", builtAt: new Date().toISOString(),
    packageLockSha256: sha256File(path.join(root, "package-lock.json")),
    cargoLockSha256: sha256File(path.join(root, "Cargo.lock")), payloads,
    publicReleaseApproved: false,
  }, null, 2)}\n`, "utf8");
  artifactsToHash.push(manifestName);

  const checksumLines = artifactsToHash.map((fileName) => {
    const digest = sha256File(path.join(stagingDir, fileName));
    return `${digest}  ${fileName}`;
  });
  writeFileSync(
    path.join(stagingDir, "SHA256SUMS.txt"),
    `${checksumLines.join("\n")}\n`,
    "utf8",
  );

  // Keep the previous staging intact until every replacement file and checksum exists.
  const previousDir = path.join(sandboxDir, "previous-release");
  const hadPrevious = existsSync(releaseDir);
  if (hadPrevious) renameSync(releaseDir, previousDir);
  try {
    renameSync(stagingDir, releaseDir);
  } catch (error) {
    if (hadPrevious) renameSync(previousDir, releaseDir);
    throw error;
  }

  console.log("\n====================================================");
  console.log(`Local release staged cleanly in ${releaseName}/ (${mustBeSigned ? "signed" : "UNSIGNED"}, not published):`);
  for (const line of checksumLines) {
    console.log(`  ${line}`);
  }
  console.log("  SHA256SUMS.txt");
  console.log("====================================================");
} finally {
  rmSync(sandboxDir, { recursive: true, force: true });
}
