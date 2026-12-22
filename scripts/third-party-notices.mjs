/**
 * Collects the licence texts of everything compiled into the Windows app, so the
 * installer can carry the notices those licences ask for.
 */
import { execFileSync } from "node:child_process";
import { existsSync, readdirSync, readFileSync, writeFileSync } from "node:fs";
import path from "node:path";

const TARGET = "x86_64-pc-windows-msvc";
const LICENSE_FILE = /^(licen[sc]e|copying|copyright|notice|unlicense)/i;

function licenseTexts(dir) {
  return readdirSync(dir, { withFileTypes: true })
    .filter((entry) => entry.isFile() && LICENSE_FILE.test(entry.name))
    .map((entry) => readFileSync(path.join(dir, entry.name), "utf8").replace(/\r\n/g, "\n").trim())
    .filter(Boolean);
}

function rustPackages(root) {
  const meta = JSON.parse(
    execFileSync(
      "cargo",
      ["metadata", "--format-version", "1", "--locked", "--filter-platform", TARGET],
      { cwd: root, encoding: "utf8", maxBuffer: 256 * 1024 * 1024 },
    ),
  );
  const nodes = new Map(meta.resolve.nodes.map((node) => [node.id, node]));
  const queue = [...meta.workspace_members];
  const seen = new Set(queue);
  while (queue.length > 0) {
    for (const dep of nodes.get(queue.pop()).deps) {
      const shipped = dep.dep_kinds.some((k) => k.kind === null);
      if (shipped && !seen.has(dep.pkg)) {
        seen.add(dep.pkg);
        queue.push(dep.pkg);
      }
    }
  }
  return meta.packages
    .filter((p) => seen.has(p.id) && p.source)
    .map((p) => ({
      name: `${p.name} ${p.version}`,
      license: p.license ?? "see text",
      url: p.repository ?? `https://crates.io/crates/${p.name}`,
      texts: licenseTexts(path.dirname(p.manifest_path)),
    }));
}

function npmPackages(root) {
  const lock = JSON.parse(readFileSync(path.join(root, "package-lock.json"), "utf8"));
  return Object.entries(lock.packages)
    .filter(([key, value]) => key && !value.dev && existsSync(path.join(root, key)))
    .map(([key, value]) => {
      const name = key.replace(/^.*node_modules\//, "");
      return {
        name: `${name} ${value.version}`,
        license: value.license,
        url: `https://www.npmjs.com/package/${name}`,
        texts: licenseTexts(path.join(root, key)),
      };
    });
}

/** Fills in packages that were published without their licence file, and parts that aren't packages. */
function completeTexts(root, packages) {
  const saved = (name) =>
    readFileSync(path.join(root, "installer", "third-party", name), "utf8").replace(/\r\n/g, "\n").trim();
  const from = (crate) => packages.find((p) => p.name.startsWith(`${crate} `))?.texts ?? [];
  const sources = {
    "alloc-stdlib": () => from("alloc-no-stdlib"), // same project
    selectors: () => from("cssparser"), // the MPL-2.0 text
    "webview2-com": () => [saved("webview2-rs-LICENSE.txt")],
    "webview2-com-macros": () => [saved("webview2-rs-LICENSE.txt")],
    "webview2-com-sys": () => [saved("webview2-rs-LICENSE.txt")],
  };
  for (const pkg of packages) {
    if (pkg.texts.length === 0) pkg.texts = sources[pkg.name.split(" ")[0]]?.() ?? [];
  }
  const apache = packages.flatMap((p) => p.texts).find((t) => /^\s*Apache License/.test(t));
  const rustVersion = execFileSync("rustc", ["--version"], { encoding: "utf8" }).split(" ")[1];
  packages.push(
    {
      name: "Microsoft WebView2 Loader",
      license: "BSD-3-Clause",
      url: "https://www.nuget.org/packages/Microsoft.Web.WebView2",
      texts: [saved("webview2-loader-LICENSE.txt")],
    },
    {
      name: "NSIS installer software",
      license: "zlib and CPL-1.0",
      url: "https://nsis.sourceforge.io",
      // Without the bzip2 licence: this installer uses NSIS's LZMA compression only.
      texts: [saved("nsis-COPYING.txt")],
    },
    {
      name: `Rust standard library ${rustVersion}`,
      license: "MIT OR Apache-2.0",
      url: "https://github.com/rust-lang/rust",
      texts: apache ? [apache] : [],
    },
  );
  const missing = packages.filter((p) => p.texts.length === 0).map((p) => p.name);
  if (missing.length > 0) throw new Error(`No licence text found for: ${missing.join(", ")}`);
}

export function writeThirdPartyNotices(root, outFile) {
  const packages = [...rustPackages(root), ...npmPackages(root)];
  completeTexts(root, packages);
  packages.sort((a, b) => a.name.localeCompare(b.name));
  const byText = new Map();
  for (const pkg of packages) {
    for (const text of new Set(pkg.texts)) {
      byText.set(text, [...(byText.get(text) ?? []), pkg.name]);
    }
  }
  const rule = "=".repeat(78);
  const lines = [
    "Third-party notices",
    "",
    "This app includes the open-source packages listed here. Their source code is at",
    "the addresses shown, and their licence texts follow the list. SQLite, which is",
    "also included, is in the public domain.",
    "",
    "Not open source: the programs also contain parts of the Microsoft Visual C++",
    "runtime, which Microsoft lets developers include under the Visual Studio terms.",
    "",
    ...packages.map((p) => `- ${p.name} (${p.license}) ${p.url}`),
  ];
  for (const [text, names] of byText) {
    lines.push("", rule, `Used by: ${names.join(", ")}`, rule, "", text);
  }
  writeFileSync(outFile, `\uFEFF${lines.join("\n")}\n`.replace(/\n/g, "\r\n"), "utf8");
  return packages.length;
}
