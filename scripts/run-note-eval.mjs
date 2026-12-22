#!/usr/bin/env node
/**
 * Runs the Stash Long-Notes & Unified Library quality evaluation suite against a sandboxed `.tmp` folder.
 */

import { execFileSync } from "node:child_process";
import { mkdirSync } from "node:fs";
import path from "node:path";

const root = process.cwd();
const sandboxDir = path.join(root, ".tmp", "note-eval-sandbox");
mkdirSync(sandboxDir, { recursive: true });

const suitePath = process.argv[2] || "evals/notes-cases.json";

const env = {
  ...process.env,
  STASH_DATA_DIR: sandboxDir,
};
if (env.SSL_CERT_FILE && !env.CARGO_HTTP_CAINFO) {
  env.CARGO_HTTP_CAINFO = env.SSL_CERT_FILE;
  env.CARGO_HTTP_CHECK_REVOKE = "false";
}

const args = ["run", "--quiet", "-p", "stash-core", "--example", "run_note_evals", "--", suitePath];

try {
  if (process.platform === "win32") {
    execFileSync("cmd.exe", ["/c", "scripts\\with-msvc.cmd", "cargo", ...args], {
      stdio: "inherit",
      env,
    });
  } else {
    execFileSync("cargo", args, { stdio: "inherit", env });
  }
} catch (err) {
  process.exit(err.status || 1);
}
