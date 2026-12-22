import { invoke } from "@tauri-apps/api/core";
import type { CaptureReport, CaptureSettings, SkillDocument, SkillSummary } from "../types";

// The in-memory stand-in used in the browser preview and tests. It follows the same rules as
// the real app: an AI's suggested skill waits for you, and built-in skills can't be removed.

function isTauri(): boolean {
  return typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;
}

interface MockSkill {
  doc: SkillDocument;
}

interface Round7MockState {
  capture: CaptureSettings;
  skills: MockSkill[];
}

const BUILT_IN: Array<[string, string, string]> = [
  [
    "stash-notebook",
    "How to use the user's Stash notebook: ask first, say how sure each answer is, never guess.",
    "Before answering anything about the user's life, work or past decisions, call `ask` with one short question.",
  ],
  [
    "stash-team",
    "How to work alongside the user's other AI helpers: inbox, who's on, watch out, handoff.",
    "At the start, call `inbox` and `who_is_on`. Before changing a project, run the \"before I change\" errand.",
  ],
  [
    "stash-capture",
    "How the user can send notes to Stash from their phone or another app through the inbox folder.",
    "Stash files any .md or .txt file that lands in its inbox folder within about 5 minutes.",
  ],
];

function labelFor(source: SkillSummary["source"], status: SkillSummary["status"]): string {
  if (source === "built-in") return "built in";
  if (source === "you") return "written by you";
  return status === "active"
    ? "suggested by your AI, approved by you"
    : "suggested by your AI, waiting for the user's approval";
}

function skill(
  name: string,
  description: string,
  instructions: string,
  source: SkillSummary["source"],
  status: SkillSummary["status"],
  proposedBy: string | null = null,
): MockSkill {
  return {
    doc: {
      summary: {
        name,
        description,
        source,
        status,
        plainLabel: labelFor(source, status),
        proposedBy,
        updatedAt: source === "built-in" ? null : new Date().toISOString(),
      },
      instructions,
    },
  };
}

function createRound7Mock(empty = false): Round7MockState {
  const skills = BUILT_IN.map(([n, d, i]) => skill(n, d, i, "built-in", "active"));
  if (!empty) {
    skills.push(
      skill(
        "weekly-shop",
        "Plan the weekly food shop from the pantry note.",
        "Read the Pantry note section by section and list what has run out.",
        "you",
        "active",
      ),
      skill(
        "garden-diary",
        "Keep a short diary of what was planted and when.",
        "After the user mentions planting something, add a dated line to the Garden diary note.",
        "your-ai",
        "proposed",
        "Claude Desktop",
      ),
    );
  }
  return {
    capture: {
      folder: "Your notebook folder\\Inbox",
      isDefault: true,
      auto: true,
      lastReport: null,
    },
    skills,
  };
}

let r7 = createRound7Mock();

export function resetRound7Mock(empty = false): void {
  r7 = createRound7Mock(empty);
}

function normalizeName(raw: string): string {
  const name = raw
    .trim()
    .toLowerCase()
    .replace(/[\s_]+/g, "-")
    .replace(/-+/g, "-")
    .replace(/^-|-$/g, "");
  if (!name || name.length > 64 || !/^[a-z0-9-]+$/.test(name)) {
    throw new Error("A skill name can only use letters, numbers and dashes, like weekly-shop.");
  }
  return name;
}

function emptyReport(folder: string): CaptureReport {
  return {
    folder,
    newNotes: 0,
    newVersions: 0,
    unchanged: 0,
    skipped: 0,
    skippedFiles: [],
    filed: [],
    markedHasSecrets: [],
    finishedAt: new Date().toISOString(),
  };
}

/** A rough browser stand-in for the app's secret scanner (the real one runs in Rust). */
function roughSecretCount(text: string): number {
  const patterns = [
    /\bsk-[A-Za-z0-9_-]{20,}/g,
    /\bAKIA[A-Z0-9]{16}\b/g,
    /\bgh[pousr]_[A-Za-z0-9]{20,}/g,
    /-----BEGIN [A-Z ]*PRIVATE KEY-----/g,
    /\b(password|passcode|pin|api key|token|secret)\s*[:=]\s*\S+/gi,
  ];
  return patterns.reduce((n, p) => n + (text.match(p)?.length ?? 0), 0);
}

export const round7Api = {
  // --- Capture inbox ---
  async getCaptureSettings(): Promise<CaptureSettings> {
    if (isTauri()) return invoke<CaptureSettings>("capture_get_settings");
    return structuredClone(r7.capture);
  },

  async pickCaptureFolder(): Promise<CaptureSettings | null> {
    if (isTauri()) return invoke<CaptureSettings | null>("capture_pick_folder_dialog");
    r7.capture.folder = "C:\\Users\\you\\Google Drive\\Stash inbox";
    r7.capture.isDefault = false;
    return structuredClone(r7.capture);
  },

  async useDefaultCaptureFolder(): Promise<CaptureSettings> {
    if (isTauri()) return invoke<CaptureSettings>("capture_use_default_folder");
    r7.capture.folder = "Your notebook folder\\Inbox";
    r7.capture.isDefault = true;
    return structuredClone(r7.capture);
  },

  async setCaptureAuto(on: boolean): Promise<CaptureSettings> {
    if (isTauri()) return invoke<CaptureSettings>("capture_set_auto", { on });
    r7.capture.auto = on;
    return structuredClone(r7.capture);
  },

  async fileCaptureNow(): Promise<CaptureReport> {
    if (isTauri()) return invoke<CaptureReport>("capture_file_now");
    const report = emptyReport(r7.capture.folder);
    r7.capture.lastReport = report;
    return structuredClone(report);
  },

  async fileCaptureIfDue(): Promise<CaptureReport | null> {
    if (isTauri()) return invoke<CaptureReport | null>("capture_file_if_due");
    return null;
  },

  async openCaptureFolder(): Promise<void> {
    if (isTauri()) {
      await invoke("capture_open_folder");
    }
  },

  // --- Skills ---
  async listSkills(): Promise<SkillSummary[]> {
    if (isTauri()) return invoke<SkillSummary[]>("skills_list");
    return r7.skills.map((s) => structuredClone(s.doc.summary));
  },

  async getSkill(name: string): Promise<SkillDocument> {
    if (isTauri()) return invoke<SkillDocument>("skills_get", { name });
    const hit = r7.skills.find((s) => s.doc.summary.name === name);
    if (!hit) throw new Error(`There's no skill called '${name}'.`);
    return structuredClone(hit.doc);
  },

  async saveSkill(name: string, description: string, instructions: string): Promise<SkillDocument> {
    if (isTauri()) return invoke<SkillDocument>("skills_save", { name, description, instructions });
    const clean = normalizeName(name);
    if (BUILT_IN.some(([n]) => n === clean)) {
      throw new Error(`'${clean}' is a built-in skill. Please pick a different name.`);
    }
    if (!description.trim() || !instructions.trim()) {
      throw new Error("A skill needs a one-line description and some instructions.");
    }
    const next = skill(clean, description.trim().replace(/\s+/g, " "), instructions.trim(), "you", "active");
    const idx = r7.skills.findIndex((s) => s.doc.summary.name === clean);
    if (idx >= 0) r7.skills[idx] = next;
    else r7.skills.push(next);
    return structuredClone(next.doc);
  },

  async approveSkill(name: string): Promise<SkillDocument> {
    if (isTauri()) return invoke<SkillDocument>("skills_approve", { name });
    const hit = r7.skills.find((s) => s.doc.summary.name === name);
    if (!hit) throw new Error(`There's no skill called '${name}'.`);
    hit.doc.summary.status = "active";
    hit.doc.summary.plainLabel = labelFor(hit.doc.summary.source, "active");
    return structuredClone(hit.doc);
  },

  async deleteSkill(name: string): Promise<void> {
    if (isTauri()) {
      await invoke("skills_delete", { name });
      return;
    }
    if (BUILT_IN.some(([n]) => n === name)) throw new Error("Built-in skills can't be removed.");
    r7.skills = r7.skills.filter((s) => s.doc.summary.name !== name);
  },

  async exportSkillsPack(): Promise<string[] | null> {
    if (isTauri()) return invoke<string[] | null>("skills_export_dialog");
    return r7.skills
      .filter((s) => s.doc.summary.status === "active")
      .map((s) => `Chosen folder\\${s.doc.summary.name}\\SKILL.md`);
  },

  // --- Privacy ---
  async countSecretsInText(text: string): Promise<number> {
    if (isTauri()) return invoke<number>("count_secrets_in_text", { text });
    return roughSecretCount(text);
  },
};
