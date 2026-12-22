/**
 * Optional Windows code signing with Microsoft Artifact Signing.
 *
 * Off unless STASH_SIGN_METADATA is set, so a normal build needs no account and stays unsigned.
 *   STASH_SIGN_METADATA  metadata.json with the account's endpoint and profile names, kept outside this project
 *   STASH_SIGN_DLIB      Azure.CodeSigning.Dlib.dll (x64) from Microsoft's Artifact Signing Client Tools
 *   STASH_SIGNTOOL       signtool.exe, if the newest installed Windows SDK should not be used
 *
 * No key or password is ever read here: you sign in to Azure yourself before building.
 * The installer script also calls this file: node scripts/sign.mjs <file> [...]
 */

import { execFileSync } from "node:child_process";
import { existsSync, readdirSync, readFileSync } from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";

const projectRoot = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "..");

export function signingEnabled(env = process.env) {
  return Boolean(env.STASH_SIGN_METADATA);
}

function requiredFile(env, name) {
  const file = env[name];
  if (!file || !path.isAbsolute(file) || !existsSync(file)) {
    throw new Error(`Signing is on, but ${name} is not the full path of an existing file.`);
  }
  return file;
}

function findSignTool(env) {
  if (env.STASH_SIGNTOOL) return requiredFile(env, "STASH_SIGNTOOL");
  const kits = path.join(env["ProgramFiles(x86)"] ?? "C:\\Program Files (x86)", "Windows Kits", "10", "bin");
  const versions = existsSync(kits) ? readdirSync(kits).filter((v) => /^10\./.test(v)) : [];
  versions.sort((a, b) => b.localeCompare(a, "en", { numeric: true }));
  for (const version of versions) {
    const tool = path.join(kits, version, "x64", "signtool.exe");
    if (existsSync(tool)) return tool;
  }
  throw new Error("Signing is on, but signtool.exe was not found. Install the Windows SDK signing tools.");
}

/** Returns the three things signing needs, or throws saying which one is wrong. Signs nothing. */
export function checkSigningSetup(env = process.env) {
  const metadata = requiredFile(env, "STASH_SIGN_METADATA");
  if (!path.relative(projectRoot, metadata).startsWith("..") && !path.isAbsolute(path.relative(projectRoot, metadata))) {
    throw new Error("Keep the signing metadata file outside the project folder.");
  }
  let settings;
  try {
    settings = JSON.parse(readFileSync(metadata, "utf8").replace(/^\uFEFF/, ""));
  } catch {
    throw new Error("The signing metadata file is not valid JSON.");
  }
  if (!/^https:\/\/[a-z0-9]+\.codesigning\.azure\.net\/?$/.test(settings?.Endpoint ?? "")) {
    throw new Error("The signing metadata file needs an Endpoint such as https://eus.codesigning.azure.net");
  }
  for (const name of ["CodeSigningAccountName", "CertificateProfileName"]) {
    if (typeof settings[name] !== "string" || !settings[name].trim()) {
      throw new Error(`The signing metadata file needs a ${name}.`);
    }
  }
  return { metadata, dlib: requiredFile(env, "STASH_SIGN_DLIB"), tool: findSignTool(env) };
}

/** Signs and timestamps the files, then checks them. Throws if any ends up unsigned or untrusted. */
export function signFiles(files, env = process.env) {
  const { metadata, dlib, tool } = checkSigningSetup(env);
  const options = { stdio: "inherit", env };
  execFileSync(
    tool,
    ["sign", "/v", "/fd", "SHA256", "/tr", "http://timestamp.acs.microsoft.com", "/td", "SHA256", "/dlib", dlib, "/dmdf", metadata, ...files],
    options,
  );
  execFileSync(tool, ["verify", "/pa", "/tw", ...files], options);
}

if (process.argv[1] && path.resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  const files = process.argv.slice(2);
  if (files.length === 0) throw new Error("Name at least one file to sign.");
  signFiles(files);
}
