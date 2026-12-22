import { execFileSync } from "node:child_process";
import { existsSync, readdirSync, readFileSync } from "node:fs";
import path from "node:path";
import { describe, expect, it } from "vitest";

const ROOT = process.cwd();

const FORBIDDEN_NETWORK_CRATES = [
  "reqwest",
  "hyper",
  "ureq",
  "curl",
  "isahc",
  "surf",
  "awc",
  "tungstenite",
  "tokio-tungstenite",
  "tauri-plugin-http",
  "tauri-plugin-updater",
  "tauri-plugin-websocket",
  "sentry",
  "posthog",
  "opentelemetry",
];

function walkFiles(dir: string, ignoreDirs = new Set<string>()): string[] {
  const results: string[] = [];
  for (const entry of readdirSync(dir, { withFileTypes: true })) {
    if (ignoreDirs.has(entry.name)) continue;
    const full = path.join(dir, entry.name);
    if (entry.isDirectory()) {
      results.push(...walkFiles(full, ignoreDirs));
    } else {
      results.push(full);
    }
  }
  return results;
}

function runWorkspaceDefaultNormalTree(): string {
  return execFileSync(
    "cargo",
    ["tree", "--offline", "-e", "normal", "-p", "stash-core", "-p", "stash-mcp", "-p", "stash-desktop"],
    { cwd: ROOT, encoding: "utf8" },
  );
}

function stripRustCfgTestModule(source: string): string {
  const marker = "#[cfg(test)]";
  const idx = source.indexOf(marker);
  return idx === -1 ? source : source.slice(0, idx);
}

describe("Automated Privacy & Zero-Network Surface Audit", () => {
  it(
    "proves stash-core, stash-mcp, and default stash-desktop compile zero HTTP, WebSocket, or telemetry crates",
    () => {
      const tree = runWorkspaceDefaultNormalTree().toLowerCase();
      for (const banned of FORBIDDEN_NETWORK_CRATES) {
        const regex = new RegExp(`\\b${banned.replace(/-/g, "[-_]")}\\s+v\\d`, "i");
        expect(
          tree,
          `unexpected network/telemetry crate "${banned}" found in default normal workspace dependency tree`,
        ).not.toMatch(regex);
      }

      const updaterConf = JSON.parse(
        readFileSync(path.join(ROOT, "src-tauri", "updater.config.json"), "utf8"),
      );
      expect(updaterConf.enabled).toBe(false);
      expect(updaterConf.pubkey).toContain("REPLACE_WITH");
    },
    30_000,
  );

  it("proves npm runtime dependencies, Tauri capabilities, and CSP forbid remote scripts, fonts, and network connections", () => {
    const pkgJson = JSON.parse(readFileSync(path.join(ROOT, "package.json"), "utf8"));
    const runtimeDeps = Object.keys(pkgJson.dependencies ?? {}).sort();
    expect(runtimeDeps).toEqual(["@tauri-apps/api", "lucide-react", "react", "react-dom"]);

    const capabilities = JSON.parse(
      readFileSync(path.join(ROOT, "src-tauri", "capabilities", "default.json"), "utf8"),
    );
    expect(capabilities.permissions).toEqual([]);

    const tauriConf = JSON.parse(
      readFileSync(path.join(ROOT, "src-tauri", "tauri.conf.json"), "utf8"),
    );
    const csp: string = tauriConf.app.security.csp;
    expect(csp).toContain("default-src 'none'");
    expect(csp).toContain("script-src 'self'");
    expect(csp).toContain("font-src 'self'");
    expect(csp).toContain("connect-src 'self' ipc: http://ipc.localhost");
    expect(csp).not.toMatch(/https?:\/\/(?!ipc\.localhost)/i);
    expect(csp).not.toContain("unsafe-eval");
  });

  it("proves runtime Rust and React source files contain zero fetch, WebSocket, XHR, beacon, socket, or remote URLs", () => {
    const uiFiles = walkFiles(path.join(ROOT, "src"), new Set(["test"]));
    const rustFiles = [
      ...walkFiles(path.join(ROOT, "crates"), new Set(["tests", "examples"])),
      ...walkFiles(path.join(ROOT, "src-tauri", "src")),
    ].filter((f) => f.endsWith(".rs"));

    const bannedBrowserCalls = [
      /\bfetch\s*\(/,
      /\bXMLHttpRequest\b/,
      /\bWebSocket\b/,
      /\bEventSource\b/,
      /\bsendBeacon\b/,
    ];

    for (const file of uiFiles) {
      if (!/\.(ts|tsx|css)$/.test(file)) continue;
      const content = readFileSync(file, "utf8");
      for (const pattern of bannedBrowserCalls) {
        expect(content, `${path.relative(ROOT, file)} matched ${pattern}`).not.toMatch(pattern);
      }
      const urls = content.match(/(?:https?|wss?):\/\/[^\s"'`)<>]+/gi) ?? [];
      for (const url of urls) {
        // W3C inline SVG XML namespace declaration is not a network request
        expect(url, `unexpected remote URL in ${path.relative(ROOT, file)}`).toBe(
          "http://www.w3.org/2000/svg",
        );
      }
    }

    const bannedRustSockets = [/\bTcpStream\b/, /\bUdpSocket\b/, /\bTcpListener\b/];
    for (const file of rustFiles) {
      const runtimeCode = stripRustCfgTestModule(readFileSync(file, "utf8"));
      for (const pattern of bannedRustSockets) {
        expect(runtimeCode, `${path.relative(ROOT, file)} matched ${pattern}`).not.toMatch(pattern);
      }
      const urls = runtimeCode.match(/(?:https?|wss?):\/\/[^\s"'`)<>]+/gi) ?? [];
      for (const url of urls) {
        // Only the minimum-length validator literal `"https://a.bc"` in updater.rs is allowed
        expect(url, `unexpected remote URL in ${path.relative(ROOT, file)}`).toBe("https://a.bc");
      }
    }
  });

  it("proves static site/ has zero scripts, trackers, or external assets, matches brand.json, and uses local fictional screenshots", () => {
    const brand = JSON.parse(readFileSync(path.join(ROOT, "brand.json"), "utf8"));
    const siteHtml = readFileSync(path.join(ROOT, "site", "index.html"), "utf8");
    const siteCss = readFileSync(path.join(ROOT, "site", "styles.css"), "utf8");

    // Zero scripts, inline JS handlers or iframes. The only remote URLs are links to the project page.
    expect(siteHtml).not.toMatch(/<script\b/i);
    expect(siteHtml).not.toMatch(/<iframe\b/i);
    expect(siteHtml).not.toMatch(/\bon[a-z]+\s*=/i);
    const projectPage = "https://github.com/LevelEverythingCompany/stash";
    const links = [...siteHtml.matchAll(/<a\b[^>]*\bhref="(https?:[^"]+)"/gi)].map((m) => m[1]);
    expect(links.length).toBeGreaterThan(0);
    for (const link of links) {
      expect(link === projectPage || link.startsWith(`${projectPage}/`), link).toBe(true);
    }
    expect(siteHtml.match(/(?:https?|wss?):\/\//gi)?.length).toBe(links.length);
    expect(siteCss).not.toMatch(/(?:https?|wss?):\/\//i);
    expect(siteCss).not.toMatch(/@import\b/i);

    // Brand parity with single-source brand.json
    expect(siteHtml).toContain(`<title>${brand.windowTitle}</title>`);
    expect(siteHtml).toContain(`data-brand="app-name">${brand.appName}<`);
    expect(siteHtml).toContain(`data-brand="mascot-name">${brand.mascotName}<`);
    expect(siteHtml).toContain(`href="#download"`);
    expect(siteHtml).toContain(`${projectPage}/releases/download/v0.1.0/Stash_0.1.0_x64-setup.exe`);

    // Every image in site/index.html is a local fictional screenshot that exists inside site/
    const imgMatches = [...siteHtml.matchAll(/<img[^>]+src="([^"]+)"/gi)];
    expect(imgMatches.length).toBeGreaterThanOrEqual(3);
    for (const m of imgMatches) {
      const src = m[1];
      expect(src).not.toMatch(/^(?:https?:)?\/\//i);
      expect(existsSync(path.join(ROOT, "site", src)), `missing site/${src}`).toBe(true);
    }
  });
});
