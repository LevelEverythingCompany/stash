import { readFileSync } from "node:fs";
import { describe, expect, it } from "vitest";
// @ts-expect-error — plain ESM utility script imported for direct rule testing
import { importedDlls, missingOnCleanWindows } from "../../scripts/check-dlls.mjs";

describe("DLL check for a clean Windows", () => {
  it("flags the Visual C++ runtime and accepts DLLs that are part of Windows", () => {
    const bad = ["VCRUNTIME140.dll", "vcruntime140_1.dll", "MSVCP140.dll", "ucrtbased.dll", "libgcc_s_seh-1.dll"];
    const fine = ["KERNEL32.dll", "ntdll.dll", "api-ms-win-crt-runtime-l1-1-0.dll", "bcryptprimitives.dll", "shell32.dll"];
    expect(missingOnCleanWindows([...fine, ...bad])).toEqual(bad);
  });

  it("refuses a file that is not a Windows program", () => {
    expect(() => importedDlls(Buffer.alloc(4096))).toThrow(/Not a Windows program/);
  });

  it.runIf(process.platform === "win32")("reads the DLLs of a real program", () => {
    const names = importedDlls(readFileSync(process.execPath)).map((name: string) => name.toLowerCase());
    expect(names).toContain("kernel32.dll");
  });
});
