/**
 * Lists the DLLs a Windows program needs in order to start, so the build can refuse one that needs
 * the Visual C++ runtime. Developer PCs have that runtime; a clean Windows does not.
 */

import { readFileSync } from "node:fs";
import path from "node:path";

const NOT_IN_WINDOWS = /^(?:vcruntime|msvcp|concrt|vcomp|vccorlib|mfc|atl)\d+.*\.dll$|^(?:ucrtbased|libgcc|libstdc\+\+|libwinpthread).*\.dll$/i;

/** Reads the normal and delay-loaded import tables of a PE file. */
export function importedDlls(bytes) {
  const pe = bytes.readUInt32LE(0x3c);
  if (bytes.toString("latin1", 0, 2) !== "MZ" || bytes.toString("latin1", pe, pe + 4) !== "PE\0\0") {
    throw new Error("Not a Windows program.");
  }
  const optional = pe + 24;
  const sectionTable = optional + bytes.readUInt16LE(pe + 20);
  const sections = Array.from({ length: bytes.readUInt16LE(pe + 6) }, (_, i) => {
    const at = sectionTable + i * 40;
    return {
      start: bytes.readUInt32LE(at + 12),
      size: Math.max(bytes.readUInt32LE(at + 8), bytes.readUInt32LE(at + 16)),
      raw: bytes.readUInt32LE(at + 20),
    };
  });
  const offset = (rva) => {
    const section = sections.find((s) => rva >= s.start && rva < s.start + s.size);
    if (!section) throw new Error("The program's import table can't be read.");
    return rva - section.start + section.raw;
  };
  const directories = optional + (bytes.readUInt16LE(optional) === 0x20b ? 112 : 96);
  const names = [];
  for (const [index, entrySize, nameField] of [[1, 20, 12], [13, 32, 4]]) {
    const table = bytes.readUInt32LE(directories + index * 8);
    if (table === 0) continue;
    for (let at = offset(table); bytes.readUInt32LE(at + nameField) !== 0; at += entrySize) {
      const start = offset(bytes.readUInt32LE(at + nameField));
      names.push(bytes.toString("latin1", start, bytes.indexOf(0, start)));
    }
  }
  return names;
}

export function missingOnCleanWindows(names) {
  return names.filter((name) => NOT_IN_WINDOWS.test(name));
}

export function assertStartsOnCleanWindows(file) {
  const names = importedDlls(readFileSync(file));
  if (names.length === 0) throw new Error(`${path.basename(file)}: no imports found, so the DLL check can't be trusted.`);
  const missing = missingOnCleanWindows(names);
  if (missing.length > 0) {
    throw new Error(`${path.basename(file)} needs ${missing.join(", ")}, which a clean Windows does not have.`);
  }
}
