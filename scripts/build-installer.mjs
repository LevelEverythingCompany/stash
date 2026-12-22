#!/usr/bin/env node
/**
 * One-command installer builder for Stash.
 *
 * Windows:
 *   1. Compiles `stash-mcp.exe` in release mode.
 *   2. Builds the frontend and release `stash-desktop.exe` via Tauri (`tauri build --no-bundle`).
 *   3. Packages a clean per-user Windows `.exe` installer via NSIS (`makensis.exe`),
 *      bundling `Stash.exe` and `stash-mcp.exe` side by side.
 *
 * macOS / Linux:
 *   Stages the companion `stash-mcp` binary and runs `tauri build` for native bundles (.dmg/.app).
 */

import { execFileSync } from "node:child_process";
import { copyFileSync, existsSync, mkdirSync, readFileSync, rmSync, statSync } from "node:fs";
import os from "node:os";
import path from "node:path";
import { assertStartsOnCleanWindows } from "./check-dlls.mjs";
import { signFiles, signingEnabled } from "./sign.mjs";
import { writeThirdPartyNotices } from "./third-party-notices.mjs";

function detectTargetTriple() {
  const out = execFileSync("rustc", ["-vV"], { encoding: "utf8" });
  const match = out.match(/^host:\s*(.+)$/m);
  if (!match) {
    throw new Error("Could not detect Rust host target triple from `rustc -vV`.");
  }
  return match[1].trim();
}

function buildEnv(extraFlags = []) {
  const env = { ...process.env };
  if (env.SSL_CERT_FILE && !env.CARGO_HTTP_CAINFO) {
    env.CARGO_HTTP_CAINFO = env.SSL_CERT_FILE;
    env.CARGO_HTTP_CHECK_REVOKE = "false";
  }
  // Rust writes source paths into programs. Leave out the builder's own folders and user name.
  const flags = env.CARGO_ENCODED_RUSTFLAGS?.split("\x1f") ?? env.RUSTFLAGS?.split(/\s+/) ?? [];
  const cargoHome = env.CARGO_HOME ?? path.join(os.homedir(), ".cargo");
  env.CARGO_ENCODED_RUSTFLAGS = [
    ...flags.filter(Boolean),
    ...extraFlags,
    `--remap-path-prefix=${os.homedir()}=home`,
    `--remap-path-prefix=${cargoHome}=cargo`,
    `--remap-path-prefix=${process.cwd()}=stash`,
  ].join("\x1f");
  return env;
}

function assertNoBuilderPaths(file) {
  const bytes = readFileSync(file);
  for (const form of [os.homedir(), os.homedir().replaceAll("\\", "/")]) {
    if (bytes.includes(Buffer.from(form, "utf8")) || bytes.includes(Buffer.from(form, "utf16le"))) {
      throw new Error(`${path.basename(file)} contains the builder's home folder path.`);
    }
  }
}

function run(cmd, args, extraFlags = []) {
  const isWin = process.platform === "win32";
  const env = buildEnv(extraFlags);

  if (isWin && (cmd === "cargo" || cmd === "npx")) {
    execFileSync("cmd.exe", ["/c", "scripts\\with-msvc.cmd", cmd, ...args], {
      stdio: "inherit",
      env,
    });
  } else {
    execFileSync(cmd, args, { stdio: "inherit", env });
  }
}

function findMakensis() {
  const candidates = [];
  if (process.env.LOCALAPPDATA) {
    candidates.push(path.join(process.env.LOCALAPPDATA, "tauri", "NSIS", "makensis.exe"));
  }
  if (process.env["ProgramFiles(x86)"]) {
    candidates.push(path.join(process.env["ProgramFiles(x86)"], "NSIS", "makensis.exe"));
  }
  if (process.env.ProgramFiles) {
    candidates.push(path.join(process.env.ProgramFiles, "NSIS", "makensis.exe"));
  }

  for (const p of candidates) {
    if (existsSync(p)) return p;
  }
  return "makensis.exe";
}

const root = process.cwd();
const triple = detectTargetTriple();

console.log(`1/3 Building native AI connector (stash-mcp) for ${triple}...`);
// Build the Visual C++ runtime into the connector: a clean Windows doesn't have it. Tauri does this for the app.
const connectorFlags = process.platform === "win32" ? ["-Ctarget-feature=+crt-static"] : [];
run("cargo", ["build", "--locked", "--release", "-p", "stash-mcp"], connectorFlags);

if (process.platform === "win32") {
  console.log("2/3 Building Stash desktop app (release)...");
  run("npx", ["tauri", "build", "--no-bundle"]);

  const outDir = path.join(root, "target", "release", "bundle", "nsis");
  mkdirSync(outDir, { recursive: true });

  for (const name of ["stash-desktop.exe", "stash-mcp.exe"]) {
    assertNoBuilderPaths(path.join(root, "target", "release", name));
    assertStartsOnCleanWindows(path.join(root, "target", "release", name));
  }
  const notices = writeThirdPartyNotices(
    root,
    path.join(root, "target", "release", "THIRD-PARTY-NOTICES.txt"),
  );
  console.log(`Third-party notices: ${notices} parts, each with its licence text.`);

  // Work on copies: signing changes a program, and Cargo would reuse the changed file next time.
  const filesDir = path.join(root, "target", "release", "installer-files");
  rmSync(filesDir, { recursive: true, force: true });
  mkdirSync(filesDir, { recursive: true });
  const toSign = ["stash-desktop.exe", "stash-mcp.exe"].map((name) => {
    const copy = path.join(filesDir, name);
    copyFileSync(path.join(root, "target", "release", name), copy);
    return copy;
  });

  const makensis = findMakensis();
  const nsisArgs = [];
  if (signingEnabled()) {
    // The installer unpacks these two helpers while it runs, and Smart App Control checks them too.
    const pluginSource = path.join(path.dirname(makensis), "Plugins", "x86-unicode");
    const pluginDir = path.join(filesDir, "nsis-plugins");
    mkdirSync(pluginDir);
    for (const name of ["System.dll", "nsDialogs.dll"]) {
      copyFileSync(path.join(pluginSource, name), path.join(pluginDir, name));
      toSign.push(path.join(pluginDir, name));
    }
    console.log("Signing the programs and installer helpers...");
    signFiles(toSign);
    nsisArgs.push(`/DSIGNED_PLUGINS=${pluginDir}`, `/DSIGN_SCRIPT=${path.join(root, "scripts", "sign.mjs")}`);
  } else {
    console.log("Signing is off: this installer will be unsigned.");
  }
  const nsiScript = path.join(root, "installer", "windows", "stash-installer.nsi");
  console.log("3/3 Packaging one-download Windows installer (.exe)...");
  execFileSync(makensis, [...nsisArgs, nsiScript], { stdio: "inherit", env: buildEnv() });

  const installerPath = path.join(outDir, "Stash_0.1.0_x64-setup.exe");
  if (!existsSync(installerPath)) {
    throw new Error("Expected installer output was not created.");
  }
  const sizeMb = (statSync(installerPath).size / (1024 * 1024)).toFixed(2);
  console.log(`Installer ready: target/release/bundle/nsis/Stash_0.1.0_x64-setup.exe (${sizeMb} MB)`);
} else {
  const builtBin = path.join(root, "target", "release", "stash-mcp");
  const binDir = path.join(root, "src-tauri", "binaries");
  mkdirSync(binDir, { recursive: true });
  copyFileSync(builtBin, path.join(binDir, `stash-mcp-${triple}`));

  console.log("2/3 Building native desktop bundle with Tauri...");
  run("npx", ["tauri", "build", "--config", "src-tauri/tauri.installer.conf.json"]);
  console.log("3/3 Installer build finished cleanly.");
}
