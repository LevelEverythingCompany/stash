import { describe, expect, it } from "vitest";
// @ts-expect-error — plain ESM utility script imported for direct rule testing
import { scanCommitMetadata, scanFileEntry, scanText } from "../../scripts/secret-guard.mjs";

describe("secret-guard private key & certificate protection", () => {
  it("allows only Claude's exact public co-author trailer, retaining mailbox checks elsewhere", () => {
    const bot = ["noreply", "anthropic.com"].join("@");
    const personal = ["fictional-private-person", "example.test"].join("@");
    expect(scanCommitMetadata(`Co-Authored-By: Claude <${bot}>`)).toEqual([]);
    expect(scanCommitMetadata(`Co-Authored-By: Someone <${personal}>`).some((f: {rule:string}) => f.rule === "email-address")).toBe(true);
    expect(scanCommitMetadata(`Co-Authored-By: Claude <${bot}> ${personal}`).length).toBeGreaterThan(0);
    expect(scanText("document.md", bot).length).toBeGreaterThan(0);
  });
  it("blocks PEM private keys (standard, encrypted, RSA, EC, and OpenSSH)", () => {
    for (const kind of ["", "ENCRYPTED ", "RSA ", "EC ", "OPENSSH "]) {
      const header = ["-----" + "BEGIN", `${kind}PRIVATE`, "KEY-----"].join(" ").replace(/\s+/g, " ");
      const findings = scanText("synthetic.txt", header);
      expect(
        findings.some((f: { rule: string }) => f.rule === "pem-private-key"),
        `expected pem-private-key for ${kind || "PKCS8"}`,
      ).toBe(true);
    }
  });

  it("blocks minisign and rsign secret keys (commented and raw payload lines)", () => {
    const commentedMinisign = ["untrusted", "comment:", "minisign encrypted", "secret", "key"].join(
      " ",
    );
    const commentedRsign = ["untrusted", "comment:", "rsign", "secret", "key"].join(" ");
    const rawPayload = `RWR${"TY"}${"Q".repeat(96)}=`;

    for (const sample of [commentedMinisign, commentedRsign, rawPayload]) {
      const findings = scanText("synthetic-minisign.txt", sample);
      expect(
        findings.some((f: { rule: string }) => f.rule === "minisign-secret-key"),
      ).toBe(true);
    }
  });

  it("blocks .pfx, .p12, and .key certificate/private-key files even when binary", () => {
    const binaryWithNull = Buffer.from([0x30, 0x82, 0x00, 0x01, 0xff]);
    for (const ext of [".p" + "fx", ".p" + "12", ".k" + "ey"]) {
      const findings = scanFileEntry(`certs/codesign${ext}`, binaryWithNull);
      expect(
        findings.some((f: { rule: string }) => f.rule === "forbidden-key-file"),
        `expected forbidden-key-file for ${ext}`,
      ).toBe(true);
    }
  });

  it("blocks Tauri updater private keys (env assignment and base64-encoded minisign secret)", () => {
    const envVarName = ["TAURI", "SIGNING", "PRIVATE", "KEY"].join("_");
    const envAssignment = `${envVarName}="${"Z".repeat(48)}"`;
    const envFindings = scanText("ci.env", envAssignment);
    expect(
      envFindings.some((f: { rule: string }) => f.rule === "tauri-updater-private-key"),
    ).toBe(true);

    const rawSecretText = `${["untrusted", "comment:", "rsign encrypted", "secret", "key"].join(" ")}\n${"B".repeat(88)}`;
    const base64EncodedSecret = Buffer.from(rawSecretText, "utf8").toString("base64");
    const b64Findings = scanText("config.txt", base64EncodedSecret);
    expect(
      b64Findings.some((f: { rule: string }) => f.rule === "tauri-updater-private-key"),
    ).toBe(true);

    // Explicitly allows safe placeholder strings used in documentation
    const placeholder = `${envVarName}=REPLACE_WITH_LOCAL_KEY_PATH`;
    expect(scanText("docs/release.md", placeholder)).toEqual([]);
  });
});
