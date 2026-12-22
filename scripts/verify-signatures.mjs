/**
 * Opens a finished installer and checks every program and library inside it, plus the installer itself.
 * Each must have a valid, trusted, timestamped signature from the same publisher.
 *
 * Usage: node scripts/verify-signatures.mjs <setup.exe>     (Windows and 7-Zip only; nothing is run)
 */

import { execFileSync } from "node:child_process";
import { closeSync, existsSync, mkdtempSync, openSync, readdirSync, readSync, rmSync } from "node:fs";
import os from "node:os";
import path from "node:path";
import { fileURLToPath } from "node:url";

/** Files that must be in the installer. Anything else that Windows can run is checked as well. */
export const REQUIRED_FILES = ["Stash.exe", "stash-mcp.exe", "Uninstall.exe", "System.dll", "nsDialogs.dll"];

/** Returns the problems found, in plain words. An empty list means every file is fine. */
export function signatureProblems(records, required = REQUIRED_FILES) {
  const problems = [];
  const names = records.map((r) => path.win32.basename(r.file).toLowerCase());
  for (const name of required) {
    if (!names.includes(name.toLowerCase())) problems.push(`${name}: not found in the installer`);
  }
  for (const r of records) {
    const name = path.win32.basename(r.file);
    if (r.status === "NotSigned") problems.push(`${name}: not signed`);
    else if (r.status !== "Valid") problems.push(`${name}: signature is not valid (${r.status})`);
    else if (!r.timestamped) problems.push(`${name}: signature has no timestamp`);
  }
  if (new Set(records.filter((r) => r.status === "Valid").map((r) => r.publisher)).size > 1) {
    problems.push("the files are not all signed by the same publisher");
  }
  return problems;
}

/** What an unsigned release's notes must tell people. Returns whatever is missing. */
export function missingUnsignedWarnings(notes) {
  return [
    ["that the installer is not signed", /installer is (?:not signed|unsigned)/i],
    ["that Windows may show an unknown publisher warning", /unknown publisher/i],
    ["that Smart App Control may block it", /block[^\n]*smart app control|smart app control[^\n]*block/i],
  ].flatMap(([what, pattern]) => (pattern.test(notes) ? [] : [what]));
}

/** Windows' own answer for each file. */
export function readSignatures(files) {
  const script = `
    $ErrorActionPreference = 'Stop'; $ProgressPreference = 'SilentlyContinue'
    [Console]::OutputEncoding = [Text.Encoding]::UTF8
    $out = foreach ($file in ($env:STASH_VERIFY_FILES | ConvertFrom-Json)) {
      $s = Get-AuthenticodeSignature -LiteralPath $file
      [pscustomobject]@{ file = $file; status = [string]$s.Status; timestamped = ($null -ne $s.TimeStamperCertificate)
        publisher = $(if ($s.SignerCertificate) { $s.SignerCertificate.Subject } else { $null }) }
    }
    ConvertTo-Json -InputObject @($out) -Compress`;
  const env = { ...process.env, STASH_VERIFY_FILES: JSON.stringify(files) };
  // A PowerShell 7 parent leaves its module folders here, which Windows PowerShell can't load.
  for (const key of Object.keys(env)) if (key.toLowerCase() === "psmodulepath") delete env[key];
  const encoded = Buffer.from(script, "utf16le").toString("base64");
  const out = execFileSync("powershell.exe", ["-NoProfile", "-NonInteractive", "-EncodedCommand", encoded], {
    encoding: "utf8",
    env,
    stdio: ["ignore", "pipe", "inherit"],
  });
  return JSON.parse(out);
}

/** True for any Windows program or library, whatever its name. */
export function isWindowsProgram(file) {
  const start = Buffer.alloc(2);
  const handle = openSync(file, "r");
  try {
    return readSync(handle, start, 0, 2, 0) === 2 && start.toString("latin1") === "MZ";
  } finally {
    closeSync(handle);
  }
}

function find7Zip() {
  const candidates = [process.env.ProgramFiles, process.env["ProgramFiles(x86)"]]
    .filter(Boolean)
    .map((dir) => path.join(dir, "7-Zip", "7z.exe"));
  const found = candidates.find((p) => existsSync(p));
  if (!found) throw new Error("7-Zip is needed to look inside the finished installer.");
  return found;
}

export function programsInInstaller(installer, unpackDir) {
  execFileSync(find7Zip(), ["x", "-y", `-o${unpackDir}`, installer], { stdio: "ignore" });
  return readdirSync(unpackDir, { recursive: true, withFileTypes: true })
    .filter((entry) => entry.isFile())
    .map((entry) => path.join(entry.parentPath, entry.name))
    .filter(isWindowsProgram);
}

export function verifyInstaller(installer) {
  const unpackDir = mkdtempSync(path.join(os.tmpdir(), "stash-verify-"));
  try {
    const records = readSignatures([path.resolve(installer), ...programsInInstaller(installer, unpackDir)]);
    const problems = signatureProblems(records);
    if (problems.length > 0) {
      throw new Error(`The installer failed its signature check:\n  - ${problems.join("\n  - ")}`);
    }
    return records.length;
  } finally {
    rmSync(unpackDir, { recursive: true, force: true });
  }
}

if (process.argv[1] && path.resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  try {
    console.log(`Signatures: ${verifyInstaller(process.argv[2])} files, all valid, trusted and timestamped.`);
  } catch (error) {
    console.error(error.message);
    process.exit(1);
  }
}
