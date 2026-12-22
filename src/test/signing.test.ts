import { mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import os from "node:os";
import path from "node:path";
import { afterAll, beforeAll, describe, expect, it } from "vitest";
// @ts-expect-error — plain ESM utility script imported for direct rule testing
import { checkSigningSetup, signingEnabled } from "../../scripts/sign.mjs";
// @ts-expect-error — plain ESM utility script imported for direct rule testing
import { missingUnsignedWarnings, REQUIRED_FILES, signatureProblems } from "../../scripts/verify-signatures.mjs";

const good = ["Stash_0.1.0_x64-setup.exe", ...REQUIRED_FILES].map((file) => ({
  file: `C:\\unpacked\\${file}`,
  status: "Valid",
  timestamped: true,
  publisher: "CN=Fictional Publisher",
}));
const change = (index: number, part: object) => good.map((r, i) => (i === index ? { ...r, ...part } : r));

describe("release signature check", () => {
  it("accepts an installer whose files are all signed, timestamped and from one publisher", () => {
    expect(signatureProblems(good)).toEqual([]);
  });

  it("names every file that is unsigned, invalid, untimestamped or missing", () => {
    for (let i = 0; i < good.length; i += 1) {
      const name = good[i].file.split("\\").pop();
      expect(signatureProblems(change(i, { status: "NotSigned", timestamped: false }))).toEqual([`${name}: not signed`]);
      expect(signatureProblems(change(i, { status: "HashMismatch" }))).toEqual([`${name}: signature is not valid (HashMismatch)`]);
      expect(signatureProblems(change(i, { status: "UnknownError" }))[0]).toContain("not valid");
      expect(signatureProblems(change(i, { timestamped: false }))).toEqual([`${name}: signature has no timestamp`]);
    }
    expect(signatureProblems(good.filter((r) => !r.file.endsWith("Uninstall.exe")))).toEqual([
      "Uninstall.exe: not found in the installer",
    ]);
    expect(signatureProblems(change(2, { publisher: "CN=Someone Else" }))).toHaveLength(1);
    const extra = { file: "C:\\unpacked\\surprise.dll", status: "NotSigned", timestamped: false, publisher: "" };
    expect(signatureProblems([...good, extra])).toEqual(["surprise.dll: not signed"]);
  });
});

describe("unsigned release notes", () => {
  it("must warn that it is unsigned, may be warned about, and may be blocked", () => {
    const notes = "The installer is not signed. Expect an Unknown publisher warning.\nSmart App Control can block it.";
    expect(missingUnsignedWarnings(notes)).toEqual([]);
    expect(missingUnsignedWarnings("")).toHaveLength(3);
    for (const line of [/not signed/, /Unknown publisher/, /block/]) {
      expect(missingUnsignedWarnings(notes.replace(line, "..."))).toHaveLength(1);
    }
    expect(missingUnsignedWarnings(readFileSync("CHANGELOG.md", "utf8"))).toEqual([]);
  });
});

describe("signing setup", () => {
  let dir = "";
  beforeAll(() => {
    dir = mkdtempSync(path.join(os.tmpdir(), "stash-signing-"));
  });
  afterAll(() => rmSync(dir, { recursive: true, force: true }));

  const settings = {
    Endpoint: "https://eus.codesigning.azure.net",
    CodeSigningAccountName: "fictional-account",
    CertificateProfileName: "fictional-profile",
  };
  const env = (content: string) => {
    const file = path.join(dir, "metadata.json");
    const tool = path.join(dir, "tool");
    writeFileSync(file, content);
    writeFileSync(tool, "");
    return { STASH_SIGN_METADATA: file, STASH_SIGN_DLIB: tool, STASH_SIGNTOOL: tool };
  };

  it("is off by default and accepts complete settings", () => {
    expect(signingEnabled({})).toBe(false);
    expect(checkSigningSetup(env(JSON.stringify(settings))).metadata).toContain("metadata.json");
  });

  it("refuses incomplete settings, look-alike addresses and a file kept in the project", () => {
    for (const bad of [
      "{",
      "null",
      "{}",
      JSON.stringify({ ...settings, Endpoint: "https://codesigning.azure.net.example.com" }),
      JSON.stringify({ ...settings, CodeSigningAccountName: " " }),
      JSON.stringify({ ...settings, CertificateProfileName: undefined }),
    ]) {
      expect(() => checkSigningSetup(env(bad)), bad).toThrow(/signing metadata file/);
    }
    const inside = { ...env(JSON.stringify(settings)), STASH_SIGN_METADATA: path.resolve("package.json") };
    expect(() => checkSigningSetup(inside)).toThrow(/outside the project/);
  });
});
