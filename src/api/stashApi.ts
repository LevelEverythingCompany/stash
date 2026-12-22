import { invoke } from "@tauri-apps/api/core";
import type {
  NotePrivacy,
  AiAppConnectionStatus,
  AiAppId,
  AppSettings,
  AskResult,
  ClaudeConnectionStatus,
  CrewHelper,
  FolderImportPreview,
  FolderImportProgress,
  ForgottenNoteSummary,
  HandoffNote,
  ImportCommitResult,
  ImportPreview,
  Memory,
  MemoryFilter,
  MistakeEntry,
  NoteDocument,
  NoteFilter,
  NoteSummary,
  NoteTaskItem,
  NoteTrust,
  NotebookHealth,
  PortableImportMode,
  PortableImportResult,
  PortableNotebookPreview,
  ProjectDetail,
  ProjectSummary,
  ProposedMemory,
  SearchMode,
  TextSize,
  TodaySummary,
} from "../types";
import { resetRound7Mock, round7Api } from "./round7Api";
import { resetTeamMock, teamApi } from "./teamApi";

export function sanitizePlainError(raw: unknown): string {
  const msg = raw instanceof Error ? raw.message : String(raw ?? "");
  const lower = msg.toLowerCase();
  if (
    lower.includes("c:\\") ||
    lower.includes("/users/") ||
    lower.includes("/home/") ||
    lower.includes("sqlite_") ||
    lower.includes("os error ") ||
    lower.includes("error code")
  ) {
    if (lower.includes("locked") || lower.includes("busy") || lower.includes("another process")) {
      return "Your notebook is busy right now because another program is using it. Please wait a moment and try again.";
    }
    if (lower.includes("space") || lower.includes("disk full")) {
      return "Your computer is out of storage space, so Stash could not save that change. Free up a little space and try again.";
    }
    if (lower.includes("corrupt") || lower.includes("not a database") || lower.includes("malformed")) {
      return "Your notebook file looks damaged. You can restore your notes from Pip's automatic daily backup.";
    }
    return "Stash ran into a hiccup reading or saving your notebook. Please try again in a moment.";
  }
  return msg || "Something went wrong. Please try again.";
}

export function isTauriRuntime(): boolean {
  return typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;
}

// --- Lightweight in-memory fallback for browser preview & Vitest UI tests ---
interface MockNoteRecord {
  doc: NoteDocument;
}

interface MockState {
  memories: Memory[];
  notes: MockNoteRecord[];
  forgottenNotes: ForgottenNoteSummary[];
  projectLastViewed: Record<string, string>;
  handoffs: HandoffNote[];
  mistakes: MistakeEntry[];
  settings: AppSettings;
  savedToday: number;
  savedAllTime: number;
  claudeConnected: boolean;
  claudeInstalled: boolean;
  lmStudioConnected: boolean;
  lmStudioInstalled: boolean;
  cursorConnected: boolean;
  cursorInstalled: boolean;
  aiHelperReady: boolean;
  health: NotebookHealth;
}

function buildMockNoteDoc(params: {
  path: string;
  title: string;
  body: string;
  project?: string | null;
  tags?: string[];
  source?: "you" | "your AI" | "imported";
  trust?: NoteTrust;
  createdAt?: string;
  updatedAt?: string;
  replacedBy?: string | null;
  goal?: string | null;
  status?: string | null;
  nextStep?: string | null;
  privacy?: NotePrivacy;
}): NoteDocument {
  const nowIso = new Date().toISOString();
  const cleanPath = params.path.replace(/\\/g, "/").replace(/^\/+/, "");
  const parts = cleanPath.split("/");
  const folder = parts.length > 1 ? parts.slice(0, -1).join("/") : "";
  const inferredProj =
    parts.length >= 3 && parts[0].toLowerCase() === "projects" ? parts[1] : null;
  const project = params.project ?? inferredProj;
  const source = params.source ?? "you";
  const trust = params.trust ?? (source === "you" ? "verified" : "unconfirmed");
  const effectiveTrustLabel = trust === "verified" ? "green" : "yellow";
  const plainLabel =
    trust === "verified"
      ? "I know this"
      : trust === "draft"
        ? "I think this (draft)"
        : "I think this (needs a check)";
  const sourceLabel =
    source === "you" ? "Written by you" : source === "your AI" ? "Written by your AI" : "Imported";

  const openTasks: NoteTaskItem[] = [];
  let curSection = "Overview";
  const sections: { heading: string; wordCount: number }[] = [];
  let curWords = 0;

  for (const [idx, line] of params.body.split(/\r?\n/).entries()) {
    const trimmed = line.trim();
    const hMatch = trimmed.match(/^(#{1,4})\s+(.+)$/);
    if (hMatch) {
      if (curWords > 0) {
        sections.push({ heading: curSection, wordCount: curWords });
      }
      curSection = hMatch[2].trim();
      curWords = 0;
      continue;
    }
    const taskMatch = trimmed.match(/^[-*+]\s+\[\s\]\s+(.+)$/);
    if (taskMatch) {
      openTasks.push({
        text: taskMatch[1].trim(),
        done: false,
        section: curSection,
        lineNumber: idx + 1,
      });
    }
    const words = trimmed ? trimmed.split(/\s+/).length : 0;
    curWords += words;
  }
  if (curWords > 0 || sections.length === 0) {
    sections.push({ heading: curSection, wordCount: Math.max(1, curWords) });
  }
  const totalWords = params.body.trim() ? params.body.trim().split(/\s+/).length : 0;
  const createdAt = params.createdAt ?? nowIso;
  const updatedAt = params.updatedAt ?? nowIso;
  const isReplaced = Boolean(params.replacedBy && params.replacedBy.trim());

  return {
    summary: {
      path: cleanPath,
      folder,
      title: params.title,
      project,
      tags: params.tags ?? [],
      source,
      sourceLabel,
      trust,
      effectiveTrustLabel,
      plainLabel,
      agedToYellow: false,
      verifiedAt: trust === "verified" ? updatedAt.slice(0, 10) : null,
      createdAt,
      updatedAt,
      ageText: "Just now",
      replacedBy: params.replacedBy ?? null,
      isReplaced,
      wordCount: totalWords,
      openTaskCount: openTasks.length,
      hasPendingProposal: false,
      privacy: params.privacy ?? "normal",
    },
    body: params.body,
    rawMarkdown: params.body,
    sections,
    openTasks,
    outgoingLinks: [],
    goal: params.goal ?? null,
    status: params.status ?? null,
    nextStep: params.nextStep ?? null,
    pendingProposal: null,
  };
}

function createInitialMockState(): MockState {
  const nowIso = new Date().toISOString();
  const oldBudgetId = "demo-old-budget";
  const newBudgetId = "demo-new-budget";
  return {
    memories: [
      {
        id: "demo-1",
        text: "Maya is planting heirloom cherry tomatoes, sweet basil, and sugar snap peas in two raised cedar beds this spring.",
        source: "You told me directly",
        createdAt: nowIso,
        updatedAt: nowIso,
        confirmedAt: nowIso,
        storedLabel: "green",
        effectiveLabel: "green",
        plainLabel: "I know this",
        agedToYellow: false,
        ageText: "2 hours ago",
        replacesId: null,
        replacedById: null,
        isReplaced: false,
      },
      {
        id: newBudgetId,
        text: "Spring garden seed and soil budget is $120 total so there is room for compost and a drip hose.",
        source: "You updated this directly",
        createdAt: nowIso,
        updatedAt: nowIso,
        confirmedAt: nowIso,
        storedLabel: "green",
        effectiveLabel: "green",
        plainLabel: "I know this",
        agedToYellow: false,
        ageText: "1 hour ago",
        replacesId: oldBudgetId,
        replacedById: null,
        isReplaced: false,
      },
      {
        id: oldBudgetId,
        text: "Spring garden seed and soil budget is $75 total.",
        source: "Early winter brainstorm",
        createdAt: nowIso,
        updatedAt: nowIso,
        confirmedAt: nowIso,
        storedLabel: "green",
        effectiveLabel: "green",
        plainLabel: "I know this",
        agedToYellow: false,
        ageText: "40 days ago",
        replacesId: null,
        replacedById: newBudgetId,
        isReplaced: true,
      },
      {
        id: "demo-yellow-1",
        text: "Maya was thinking about borrowing a cold frame from her neighbor Sam to start lettuce early.",
        source: "Autumn chat (needs a quick check)",
        createdAt: nowIso,
        updatedAt: nowIso,
        confirmedAt: nowIso,
        storedLabel: "yellow",
        effectiveLabel: "yellow",
        plainLabel: "I think this",
        agedToYellow: false,
        ageText: "24 days ago",
        replacesId: null,
        replacedById: null,
        isReplaced: false,
      },
    ],
    notes: [
      {
        doc: buildMockNoteDoc({
          path: "Projects/Spring Garden/Project.md",
          title: "Spring Garden Overview",
          project: "Spring Garden",
          tags: ["garden", "spring"],
          goal: "Build two cedar raised beds and harvest early cherry tomatoes and snap peas.",
          status: "active",
          nextStep: "Pick up drip irrigation timer and organic compost bags on Saturday.",
          body: "## Plan\n\nTwo south-facing cedar beds along the sunny fence.\n\n## Tasks\n\n- [ ] Order brass tap splitter for drip hose\n- [ ] Sow basil indoors on the kitchen windowsill\n",
        }),
      },
      {
        doc: buildMockNoteDoc({
          path: "Projects/Spring Garden/Soil Mix Guide.md",
          title: "Soil Mix Guide",
          project: "Spring Garden",
          tags: ["soil", "compost"],
          body: "## Raised Bed Blend\n\nMix 60 percent screened topsoil with 30 percent garden compost and 10 percent leaf mould.\n",
        }),
      },
    ],
    forgottenNotes: [],
    projectLastViewed: {},
    handoffs: [
      {
        id: "demo-handoff-1",
        fromHelper: "Planner",
        toHelper: "Researcher",
        topic: "Spring Garden Newsletter",
        summary:
          "Mapped out three short sections: raised-bed checklist, frost-date reminder, and a quick pea-shoot salad recipe.",
        nextStep: "Look up safe last-frost tips for raised cedar beds and double-check basil spacing.",
        createdAt: nowIso,
        ageText: "3 hours ago",
      },
      {
        id: "demo-handoff-2",
        fromHelper: "Researcher",
        toHelper: "Writer",
        topic: "Spring Garden Newsletter",
        summary:
          "Gathered frost-date notes and confirmed sweet basil grows well right beside cherry tomatoes with 12 inches of space.",
        nextStep: "Draft a warm 350-word newsletter using Maya's plain-English style.",
        createdAt: nowIso,
        ageText: "1 hour ago",
      },
    ],
    mistakes: [
      {
        id: "demo-mistake-1",
        topic: "Spring Garden Newsletter",
        helper: "Writer",
        whatHappened: "Used formal marketing phrases in an earlier draft.",
        whatToDoInstead: "Keep the tone warm, neighborly, and plain-English.",
        createdAt: nowIso,
        ageText: "2 days ago",
      },
    ],
    settings: {
      ageingDays: 90,
      searchMode: "hybrid",
      textSize: "normal",
      onboardingCompleted: true,
      dismissedTips: [],
      dataFolderLabel: "Saved privately on this computer (your personal app folder)",
      showMore: false,
    },
    savedToday: 312,
    savedAllTime: 312,
    claudeConnected: false,
    claudeInstalled: true,
    lmStudioConnected: false,
    lmStudioInstalled: true,
    cursorConnected: false,
    cursorInstalled: true,
    aiHelperReady: true,
    health: {
      healthy: true,
      problem: "healthy",
      title: "Your notebook is healthy",
      message: "Everything is safe and saved privately on your computer.",
      hasBackup: true,
      latestBackupLabel: "today",
    },
  };
}

let mockState: MockState = createInitialMockState();
let stagedMockPortableRaw: string | null = null;
let stagedMockPortableFilename = "Stash-Notebook-2026-12-15.stashbook";

export function stageMockPortableFileForTests(rawContent: string, filename?: string): void {
  stagedMockPortableRaw = rawContent;
  stagedMockPortableFilename = filename ?? "Stash-Notebook-2026-12-15.stashbook";
}

export function buildMockPortableBundleString(): string {
  const today = new Date().toISOString().slice(0, 10);
  return JSON.stringify(
    {
      format: "stash-portable-notebook-v1",
      appName: "Stash",
      exportedAt: new Date().toISOString(),
      exportedDateLabel: today,
      ageingDays: mockState.settings.ageingDays,
      searchMode: mockState.settings.searchMode,
      textSize: mockState.settings.textSize,
      memories: mockState.memories.map((m) => ({
        id: m.id,
        text: m.text,
        source: m.source,
        createdAt: m.createdAt,
        updatedAt: m.updatedAt,
        confirmedAt: m.confirmedAt,
        storedLabel: m.storedLabel,
        replacesId: m.replacesId,
        replacedById: m.replacedById,
        deletedAt: m.deletedAt ?? null,
      })),
      handoffNotes: mockState.handoffs.map((h) => ({
        id: h.id,
        fromHelper: h.fromHelper,
        toHelper: h.toHelper,
        topic: h.topic,
        summary: h.summary,
        nextStep: h.nextStep,
        createdAt: h.createdAt,
      })),
      mistakes: mockState.mistakes.map((mk) => ({
        id: mk.id,
        topic: mk.topic,
        helper: mk.helper,
        whatHappened: mk.whatHappened,
        whatToDoInstead: mk.whatToDoInstead,
        createdAt: mk.createdAt,
      })),
    },
    null,
    2,
  );
}

export function resetMockStateForTests(options?: {
  onboardingCompleted?: boolean;
  claudeInstalled?: boolean;
  aiHelperReady?: boolean;
  health?: NotebookHealth;
}): void {
  mockState = createInitialMockState();
  resetTeamMock();
  resetRound7Mock();
  stagedMockPortableRaw = null;
  stagedMockPortableFilename = "Stash-Notebook-2026-12-15.stashbook";
  if (options?.onboardingCompleted !== undefined) {
    mockState.settings.onboardingCompleted = options.onboardingCompleted;
  }
  if (options?.claudeInstalled !== undefined) {
    mockState.claudeInstalled = options.claudeInstalled;
  }
  if (options?.aiHelperReady !== undefined) {
    mockState.aiHelperReady = options.aiHelperReady;
  }
  if (options?.health !== undefined) {
    mockState.health = options.health;
  }
}

function normalizeMockMemoryKey(text: string): string {
  return text
    .replace(/[’‘‛`]/g, "'")
    .replace(/[“”]/g, '"')
    .replace(/[\u200B\uFEFF]/g, " ")
    .replace(/\s+/g, " ")
    .trim()
    .replace(/^[.!?,;:"']+|[.!?,;:"']+$/g, "")
    .trim()
    .toLowerCase();
}

function buildMockImportPreview(rawText: string, memories: Memory[]): ImportPreview {
  const noiseSet = new Set([
    "manage memories",
    "saved memories",
    "memories",
    "memory",
    "memory updated",
    "search memories",
    "delete",
    "delete all",
    "clear all",
    "close",
    "done",
    "cancel",
    "back",
    "personalization",
    "settings",
  ]);

  const cleanedLines: { line: string; hadMarker: boolean }[] = [];
  for (const rawLine of rawText.split(/\r?\n/)) {
    const trimmed = rawLine.trim();
    if (!trimmed) continue;
    if (/^[-*_=]{3,}$/.test(trimmed) || trimmed.startsWith("#")) continue;

    let s = trimmed;
    let hadMarker = false;
    while (true) {
      const before = s;
      s = s
        .replace(/^[-*]\s*\[[xX ]\]\s+/, "")
        .replace(/^\[[xX ]\]\s+/, "")
        .replace(/^[•◦▪▸►–—\-*+>]\s+/, "")
        .replace(/^[•◦▪]/, "")
        .replace(/^\([0-9a-zA-Z]{1,3}\)\s+/, "")
        .replace(/^[0-9]{1,4}[.)]\s+/, "")
        .trim();
      if (s !== before) hadMarker = true;
      else break;
    }

    s = s.replace(/(\tDelete|  Delete| \[Delete\])$/, "").trim();
    if (
      s.length >= 4 &&
      ((s.startsWith('"') && s.endsWith('"')) || (s.startsWith("“") && s.endsWith("”")))
    ) {
      s = s.slice(1, -1).trim();
    }
    s = s.replace(/\s+/g, " ");
    if (!s) continue;

    const lowerNoPunct = s.toLowerCase().replace(/[.,!?;:]+$/, "");
    if (noiseSet.has(lowerNoPunct)) continue;
    if (s.endsWith(":") && s.split(" ").length <= 3) continue;
    const words = s.toLowerCase().split(" ");
    if (
      words.length <= 4 &&
      ["updated", "saved", "added"].includes(words[0]) &&
      !s.toLowerCase().includes(" i ") &&
      !s.toLowerCase().includes("my ")
    ) {
      continue;
    }
    if (s.replace(/[^a-zA-Z0-9]/g, "").length < 2) continue;
    cleanedLines.push({ line: s, hadMarker });
  }

  const rawPieces: string[] = [];
  for (const { line } of cleanedLines) {
    const parts = line
      .split(/(?<!\b(?:Mr|Mrs|Ms|Mx|Dr|Prof|St|Ave|Rd|vs|etc))[.!?]\s+(?=[A-Z0-9])|;\s+/i)
      .map((p, idx, arr) => {
        const trimmed = p.trim().replace(/;$/, "").trim();
        if (!trimmed) return "";
        if (idx < arr.length - 1 && !/[.!?]$/.test(trimmed)) {
          return `${trimmed}.`;
        }
        return trimmed;
      })
      .filter(Boolean);
    if (parts.length >= 2 && parts.every((p) => p.split(" ").length >= 3)) {
      rawPieces.push(...parts);
      continue;
    }
    rawPieces.push(line);
  }

  const seenInPaste = new Set<string>();
  const uniquePieces: string[] = [];
  let duplicateInPasteCount = 0;
  for (const piece of rawPieces) {
    const key = normalizeMockMemoryKey(piece);
    if (!key) continue;
    if (seenInPaste.has(key)) {
      duplicateInPasteCount += 1;
      continue;
    }
    seenInPaste.add(key);
    uniquePieces.push(piece);
  }

  const existingByKey = new Map<string, string>();
  for (const mem of memories) {
    if (mem.isForgotten || mem.isReplaced) continue;
    const key = normalizeMockMemoryKey(mem.text);
    if (key && !existingByKey.has(key)) {
      existingByKey.set(key, mem.text);
    }
  }

  let alreadyInNotebookCount = 0;
  const proposals: ProposedMemory[] = uniquePieces.map((text, idx) => {
    const matching = existingByKey.get(normalizeMockMemoryKey(text)) ?? null;
    const alreadyExists = matching !== null;
    if (alreadyExists) alreadyInNotebookCount += 1;
    return {
      id: `import-${idx + 1}`,
      text,
      alreadyExists,
      matchingExistingText: matching,
      defaultKeep: !alreadyExists,
    };
  });

  return {
    proposals,
    duplicateInPasteCount,
    alreadyInNotebookCount,
  };
}

function buildMockToday(): TodaySummary {
  const live = mockState.memories.filter((m) => !m.isForgotten);
  const active = live.filter((m) => !m.isReplaced);
  const unsure = active.filter((m) => m.effectiveLabel === "yellow");
  const green = active.filter((m) => m.effectiveLabel === "green");
  const replaced = live.filter((m) => m.isReplaced);
  return {
    rememberedToday: green.slice(0, 3),
    unsureMemories: unsure,
    replacedMemories: replaced,
    totalActiveMemories: active.length,
    totalGreenMemories: green.length,
    totalYellowMemories: unsure.length,
    savedWordsToday: mockState.savedToday,
    savedWordsAllTime: mockState.savedAllTime,
    ageingDays: mockState.settings.ageingDays,
  };
}

export const stashApi = {
  async getNotebookHealth(): Promise<NotebookHealth> {
    if (isTauriRuntime()) {
      return invoke<NotebookHealth>("get_notebook_health");
    }
    return { ...mockState.health };
  },

  async restoreNotebookBackup(): Promise<NotebookHealth> {
    if (isTauriRuntime()) {
      return invoke<NotebookHealth>("restore_notebook_backup");
    }
    mockState.health = {
      healthy: true,
      problem: "healthy",
      title: "Your notebook is healthy",
      message: "Restored cleanly from your automatic daily backup.",
      hasBackup: true,
      latestBackupLabel: "today",
    };
    return { ...mockState.health };
  },

  async startFreshNotebook(): Promise<NotebookHealth> {
    if (isTauriRuntime()) {
      return invoke<NotebookHealth>("start_fresh_notebook");
    }
    mockState = createInitialMockState();
    mockState.memories = [];
    return { ...mockState.health };
  },

  async retryOpenNotebook(): Promise<NotebookHealth> {
    if (isTauriRuntime()) {
      return invoke<NotebookHealth>("retry_open_notebook");
    }
    return { ...mockState.health };
  },

  async createDailyBackupNow(): Promise<NotebookHealth> {
    if (isTauriRuntime()) {
      return invoke<NotebookHealth>("create_daily_backup_now");
    }
    mockState.health = {
      ...mockState.health,
      hasBackup: true,
      latestBackupLabel: "today",
    };
    return { ...mockState.health };
  },

  async getTodaySummary(): Promise<TodaySummary> {
    if (isTauriRuntime()) {
      return invoke<TodaySummary>("get_today_summary");
    }
    return buildMockToday();
  },

  async listMemories(filter: MemoryFilter, query?: string): Promise<Memory[]> {
    if (isTauriRuntime()) {
      return invoke<Memory[]>("list_memories", { filter, query: query || null });
    }
    const q = (query ?? "").trim().toLowerCase();
    return mockState.memories
      .filter((m) => {
        if (filter === "forgotten") return Boolean(m.isForgotten);
        if (m.isForgotten) return false;
        if (filter === "active") return !m.isReplaced;
        if (filter === "green") return !m.isReplaced && m.effectiveLabel === "green";
        if (filter === "yellow") return !m.isReplaced && m.effectiveLabel === "yellow";
        if (filter === "replaced") return m.isReplaced;
        return true;
      })
      .filter((m) => (!q ? true : m.text.toLowerCase().includes(q) || m.source.toLowerCase().includes(q)));
  },

  async rememberMemory(text: string, source: string, replacesId?: string | null): Promise<Memory> {
    if (isTauriRuntime()) {
      return invoke<Memory>("remember_memory", { text, source, replacesId: replacesId ?? null });
    }
    const nowIso = new Date().toISOString();
    const mem: Memory = {
      id: `mem-${Date.now()}-${Math.random().toString(36).slice(2, 6)}`,
      text: text.trim(),
      source: source.trim() || "You told me directly",
      createdAt: nowIso,
      updatedAt: nowIso,
      confirmedAt: nowIso,
      storedLabel: "green",
      effectiveLabel: "green",
      plainLabel: "I know this",
      agedToYellow: false,
      ageText: "Just now",
      replacesId: replacesId ?? null,
      replacedById: null,
      isReplaced: false,
    };
    if (replacesId) {
      mockState.memories = mockState.memories.map((m) =>
        m.id === replacesId ? { ...m, replacedById: mem.id, isReplaced: true } : m,
      );
    }
    mockState.memories = [mem, ...mockState.memories];
    return mem;
  },

  async confirmMemory(id: string): Promise<Memory> {
    if (isTauriRuntime()) {
      return invoke<Memory>("confirm_memory", { id });
    }
    const nowIso = new Date().toISOString();
    let updated: Memory | undefined;
    mockState.memories = mockState.memories.map((m) => {
      if (m.id !== id) return m;
      updated = {
        ...m,
        storedLabel: "green",
        effectiveLabel: "green",
        plainLabel: "I know this",
        agedToYellow: false,
        confirmedAt: nowIso,
        updatedAt: nowIso,
        ageText: "Just now",
      };
      return updated;
    });
    if (!updated) throw new Error("Memory not found");
    return updated;
  },

  async correctMemory(id: string, newText: string, source?: string): Promise<Memory> {
    if (isTauriRuntime()) {
      return invoke<Memory>("correct_memory", { id, newText, source: source ?? null });
    }
    return this.rememberMemory(newText, source || "You updated this directly", id);
  },

  async forgetMemory(id: string): Promise<boolean> {
    if (isTauriRuntime()) {
      return invoke<boolean>("forget_memory", { id });
    }
    let changed = false;
    const nowIso = new Date().toISOString();
    mockState.memories = mockState.memories.map((m) => {
      if (m.id !== id || m.isForgotten) return m;
      changed = true;
      return {
        ...m,
        deletedAt: nowIso,
        isForgotten: true,
        forgottenDaysLeft: 30,
        updatedAt: nowIso,
        ageText: "Just now",
      };
    });
    return changed;
  },

  async restoreMemory(id: string): Promise<Memory> {
    if (isTauriRuntime()) {
      return invoke<Memory>("restore_memory", { id });
    }
    let restored: Memory | undefined;
    const nowIso = new Date().toISOString();
    mockState.memories = mockState.memories.map((m) => {
      if (m.id !== id || !m.isForgotten) return m;
      restored = {
        ...m,
        deletedAt: null,
        isForgotten: false,
        forgottenDaysLeft: null,
        updatedAt: nowIso,
        ageText: "Just now",
      };
      return restored;
    });
    if (!restored) throw new Error("Forgotten memory not found");
    return restored;
  },

  async previewImportMemories(rawText: string): Promise<ImportPreview> {
    if (isTauriRuntime()) {
      return invoke<ImportPreview>("preview_import_memories", { rawText });
    }
    return buildMockImportPreview(rawText, mockState.memories);
  },

  async saveImportedMemories(approvedTexts: string[]): Promise<ImportCommitResult> {
    if (isTauriRuntime()) {
      return invoke<ImportCommitResult>("save_imported_memories", { approvedTexts });
    }
    const activeKeys = new Set(
      mockState.memories
        .filter((m) => !m.isForgotten && !m.isReplaced)
        .map((m) => normalizeMockMemoryKey(m.text))
        .filter(Boolean),
    );
    const nowIso = new Date().toISOString();
    const saved: Memory[] = [];
    let skippedDuplicates = 0;

    for (const raw of approvedTexts) {
      const trimmed = raw.trim();
      if (!trimmed) continue;
      const key = normalizeMockMemoryKey(trimmed);
      if (!key || activeKeys.has(key)) {
        skippedDuplicates += 1;
        continue;
      }
      activeKeys.add(key);
      const mem: Memory = {
        id: `imp-${Date.now()}-${Math.random().toString(36).slice(2, 6)}`,
        text: trimmed,
        source: "Imported",
        createdAt: nowIso,
        updatedAt: nowIso,
        confirmedAt: nowIso,
        storedLabel: "yellow",
        effectiveLabel: "yellow",
        plainLabel: "I think this",
        agedToYellow: false,
        ageText: "Just now",
        replacesId: null,
        replacedById: null,
        isReplaced: false,
      };
      saved.push(mem);
    }
    if (saved.length > 0) {
      mockState.memories = [...saved, ...mockState.memories];
    }
    return { saved, skippedDuplicates };
  },

  async askLibrarian(question: string): Promise<AskResult> {
    if (isTauriRuntime()) {
      return invoke<AskResult>("ask_librarian", { question });
    }
    const terms = question
      .toLowerCase()
      .split(/\W+/)
      .filter((w) => w.length > 2);
    const active = mockState.memories.filter((m) => !m.isReplaced && !m.isForgotten);
    const matches = active
      .filter((m) => terms.some((t) => m.text.toLowerCase().includes(t)))
      .slice(0, 6);
    const searchedWords = active.reduce((acc, m) => acc + m.text.split(/\s+/).length, 0);
    const returnedWords = matches.reduce((acc, m) => acc + m.text.split(/\s+/).length, 0);
    // A miss saves nothing: the AI still has to ask the user.
    const savedWords = matches.length === 0 ? 0 : Math.max(0, searchedWords - returnedWords);
    mockState.savedToday += savedWords;
    mockState.savedAllTime += savedWords;

    return {
      question,
      passages: matches.map((m) => ({
        memoryId: m.id,
        quote: m.text,
        trustLabel: m.effectiveLabel,
        plainLabel: m.plainLabel,
        source: m.source,
        ageText: m.ageText,
        createdAt: m.createdAt,
        confirmedAt: m.confirmedAt,
        relevance: 0.9,
      })),
      notFound:
        matches.length === 0
          ? {
              trustLabel: "grey",
              plainLabel: "I don't know this yet",
              missingTopics: terms,
              message: "I don't know this yet — nothing in your notebook matches that question.",
            }
          : null,
      disagreements: [],
      warnings: [],
      confidence: matches.length > 0 ? "high" : "low",
      savings: {
        returnedWords,
        searchedWords,
        savedWords,
        savedWordsToday: mockState.savedToday,
        savedWordsAllTime: mockState.savedAllTime,
      },
      searchMode: mockState.settings.searchMode,
      suggestedAiLine:
        matches.length > 0
          ? "I checked your notebook. Next time you can pick up right where we left off."
          : "I don't know that yet — tell me if you'd like me to remember it!",
    };
  },

  async getSettings(): Promise<AppSettings> {
    if (isTauriRuntime()) {
      return invoke<AppSettings>("get_settings");
    }
    return { ...mockState.settings };
  },

  async updateAgeingDays(days: number): Promise<AppSettings> {
    if (isTauriRuntime()) {
      return invoke<AppSettings>("update_ageing_days", { days });
    }
    mockState.settings = { ...mockState.settings, ageingDays: days };
    return { ...mockState.settings };
  },

  async updateSearchMode(mode: SearchMode): Promise<AppSettings> {
    if (isTauriRuntime()) {
      return invoke<AppSettings>("update_search_mode", { mode });
    }
    mockState.settings = { ...mockState.settings, searchMode: mode };
    return { ...mockState.settings };
  },

  async updateTextSize(textSize: TextSize): Promise<AppSettings> {
    if (isTauriRuntime()) {
      return invoke<AppSettings>("update_text_size", { textSize });
    }
    mockState.settings = { ...mockState.settings, textSize };
    return { ...mockState.settings };
  },

  async completeOnboarding(loadDemo: boolean): Promise<AppSettings> {
    if (isTauriRuntime()) {
      return invoke<AppSettings>("complete_onboarding", { loadDemo });
    }
    mockState.settings = { ...mockState.settings, onboardingCompleted: true };
    return { ...mockState.settings };
  },

  async dismissTip(tipId: string): Promise<AppSettings> {
    if (isTauriRuntime()) {
      return invoke<AppSettings>("dismiss_tip", { tipId });
    }
    if (!mockState.settings.dismissedTips.includes(tipId)) {
      mockState.settings = {
        ...mockState.settings,
        dismissedTips: [...mockState.settings.dismissedTips, tipId],
      };
    }
    return { ...mockState.settings };
  },

  async loadDemoNotebook(): Promise<TodaySummary> {
    if (isTauriRuntime()) {
      return invoke<TodaySummary>("load_demo_notebook");
    }
    mockState = createInitialMockState();
    return buildMockToday();
  },

  async exportNotebook(): Promise<boolean> {
    if (isTauriRuntime()) {
      return invoke<boolean>("export_notebook_dialog");
    }
    const content = `# My Stash Notebook\n\n${mockState.memories
      .map((m) => `- [${m.plainLabel}] ${m.text}`)
      .join("\n")}`;
    const blob = new Blob([content], { type: "text/markdown;charset=utf-8" });
    const url = URL.createObjectURL(blob);
    const a = document.createElement("a");
    a.href = url;
    a.download = "my-stash-notebook.md";
    a.click();
    URL.revokeObjectURL(url);
    return true;
  },

  async savePortableNotebook(): Promise<string | null> {
    if (isTauriRuntime()) {
      return invoke<string | null>("save_portable_notebook_dialog");
    }
    const today = new Date().toISOString().slice(0, 10);
    const filename = `Stash-Notebook-${today}.stashbook`;
    stagedMockPortableRaw = buildMockPortableBundleString();
    stagedMockPortableFilename = filename;
    return filename;
  },

  async pickPortableNotebook(): Promise<PortableNotebookPreview | null> {
    if (isTauriRuntime()) {
      return invoke<PortableNotebookPreview | null>("pick_portable_notebook_dialog");
    }
    const raw = stagedMockPortableRaw;
    if (raw === null) {
      return null;
    }
    if (raw.length === 0) {
      throw new Error(
        "That file is empty. Please choose a saved notebook file from your other computer.",
      );
    }
    if (raw.length > 50 * 1024 * 1024) {
      throw new Error(
        "That file is too large to open safely. Please choose a notebook file saved by this app.",
      );
    }
    let parsed: Record<string, unknown>;
    try {
      parsed = JSON.parse(raw) as Record<string, unknown>;
    } catch {
      throw new Error(
        "That notebook file looks damaged and could not be read. Please save a fresh copy on your other computer and try again.",
      );
    }
    if (!parsed || typeof parsed !== "object" || Array.isArray(parsed)) {
      throw new Error(
        "That file was created by another program and is not a notebook from this app.",
      );
    }
    if (parsed.format !== "stash-portable-notebook-v1") {
      throw new Error(
        "That file was created by another program and is not a notebook from this app.",
      );
    }
    if (!Array.isArray(parsed.memories) || !Array.isArray(parsed.handoffNotes) || !Array.isArray(parsed.mistakes)) {
      throw new Error(
        "That notebook file is missing required details and looks damaged, so your current notebook was left untouched.",
      );
    }
    const mems = parsed.memories as Array<{
      updatedAt?: string;
      deletedAt?: string | null;
      replacedById?: string | null;
    }>;
    let activeMemoryCount = 0;
    let replacedHistoryCount = 0;
    let forgottenBinCount = 0;
    const dates: string[] = [];
    for (const m of mems) {
      if (m.deletedAt) forgottenBinCount += 1;
      else if (m.replacedById) replacedHistoryCount += 1;
      else activeMemoryCount += 1;
      if (typeof m.updatedAt === "string" && m.updatedAt.length >= 10) {
        dates.push(m.updatedAt.slice(0, 10));
      }
    }
    dates.sort();
    const handoffCount = parsed.handoffNotes.length;
    const mistakeCount = parsed.mistakes.length;
    return {
      fileLabel: stagedMockPortableFilename,
      exportedDateLabel:
        typeof parsed.exportedDateLabel === "string" ? parsed.exportedDateLabel : "recent",
      oldestNoteDate: dates[0] ?? null,
      newestNoteDate: dates[dates.length - 1] ?? null,
      activeMemoryCount,
      replacedHistoryCount,
      forgottenBinCount,
      handoffCount,
      mistakeCount,
      crewNoteCount: handoffCount + mistakeCount,
      totalMemoryCount: mems.length,
    };
  },

  async applyPortableNotebook(mode: PortableImportMode): Promise<PortableImportResult> {
    if (isTauriRuntime()) {
      return invoke<PortableImportResult>("apply_portable_notebook", { mode });
    }
    if (!stagedMockPortableRaw) {
      throw new Error("Please choose a notebook file first before adding or replacing.");
    }
    const parsed = JSON.parse(stagedMockPortableRaw) as {
      ageingDays: number;
      memories: Array<{
        id: string;
        text: string;
        source: string;
        createdAt: string;
        updatedAt: string;
        confirmedAt: string;
        storedLabel: "green" | "yellow";
        replacesId: string | null;
        replacedById: string | null;
        deletedAt: string | null;
      }>;
      handoffNotes: Array<{
        id: string;
        fromHelper: string;
        toHelper: string;
        topic: string;
        summary: string;
        nextStep: string;
        createdAt: string;
      }>;
      mistakes: Array<{
        id: string;
        topic: string;
        helper: string;
        whatHappened: string;
        whatToDoInstead: string;
        createdAt: string;
      }>;
    };
    stagedMockPortableRaw = null;

    const toMockMemory = (m: (typeof parsed.memories)[number]): Memory => ({
      id: m.id,
      text: m.text,
      source: m.source,
      createdAt: m.createdAt,
      updatedAt: m.updatedAt,
      confirmedAt: m.confirmedAt,
      storedLabel: m.storedLabel,
      effectiveLabel: m.storedLabel,
      plainLabel: m.storedLabel === "green" ? "I know this" : "I think this",
      agedToYellow: false,
      ageText: "Imported",
      replacesId: m.replacesId,
      replacedById: m.replacedById,
      isReplaced: Boolean(m.replacedById),
      deletedAt: m.deletedAt,
      isForgotten: Boolean(m.deletedAt),
      forgottenDaysLeft: m.deletedAt ? 30 : null,
    });

    if (mode === "replace") {
      mockState.health = {
        ...mockState.health,
        hasBackup: true,
        latestBackupLabel: "today",
      };
      mockState.memories = parsed.memories.map(toMockMemory);
      mockState.handoffs = parsed.handoffNotes.map((h) => ({ ...h, ageText: "Imported" }));
      mockState.mistakes = parsed.mistakes.map((mk) => ({ ...mk, ageText: "Imported" }));
      return {
        mode: "replace",
        addedMemories: parsed.memories.length,
        skippedDuplicates: 0,
        keptNewerCorrections: 0,
        addedCrewNotes: parsed.handoffNotes.length + parsed.mistakes.length,
        backupCreated: true,
      };
    }

    let addedMemories = 0;
    let skippedDuplicates = 0;
    let keptNewerCorrections = 0;
    const activeKeys = new Set(
      mockState.memories
        .filter((m) => !m.isForgotten && !m.isReplaced)
        .map((m) => normalizeMockMemoryKey(m.text)),
    );
    const existingIds = new Set(mockState.memories.map((m) => m.id));

    for (const inc of parsed.memories) {
      if (existingIds.has(inc.id)) {
        skippedDuplicates += 1;
        continue;
      }
      const isActive = !inc.deletedAt && !inc.replacedById;
      if (isActive && inc.replacesId) {
        const targetIdx = mockState.memories.findIndex(
          (m) => m.id === inc.replacesId && !m.isForgotten && !m.isReplaced,
        );
        if (targetIdx >= 0) {
          const localHead = mockState.memories[targetIdx];
          if (inc.updatedAt > localHead.updatedAt) {
            mockState.memories[targetIdx] = {
              ...localHead,
              replacedById: inc.id,
              isReplaced: true,
            };
            activeKeys.delete(normalizeMockMemoryKey(localHead.text));
            activeKeys.add(normalizeMockMemoryKey(inc.text));
            mockState.memories.unshift(toMockMemory(inc));
            existingIds.add(inc.id);
            addedMemories += 1;
            keptNewerCorrections += 1;
            continue;
          }
          keptNewerCorrections += 1;
          skippedDuplicates += 1;
          continue;
        }
      }
      if (isActive) {
        const key = normalizeMockMemoryKey(inc.text);
        if (!key || activeKeys.has(key)) {
          skippedDuplicates += 1;
          continue;
        }
        activeKeys.add(key);
      }
      mockState.memories.push(toMockMemory(inc));
      existingIds.add(inc.id);
      addedMemories += 1;
    }

    return {
      mode: "add",
      addedMemories,
      skippedDuplicates,
      keptNewerCorrections,
      addedCrewNotes: 0,
      backupCreated: false,
    };
  },

  async cancelPortableNotebook(): Promise<void> {
    if (isTauriRuntime()) {
      await invoke("cancel_portable_notebook");
      return;
    }
    stagedMockPortableRaw = null;
  },

  async openDataFolder(): Promise<void> {
    if (isTauriRuntime()) {
      await invoke("open_data_folder");
    }
  },

  async chooseDataFolder(): Promise<AppSettings | null> {
    if (isTauriRuntime()) {
      return invoke<AppSettings | null>("choose_data_folder_dialog");
    }
    mockState.settings = {
      ...mockState.settings,
      dataFolderLabel: "Saved privately in your chosen folder on this computer",
    };
    return { ...mockState.settings };
  },

  async resetDataFolder(): Promise<AppSettings> {
    if (isTauriRuntime()) {
      return invoke<AppSettings>("reset_data_folder");
    }
    mockState.settings = {
      ...mockState.settings,
      dataFolderLabel: "Saved privately on this computer (your personal app folder)",
    };
    return { ...mockState.settings };
  },

  async deleteEverything(): Promise<void> {
    if (isTauriRuntime()) {
      await invoke("delete_everything");
      return;
    }
    mockState.memories = [];
    mockState.handoffs = [];
    mockState.mistakes = [];
    resetTeamMock(true);
    resetRound7Mock(true);
    mockState.savedToday = 0;
    mockState.savedAllTime = 0;
  },

  async listHandoffNotes(): Promise<HandoffNote[]> {
    if (isTauriRuntime()) {
      return invoke<HandoffNote[]>("list_handoff_notes");
    }
    return [...mockState.handoffs];
  },

  async addHandoffNote(
    fromHelper: string,
    toHelper: string,
    topic: string,
    summary: string,
    nextStep: string,
  ): Promise<HandoffNote> {
    if (isTauriRuntime()) {
      return invoke<HandoffNote>("add_handoff_note", {
        fromHelper,
        toHelper,
        topic,
        summary,
        nextStep,
      });
    }
    const note: HandoffNote = {
      id: `h-${Date.now()}`,
      fromHelper,
      toHelper,
      topic,
      summary,
      nextStep,
      createdAt: new Date().toISOString(),
      ageText: "Just now",
    };
    mockState.handoffs = [note, ...mockState.handoffs];
    return note;
  },

  async deleteHandoffNote(id: string): Promise<boolean> {
    if (isTauriRuntime()) {
      return invoke<boolean>("delete_handoff_note", { id });
    }
    mockState.handoffs = mockState.handoffs.filter((h) => h.id !== id);
    return true;
  },

  async listMistakes(): Promise<MistakeEntry[]> {
    if (isTauriRuntime()) {
      return invoke<MistakeEntry[]>("list_mistakes");
    }
    return [...mockState.mistakes];
  },

  async logMistake(
    topic: string,
    helper: string,
    whatHappened: string,
    whatToDoInstead: string,
  ): Promise<MistakeEntry> {
    if (isTauriRuntime()) {
      return invoke<MistakeEntry>("log_mistake", {
        topic,
        helper,
        whatHappened,
        whatToDoInstead,
      });
    }
    const entry: MistakeEntry = {
      id: `m-${Date.now()}`,
      topic,
      helper,
      whatHappened,
      whatToDoInstead,
      createdAt: new Date().toISOString(),
      ageText: "Just now",
    };
    mockState.mistakes = [entry, ...mockState.mistakes];
    return entry;
  },

  async deleteMistake(id: string): Promise<boolean> {
    if (isTauriRuntime()) {
      return invoke<boolean>("delete_mistake", { id });
    }
    mockState.mistakes = mockState.mistakes.filter((m) => m.id !== id);
    return true;
  },

  async getClaudeStatus(): Promise<ClaudeConnectionStatus> {
    if (isTauriRuntime()) {
      return invoke<ClaudeConnectionStatus>("get_claude_status");
    }
    if (!mockState.claudeInstalled) {
      return {
        connected: false,
        claudeInstalled: false,
        backupCreated: false,
        statusMessage:
          "Claude Desktop does not appear to be installed on this computer yet. Install and open Claude Desktop once first, then click Connect to Claude.",
        aiHelperReady: mockState.aiHelperReady,
        aiHelperMessage: mockState.aiHelperReady
          ? "AI helper is ready on this computer."
          : "The AI connection could not start right now. Please reopen Stash and try again.",
      };
    }
    return {
      connected: mockState.claudeConnected,
      claudeInstalled: true,
      backupCreated: false,
      statusMessage: mockState.claudeConnected
        ? "Connected! Close and reopen Claude once if it was already running."
        : "Claude is ready to connect with one click.",
      aiHelperReady: mockState.aiHelperReady,
      aiHelperMessage: mockState.aiHelperReady
        ? "AI helper is ready on this computer."
        : "The AI connection could not start right now. Please reopen Stash and try again.",
    };
  },

  async connectClaude(): Promise<ClaudeConnectionStatus> {
    if (isTauriRuntime()) {
      return invoke<ClaudeConnectionStatus>("connect_claude");
    }
    if (!mockState.claudeInstalled) {
      throw new Error(
        "Claude Desktop does not appear to be installed on this computer yet. Install and open Claude Desktop once first, then click Connect to Claude.",
      );
    }
    if (!mockState.aiHelperReady) {
      throw new Error(
        "The AI connection could not start right now. Please reopen Stash (or reinstall if a file went missing) and try again.",
      );
    }
    mockState.claudeConnected = true;
    return {
      connected: true,
      claudeInstalled: true,
      backupCreated: true,
      statusMessage:
        "Connected! We saved a safety backup of your previous Claude settings first. Restart Claude once to start using your notebook.",
      aiHelperReady: true,
      aiHelperMessage: "AI helper is ready on this computer.",
    };
  },

  async disconnectClaude(): Promise<ClaudeConnectionStatus> {
    if (isTauriRuntime()) {
      return invoke<ClaudeConnectionStatus>("disconnect_claude");
    }
    mockState.claudeConnected = false;
    return {
      connected: false,
      claudeInstalled: true,
      backupCreated: true,
      statusMessage: "Disconnected from Claude. Your notebook memories are still safe here.",
    };
  },

  async listAiAppStatuses(): Promise<AiAppConnectionStatus[]> {
    if (isTauriRuntime()) {
      return invoke<AiAppConnectionStatus[]>("list_ai_app_statuses");
    }
    const helperMsg = mockState.aiHelperReady
      ? "AI helper is ready on this computer."
      : "The AI connection could not start right now. Please reopen Stash and try again.";

    const buildMockApp = (
      appId: AiAppId,
      appName: string,
      shortName: string,
      subtitle: string,
      connected: boolean,
      installed: boolean,
    ): AiAppConnectionStatus => ({
      appId,
      appName,
      shortName,
      subtitle,
      connected,
      installed,
      backupCreated: false,
      statusMessage: !installed
        ? `${appName} does not appear to be installed on this computer yet. Install and open ${appName} once first, then click Connect to ${shortName}.`
        : connected
          ? `Connected! Close and reopen ${shortName} once if it was already running.`
          : `${shortName} is ready to connect with one click.`,
      aiHelperReady: mockState.aiHelperReady,
      aiHelperMessage: helperMsg,
    });

    return [
      buildMockApp(
        "claude_desktop",
        "Claude Desktop",
        "Claude",
        "Connect with one click so Claude can read, remember, and check your notebook automatically.",
        mockState.claudeConnected,
        mockState.claudeInstalled,
      ),
      buildMockApp(
        "lm_studio",
        "LM Studio",
        "LM Studio",
        "Run private local AI models on your computer and let them read your notebook with one click.",
        mockState.lmStudioConnected,
        mockState.lmStudioInstalled,
      ),
      buildMockApp(
        "cursor",
        "Cursor",
        "Cursor",
        "Let Cursor's desktop AI assistant check your notebook notes and honesty labels with one click.",
        mockState.cursorConnected,
        mockState.cursorInstalled,
      ),
    ];
  },

  async connectAiApp(appId: AiAppId): Promise<AiAppConnectionStatus> {
    if (isTauriRuntime()) {
      return invoke<AiAppConnectionStatus>("connect_ai_app", { appId });
    }
    if (appId === "claude_desktop") {
      const s = await this.connectClaude();
      return {
        appId: "claude_desktop",
        appName: "Claude Desktop",
        shortName: "Claude",
        subtitle:
          "Connect with one click so Claude can read, remember, and check your notebook automatically.",
        connected: s.connected,
        installed: s.claudeInstalled,
        backupCreated: s.backupCreated,
        statusMessage: s.statusMessage,
        aiHelperReady: s.aiHelperReady,
        aiHelperMessage: s.aiHelperMessage,
      };
    }
    if (!mockState.aiHelperReady) {
      throw new Error(
        "The AI connection could not start right now. Please reopen Stash (or reinstall if a file went missing) and try again.",
      );
    }
    if (appId === "lm_studio") {
      mockState.lmStudioConnected = true;
      return {
        appId: "lm_studio",
        appName: "LM Studio",
        shortName: "LM Studio",
        subtitle:
          "Run private local AI models on your computer and let them read your notebook with one click.",
        connected: true,
        installed: true,
        backupCreated: true,
        statusMessage:
          "Connected! We saved a safety backup of your previous LM Studio settings first. Restart LM Studio once to start using your notebook.",
        aiHelperReady: true,
        aiHelperMessage: "AI helper is ready on this computer.",
      };
    }
    mockState.cursorConnected = true;
    return {
      appId: "cursor",
      appName: "Cursor",
      shortName: "Cursor",
      subtitle:
        "Let Cursor's desktop AI assistant check your notebook notes and honesty labels with one click.",
      connected: true,
      installed: true,
      backupCreated: true,
      statusMessage:
        "Connected! We saved a safety backup of your previous Cursor settings first. Restart Cursor once to start using your notebook.",
      aiHelperReady: true,
      aiHelperMessage: "AI helper is ready on this computer.",
    };
  },

  async disconnectAiApp(appId: AiAppId): Promise<AiAppConnectionStatus> {
    if (isTauriRuntime()) {
      return invoke<AiAppConnectionStatus>("disconnect_ai_app", { appId });
    }
    if (appId === "claude_desktop") {
      const s = await this.disconnectClaude();
      return {
        appId: "claude_desktop",
        appName: "Claude Desktop",
        shortName: "Claude",
        subtitle:
          "Connect with one click so Claude can read, remember, and check your notebook automatically.",
        connected: false,
        installed: s.claudeInstalled,
        backupCreated: true,
        statusMessage: s.statusMessage,
      };
    }
    if (appId === "lm_studio") {
      mockState.lmStudioConnected = false;
      return {
        appId: "lm_studio",
        appName: "LM Studio",
        shortName: "LM Studio",
        subtitle:
          "Run private local AI models on your computer and let them read your notebook with one click.",
        connected: false,
        installed: mockState.lmStudioInstalled,
        backupCreated: true,
        statusMessage: "Disconnected from LM Studio. Your notebook memories are still safe here.",
      };
    }
    mockState.cursorConnected = false;
    return {
      appId: "cursor",
      appName: "Cursor",
      shortName: "Cursor",
      subtitle:
        "Let Cursor's desktop AI assistant check your notebook notes and honesty labels with one click.",
      connected: false,
      installed: mockState.cursorInstalled,
      backupCreated: true,
      statusMessage: "Disconnected from Cursor. Your notebook memories are still safe here.",
    };
  },

  async buildManualAiSettings(targetApp: "vscode" | "claude_code"): Promise<string> {
    if (isTauriRuntime()) {
      return invoke<string>("build_manual_ai_settings", { targetApp });
    }
    if (targetApp === "vscode") {
      return JSON.stringify(
        {
          servers: {
            "stash-notebook": {
              type: "stdio",
              command: "stash-helper-program",
              args: [],
            },
          },
        },
        null,
        2,
      );
    }
    return 'claude helper add "stash-notebook"';
  },

  async getStarterCrew(): Promise<CrewHelper[]> {
    if (isTauriRuntime()) {
      return invoke<CrewHelper[]>("get_starter_crew");
    }
    return [
      {
        id: "planner",
        name: "Planner",
        tagline: "Turns a fuzzy idea into calm, clear steps",
        roleSummary:
          "Checks your notebook first, breaks big goals into small steps, and leaves a clear plan for Researcher or Writer.",
        whenToUse: "Start here whenever you are kicking off a project, trip, or weekly plan.",
        starterLine:
          "Act as my Planner helper. Check my Stash notebook first, help me map out the next steps, and leave a short handoff note for Researcher when we finish.",
        handsOffTo: "Researcher",
      },
      {
        id: "researcher",
        name: "Researcher",
        tagline: "Finds solid facts and flags what is still unknown",
        roleSummary:
          "Checks existing memories and handoff notes, gathers clear answers, marks older notes honestly, and passes findings to Writer.",
        whenToUse:
          "Use when you need reliable facts, comparisons, or background before writing or deciding.",
        starterLine:
          "Act as my Researcher helper. Check my Stash notebook and Planner's handoff notes first, gather the key facts honestly, and leave a handoff note for Writer.",
        handsOffTo: "Writer",
      },
      {
        id: "writer",
        name: "Writer",
        tagline: "Drafts warm, clear writing in your own voice",
        roleSummary:
          "Reads Planner's outline, Researcher's notes, and your style preferences so every draft sounds like you — never generic.",
        whenToUse: "Use when drafting emails, letters, newsletters, outlines, or notes.",
        starterLine:
          "Act as my Writer helper. Check my Stash notebook and Researcher's handoff notes first, respect my writing style and past lessons, and draft this for me.",
        handsOffTo: "Planner",
      },
    ];
  },

  async buildChatgptStarterNote(): Promise<string> {
    if (isTauriRuntime()) {
      return invoke<string>("build_chatgpt_starter_note");
    }
    const active = mockState.memories.filter((m) => !m.isReplaced);
    return [
      "Here are my personal notes from my Stash notebook.",
      'Please say "I know this" for green notes, "I think this" for yellow notes, and "I don\'t know that yet" if something is missing.',
      "",
      ...active.map((m) => `- [${m.plainLabel}] ${m.text} (From: ${m.source}, ${m.ageText})`),
    ].join("\n");
  },

  async updateShowMore(enabled: boolean): Promise<AppSettings> {
    if (isTauriRuntime()) {
      return invoke<AppSettings>("update_show_more", { enabled });
    }
    mockState.settings = { ...mockState.settings, showMore: enabled };
    return { ...mockState.settings };
  },

  async listNotes(
    filter: NoteFilter = "active",
    folder?: string | null,
    project?: string | null,
    query?: string,
  ): Promise<NoteSummary[]> {
    if (isTauriRuntime()) {
      return invoke<NoteSummary[]>("list_notes", {
        filter,
        folder: folder || null,
        project: project || null,
        query: query || null,
      });
    }
    const q = (query ?? "").trim().toLowerCase();
    return mockState.notes
      .map((n) => n.doc)
      .filter((doc) => {
        const s = doc.summary;
        if (filter === "active" && s.isReplaced) return false;
        if (filter === "verified" && (s.isReplaced || s.trust !== "verified")) return false;
        if (filter === "unconfirmed" && (s.isReplaced || s.trust !== "unconfirmed")) return false;
        if (filter === "draft" && (s.isReplaced || s.trust !== "draft")) return false;
        if (filter === "replaced" && !s.isReplaced) return false;
        if (folder && s.folder.toLowerCase() !== folder.toLowerCase()) return false;
        if (project && (s.project ?? "").toLowerCase() !== project.toLowerCase()) return false;
        if (q) {
          const hay = `${s.title} ${s.path} ${s.tags.join(" ")} ${doc.body}`.toLowerCase();
          return hay.includes(q);
        }
        return true;
      })
      .map((doc) => ({ ...doc.summary }));
  },

  async listNoteFolders(): Promise<string[]> {
    if (isTauriRuntime()) {
      return invoke<string[]>("list_note_folders");
    }
    const set = new Set<string>();
    for (const n of mockState.notes) {
      if (n.doc.summary.folder) set.add(n.doc.summary.folder);
    }
    return Array.from(set).sort();
  },

  async getNote(path: string): Promise<NoteDocument> {
    if (isTauriRuntime()) {
      return invoke<NoteDocument>("get_note", { path });
    }
    const hit = mockState.notes.find(
      (n) => n.doc.summary.path.toLowerCase() === path.toLowerCase(),
    );
    if (!hit) throw new Error("That note could not be found.");
    return structuredClone(hit.doc);
  },

  async saveNote(params: {
    path: string;
    title?: string;
    body: string;
    project?: string | null;
    tags?: string[];
    trust?: NoteTrust;
    replacedBy?: string | null;
  }): Promise<NoteDocument> {
    if (isTauriRuntime()) {
      return invoke<NoteDocument>("save_note", {
        path: params.path,
        title: params.title ?? null,
        body: params.body,
        project: params.project ?? null,
        tags: params.tags ?? null,
        trust: params.trust ?? null,
        replacedBy: params.replacedBy ?? null,
      });
    }
    let cleanPath = params.path.trim().replace(/\\/g, "/");
    if (!cleanPath.toLowerCase().endsWith(".md")) cleanPath = `${cleanPath}.md`;
    const existingIdx = mockState.notes.findIndex(
      (n) => n.doc.summary.path.toLowerCase() === cleanPath.toLowerCase(),
    );
    const existing = existingIdx >= 0 ? mockState.notes[existingIdx].doc : null;
    const title =
      params.title?.trim() ||
      existing?.summary.title ||
      cleanPath.split("/").pop()?.replace(/\.md$/i, "") ||
      "Untitled Note";
    const doc = buildMockNoteDoc({
      path: cleanPath,
      title,
      body: params.body,
      project: params.project !== undefined ? params.project : existing?.summary.project,
      tags: params.tags ?? existing?.summary.tags ?? [],
      source: existing?.summary.source ?? "you",
      trust: params.trust ?? existing?.summary.trust ?? "verified",
      createdAt: existing?.summary.createdAt,
      updatedAt: new Date().toISOString(),
      replacedBy: params.replacedBy ?? existing?.summary.replacedBy ?? null,
      goal: existing?.goal ?? null,
      status: existing?.status ?? null,
      nextStep: existing?.nextStep ?? null,
      privacy: existing?.summary.privacy ?? "normal",
    });
    if (existingIdx >= 0) {
      mockState.notes[existingIdx] = { doc };
    } else {
      mockState.notes.unshift({ doc });
    }
    return structuredClone(doc);
  },

  /** Changes who may see a note. Only the user can do this; AI writes keep the label. */
  async setNotePrivacy(path: string, privacy: NotePrivacy): Promise<NoteDocument> {
    if (isTauriRuntime()) {
      return invoke<NoteDocument>("set_note_privacy", { path, privacy });
    }
    const idx = mockState.notes.findIndex((n) => n.doc.summary.path.toLowerCase() === path.toLowerCase());
    if (idx < 0) throw new Error(`Note not found (${path}).`);
    const doc = structuredClone(mockState.notes[idx].doc);
    doc.summary.privacy = privacy;
    mockState.notes[idx] = { doc };
    return structuredClone(doc);
  },

  async setNoteTrust(path: string, trust: NoteTrust): Promise<NoteDocument> {
    if (isTauriRuntime()) {
      return invoke<NoteDocument>("set_note_trust", { path, trust });
    }
    const hit = await this.getNote(path);
    return this.saveNote({
      path: hit.summary.path,
      title: hit.summary.title,
      body: hit.body,
      project: hit.summary.project,
      tags: hit.summary.tags,
      trust,
    });
  },

  async forgetNote(path: string): Promise<ForgottenNoteSummary> {
    if (isTauriRuntime()) {
      return invoke<ForgottenNoteSummary>("forget_note", { path });
    }
    const idx = mockState.notes.findIndex(
      (n) => n.doc.summary.path.toLowerCase() === path.toLowerCase(),
    );
    if (idx < 0) throw new Error("That note could not be found.");
    const [removed] = mockState.notes.splice(idx, 1);
    const trash: ForgottenNoteSummary = {
      trashId: `trash-${Date.now()}`,
      originalPath: removed.doc.summary.path,
      title: removed.doc.summary.title,
      deletedAt: new Date().toISOString(),
      ageText: "Just now",
      daysLeft: 30,
    };
    (trash as ForgottenNoteSummary & { _body?: string })._body = removed.doc.body;
    mockState.forgottenNotes.unshift(trash);
    return trash;
  },

  async restoreForgottenNote(trashId: string): Promise<NoteDocument> {
    if (isTauriRuntime()) {
      return invoke<NoteDocument>("restore_forgotten_note", { trashId });
    }
    const idx = mockState.forgottenNotes.findIndex((f) => f.trashId === trashId);
    if (idx < 0) throw new Error("That forgotten note could not be found.");
    const [restored] = mockState.forgottenNotes.splice(idx, 1);
    const savedBody =
      (restored as ForgottenNoteSummary & { _body?: string })._body ?? `# ${restored.title}\n`;
    return this.saveNote({
      path: restored.originalPath,
      title: restored.title,
      body: savedBody,
    });
  },

  async listForgottenNotes(): Promise<ForgottenNoteSummary[]> {
    if (isTauriRuntime()) {
      return invoke<ForgottenNoteSummary[]>("list_forgotten_notes");
    }
    return [...mockState.forgottenNotes];
  },

  async resolveAiNoteProposal(path: string, accept: boolean): Promise<NoteDocument> {
    if (isTauriRuntime()) {
      return invoke<NoteDocument>("resolve_ai_note_proposal", { path, accept });
    }
    return this.getNote(path);
  },

  async rebuildNotesIndex(): Promise<number> {
    if (isTauriRuntime()) {
      return invoke<number>("rebuild_notes_index");
    }
    return mockState.notes.length;
  },

  async listProjects(): Promise<ProjectSummary[]> {
    if (isTauriRuntime()) {
      return invoke<ProjectSummary[]>("list_projects");
    }
    const grouped = new Map<string, NoteDocument[]>();
    for (const rec of mockState.notes) {
      const p = rec.doc.summary.project;
      if (!p || rec.doc.summary.isReplaced) continue;
      const list = grouped.get(p) ?? [];
      list.push(rec.doc);
      grouped.set(p, list);
    }
    const out: ProjectSummary[] = [];
    for (const [name, docs] of grouped.entries()) {
      const overview = docs.find((d) =>
        d.summary.path.toLowerCase().endsWith("/project.md"),
      );
      const lastViewed = mockState.projectLastViewed[name.toLowerCase()] ?? null;
      const changedCount = lastViewed
        ? docs.filter((d) => d.summary.updatedAt > lastViewed).length
        : 0;
      out.push({
        name,
        overviewPath: overview?.summary.path ?? `Projects/${name}/Project.md`,
        goal: overview?.goal ?? "",
        status: overview?.status ?? "active",
        nextStep: overview?.nextStep ?? "",
        noteCount: docs.length,
        openTaskCount: docs.reduce((acc, d) => acc + d.summary.openTaskCount, 0),
        changedSinceLastViewCount: changedCount,
        updatedAt: docs[0]?.summary.updatedAt ?? new Date().toISOString(),
        ageText: docs[0]?.summary.ageText ?? "Just now",
        lastViewedAt: lastViewed,
      });
    }
    return out;
  },

  async getProjectDetail(name: string, recordView = true): Promise<ProjectDetail> {
    if (isTauriRuntime()) {
      return invoke<ProjectDetail>("get_project_detail", { name, recordView });
    }
    const projects = await this.listProjects();
    const summary = projects.find((p) => p.name.toLowerCase() === name.toLowerCase());
    if (!summary) throw new Error(`Project '${name}' was not found.`);
    const docs = mockState.notes
      .map((n) => n.doc)
      .filter(
        (d) =>
          !d.summary.isReplaced &&
          (d.summary.project ?? "").toLowerCase() === summary.name.toLowerCase(),
      );
    const openTasks = docs.flatMap((d) =>
      d.openTasks.map((t) => ({
        notePath: d.summary.path,
        noteTitle: d.summary.title,
        section: t.section,
        text: t.text,
        lineNumber: t.lineNumber,
      })),
    );
    const changedSinceLastView = summary.lastViewedAt
      ? docs
          .filter((d) => d.summary.updatedAt > summary.lastViewedAt!)
          .map((d) => d.summary)
      : [];
    if (recordView) {
      mockState.projectLastViewed[summary.name.toLowerCase()] = new Date().toISOString();
    }
    const allNotes = docs.map((d) => d.summary);
    return {
      summary,
      openTasks,
      changedSinceLastView,
      newestNotes: allNotes.slice(0, 6),
      allNotes,
    };
  },

  async saveProjectOverview(params: {
    name: string;
    goal: string;
    status: string;
    nextStep: string;
    body?: string;
  }): Promise<ProjectDetail> {
    if (isTauriRuntime()) {
      return invoke<ProjectDetail>("save_project_overview", {
        name: params.name,
        goal: params.goal,
        status: params.status,
        nextStep: params.nextStep,
        body: params.body ?? null,
      });
    }
    const path = `Projects/${params.name.trim()}/Project.md`;
    const existing = mockState.notes.find(
      (n) => n.doc.summary.path.toLowerCase() === path.toLowerCase(),
    );
    const doc = buildMockNoteDoc({
      path,
      title: `${params.name.trim()} Overview`,
      project: params.name.trim(),
      body:
        params.body ??
        existing?.doc.body ??
        `# ${params.name.trim()}\n\n## Overview\n\nNotes and tasks for ${params.name.trim()}.\n`,
      goal: params.goal.trim(),
      status: params.status.trim() || "active",
      nextStep: params.nextStep.trim(),
    });
    if (existing) {
      existing.doc = doc;
    } else {
      mockState.notes.unshift({ doc });
    }
    return this.getProjectDetail(params.name.trim(), true);
  },

  async pickNotesFolderDialog(): Promise<FolderImportPreview | null> {
    if (isTauriRuntime()) {
      return invoke<FolderImportPreview | null>("pick_notes_folder_dialog");
    }
    return {
      folderName: "Sample Vault",
      noteCount: 3,
      subfolderCount: 2,
      totalBytes: 4200,
      totalSizeLabel: "4.1 KB",
      skippedTotal: 2,
      skippedHiddenOrSystem: 1,
      skippedShortcutsOrLinks: 0,
      skippedOtherFormats: 1,
      skippedOversizedOrBinary: 0,
      skippedExamples: [
        {
          relativeName: ".obsidian/workspace",
          reason: "Skipped hidden or app-settings item (for example .obsidian)",
        },
        {
          relativeName: "diagram.png",
          reason: "Skipped non-note file (only .md and .txt notes are copied)",
        },
      ],
    };
  },

  async startNotesFolderImport(): Promise<FolderImportProgress> {
    if (isTauriRuntime()) {
      return invoke<FolderImportProgress>("start_notes_folder_import");
    }
    const sampleImported = [
      buildMockNoteDoc({
        path: "Sample Vault/Allotment Planting Plan.md",
        title: "Allotment Planting Plan",
        body: "## Brassicas\n\nNet purple sprouting broccoli with fine mesh. See [Compost Bay](Compost%20Bay.md).\n",
        source: "imported",
        trust: "unconfirmed",
      }),
      buildMockNoteDoc({
        path: "Sample Vault/Compost Bay.md",
        title: "Compost Bay",
        body: "Turn heap every six weeks with shredded cardboard.\n",
        source: "imported",
        trust: "unconfirmed",
      }),
      buildMockNoteDoc({
        path: "Projects/Winter Knitting/Mittens Pattern.md",
        title: "Mittens Pattern",
        project: "Winter Knitting",
        body: "- [ ] Cast on thumb gusset stitches\n",
        source: "imported",
        trust: "unconfirmed",
      }),
    ];
    for (const doc of sampleImported) {
      mockState.notes.unshift({ doc });
    }
    return {
      running: false,
      cancelled: false,
      finished: true,
      processed: 3,
      total: 3,
      copiedNotes: 3,
      skippedFiles: 2,
      currentLabel: "Finished copying notes.",
      errorMessage: null,
    };
  },

  async getNotesFolderImportProgress(): Promise<FolderImportProgress> {
    if (isTauriRuntime()) {
      return invoke<FolderImportProgress>("get_notes_folder_import_progress");
    }
    return {
      running: false,
      cancelled: false,
      finished: true,
      processed: 3,
      total: 3,
      copiedNotes: 3,
      skippedFiles: 2,
      currentLabel: "Finished copying notes.",
      errorMessage: null,
    };
  },

  async cancelNotesFolderImport(): Promise<boolean> {
    if (isTauriRuntime()) {
      return invoke<boolean>("cancel_notes_folder_import");
    }
    return true;
  },

  ...teamApi,
  ...round7Api,
};
