import { invoke } from "@tauri-apps/api/core";
import type { Claim, ClaimStatus, DoNot, FactFinding, HelperStatus, ReviewItem, TeamMessage } from "../types";

// The in-memory stand-in used in the browser preview and tests. It follows the same rules as
// the real notebook: helpers' verdicts and rules wait for you, and removed items can be undone.

interface TeamMockState {
  helpers: HelperStatus[];
  messages: TeamMessage[];
  claims: Claim[];
  doNots: DoNot[];
  dismissed: string[];
  findings: FactFinding[];
}

function isTauri(): boolean {
  return typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;
}

function nowIso(): string {
  return new Date().toISOString();
}

function newId(prefix: string): string {
  return `${prefix}-${Date.now()}-${Math.floor(Math.random() * 1e6)}`;
}

function createTeamMock(): TeamMockState {
  const t = nowIso();
  return {
    helpers: [
      {
        key: "claude-desktop",
        reportedName: "Claude Desktop",
        displayName: null,
        confirmed: false,
        muted: false,
        label: "says it is Claude Desktop",
        lastSeen: t,
        lastSeenText: "Just now",
        active: true,
        workingProject: "Garden Fence",
        workingOn: "Pricing fence posts",
      },
    ],
    messages: [
      {
        id: "demo-msg-1",
        threadId: "demo-thread-1",
        replyTo: null,
        fromKind: "helper",
        fromHelper: "claude-desktop",
        fromLabel: "a helper that says it is Claude Desktop",
        toTarget: "you",
        toLabel: "you",
        subject: "Fence posts",
        body: "I found two prices for the fence posts. Which supplier did you prefer last time?",
        project: "Garden Fence",
        needsReply: true,
        createdAt: t,
        ageText: "Just now",
        doneAt: null,
        removedAt: null,
        unreadForYou: true,
      },
    ],
    claims: [
      {
        id: "demo-claim-1",
        text: "The garden tap is frost-proof.",
        project: "Garden Fence",
        notePath: null,
        status: "needs_proof",
        statusLabel: "Needs proof: a helper that says it is Claude Desktop says it is proven, waiting for you",
        evidence: null,
        decidedAt: null,
        pendingStatus: "proven",
        pendingEvidence: "The receipt in your notes says 'frost-proof outdoor tap'.",
        pendingByLabel: "a helper that says it is Claude Desktop",
        pendingAt: t,
        createdByLabel: "a helper that says it is Claude Desktop",
        createdAt: t,
        ageText: "Just now",
        removedAt: null,
      },
    ],
    doNots: [
      {
        id: "demo-donot-1",
        project: "Garden Fence",
        rule: "Never stain the fence in direct sun.",
        reason: "It dried patchy last time.",
        status: "proposed",
        proposedByLabel: "a helper that says it is Claude Desktop",
        createdAt: t,
        ageText: "Just now",
        removedAt: null,
      },
    ],
    dismissed: [],
    findings: [
      {
        key: "demo-finding-1",
        kind: "old_relative_time",
        notePath: "Home/Plumbing.md",
        noteTitle: "Plumbing",
        section: "Leak",
        detail: "Says \"next week\" but the note was last updated 4 months ago: \"The plumber is coming next week.\"",
      },
    ],
  };
}

let team = createTeamMock();

export function resetTeamMock(empty = false): void {
  team = createTeamMock();
  if (empty) {
    team = { helpers: [], messages: [], claims: [], doNots: [], dismissed: [], findings: [] };
  }
}

function claimLabel(status: ClaimStatus): string {
  if (status === "proven") return "Proven (confirmed by you)";
  if (status === "disproved") return "Disproved (confirmed by you)";
  return "Needs proof";
}

export const teamApi = {
  async listHelpers(): Promise<HelperStatus[]> {
    if (isTauri()) return invoke<HelperStatus[]>("team_list_helpers");
    return team.helpers.map((h) => ({ ...h }));
  },

  async updateHelper(
    key: string,
    changes: { displayName?: string; confirmed?: boolean; muted?: boolean },
  ): Promise<boolean> {
    if (isTauri()) return invoke<boolean>("team_update_helper", { key, ...changes });
    team.helpers = team.helpers.map((h) => {
      if (h.key !== key) return h;
      const next = { ...h };
      if (changes.displayName !== undefined) next.displayName = changes.displayName.trim() || null;
      if (changes.confirmed !== undefined) next.confirmed = changes.confirmed;
      if (changes.muted !== undefined) next.muted = changes.muted;
      next.label = next.confirmed ? (next.displayName ?? next.reportedName) : `says it is ${next.reportedName}`;
      return next;
    });
    return true;
  },

  async listMessages(includeRemoved = false): Promise<TeamMessage[]> {
    if (isTauri()) return invoke<TeamMessage[]>("team_list_messages", { includeRemoved });
    return team.messages.filter((m) => (includeRemoved ? m.removedAt !== null : m.removedAt === null)).map((m) => ({ ...m }));
  },

  async postMessage(input: { to: string; subject?: string; body: string; project?: string; replyTo?: string }): Promise<TeamMessage> {
    if (isTauri()) return invoke<TeamMessage>("team_post_message", input);
    const body = input.body.trim();
    if (!body) throw new Error("Please add a message.");
    if (body.length > 4000) throw new Error("That message is a little too long. Please keep it under 4,000 characters.");
    const parent = input.replyTo ? team.messages.find((m) => m.id === input.replyTo) : undefined;
    const toTarget = parent ? (parent.fromHelper ?? "you") : (input.to || "everyone");
    const msg: TeamMessage = {
      id: newId("msg"),
      threadId: parent?.threadId ?? newId("thread"),
      replyTo: parent?.id ?? null,
      fromKind: "you",
      fromHelper: null,
      fromLabel: "you",
      toTarget,
      toLabel: team.helpers.find((h) => h.key === toTarget)?.label ?? toTarget,
      subject: input.subject?.trim() || (parent ? `Re: ${parent.subject.replace(/^Re: /, "")}` : body.slice(0, 60)),
      body,
      project: input.project?.trim() || parent?.project || null,
      needsReply: false,
      createdAt: nowIso(),
      ageText: "Just now",
      doneAt: null,
      removedAt: null,
      unreadForYou: false,
    };
    team.messages = [...team.messages, msg].map((m) => (m.threadId === msg.threadId ? { ...m, unreadForYou: false } : m));
    return msg;
  },

  async markThreadRead(threadId: string): Promise<boolean> {
    if (isTauri()) return invoke<boolean>("team_mark_thread_read", { threadId });
    team.messages = team.messages.map((m) => (m.threadId === threadId ? { ...m, unreadForYou: false } : m));
    return true;
  },

  async markDone(id: string): Promise<TeamMessage> {
    if (isTauri()) return invoke<TeamMessage>("team_mark_done", { id });
    team.messages = team.messages.map((m) => (m.id === id ? { ...m, doneAt: nowIso() } : m));
    const found = team.messages.find((m) => m.id === id);
    if (!found) throw new Error("Couldn't find that message.");
    return found;
  },

  async removeMessage(id: string): Promise<boolean> {
    if (isTauri()) return invoke<boolean>("team_remove_message", { id });
    team.messages = team.messages.map((m) => (m.id === id ? { ...m, removedAt: nowIso() } : m));
    return true;
  },

  async restoreMessage(id: string): Promise<boolean> {
    if (isTauri()) return invoke<boolean>("team_restore_message", { id });
    team.messages = team.messages.map((m) => (m.id === id ? { ...m, removedAt: null } : m));
    return true;
  },

  async listClaims(includeRemoved = false): Promise<Claim[]> {
    if (isTauri()) return invoke<Claim[]>("proof_list_claims", { includeRemoved });
    return team.claims.filter((c) => (includeRemoved ? c.removedAt !== null : c.removedAt === null)).map((c) => ({ ...c }));
  },

  async addClaim(text: string, project?: string): Promise<Claim> {
    if (isTauri()) return invoke<Claim>("proof_add_claim", { text, project });
    if (!text.trim()) throw new Error("Please add a claim.");
    const claim: Claim = {
      id: newId("claim"),
      text: text.trim(),
      project: project?.trim() || null,
      notePath: null,
      status: "needs_proof",
      statusLabel: "Needs proof",
      evidence: null,
      decidedAt: null,
      pendingStatus: null,
      pendingEvidence: null,
      pendingByLabel: null,
      pendingAt: null,
      createdByLabel: "you",
      createdAt: nowIso(),
      ageText: "Just now",
      removedAt: null,
    };
    team.claims = [...team.claims, claim];
    return claim;
  },

  async setClaimStatus(id: string, status: ClaimStatus, evidence?: string): Promise<Claim> {
    if (isTauri()) return invoke<Claim>("proof_set_status", { id, status, evidence });
    team.claims = team.claims.map((c) =>
      c.id === id
        ? {
            ...c,
            status,
            statusLabel: claimLabel(status),
            evidence: evidence?.trim() || c.evidence,
            decidedAt: status === "needs_proof" ? null : nowIso(),
            pendingStatus: null,
            pendingEvidence: null,
            pendingByLabel: null,
            pendingAt: null,
          }
        : c,
    );
    const found = team.claims.find((c) => c.id === id);
    if (!found) throw new Error("Couldn't find that claim.");
    return found;
  },

  async resolveVerdict(id: string, accept: boolean): Promise<Claim> {
    if (isTauri()) return invoke<Claim>("proof_resolve_verdict", { id, accept });
    const c = team.claims.find((x) => x.id === id);
    if (!c) throw new Error("Couldn't find that claim.");
    if (!c.pendingStatus) return c;
    if (accept) return teamApi.setClaimStatus(id, c.pendingStatus, c.pendingEvidence ?? undefined);
    team.claims = team.claims.map((x) =>
      x.id === id
        ? { ...x, pendingStatus: null, pendingEvidence: null, pendingByLabel: null, pendingAt: null, statusLabel: claimLabel(x.status) }
        : x,
    );
    return team.claims.find((x) => x.id === id)!;
  },

  async removeClaim(id: string): Promise<boolean> {
    if (isTauri()) return invoke<boolean>("proof_remove_claim", { id });
    team.claims = team.claims.map((c) => (c.id === id ? { ...c, removedAt: nowIso() } : c));
    return true;
  },

  async restoreClaim(id: string): Promise<boolean> {
    if (isTauri()) return invoke<boolean>("proof_restore_claim", { id });
    team.claims = team.claims.map((c) => (c.id === id ? { ...c, removedAt: null } : c));
    return true;
  },

  async listDoNots(includeRemoved = false): Promise<DoNot[]> {
    if (isTauri()) return invoke<DoNot[]>("donot_list", { includeRemoved });
    return team.doNots.filter((d) => (includeRemoved ? d.removedAt !== null : d.removedAt === null)).map((d) => ({ ...d }));
  },

  async addDoNot(project: string, rule: string, reason?: string): Promise<DoNot> {
    if (isTauri()) return invoke<DoNot>("donot_add", { project, rule, reason });
    if (!project.trim()) throw new Error("Please add a project name.");
    if (!rule.trim()) throw new Error("Please add a rule.");
    const d: DoNot = {
      id: newId("donot"),
      project: project.trim(),
      rule: rule.trim(),
      reason: reason?.trim() ?? "",
      status: "active",
      proposedByLabel: "you",
      createdAt: nowIso(),
      ageText: "Just now",
      removedAt: null,
    };
    team.doNots = [...team.doNots, d];
    return d;
  },

  async decideDoNot(id: string, approve: boolean): Promise<boolean> {
    if (isTauri()) return invoke<boolean>("donot_decide", { id, approve });
    team.doNots = team.doNots.map((d) => (d.id === id ? { ...d, status: approve ? "active" : "rejected" } : d));
    return true;
  },

  async removeDoNot(id: string): Promise<boolean> {
    if (isTauri()) return invoke<boolean>("donot_remove", { id });
    team.doNots = team.doNots.map((d) => (d.id === id ? { ...d, removedAt: nowIso() } : d));
    return true;
  },

  async restoreDoNot(id: string): Promise<boolean> {
    if (isTauri()) return invoke<boolean>("donot_restore", { id });
    team.doNots = team.doNots.map((d) => (d.id === id ? { ...d, removedAt: null } : d));
    return true;
  },

  async runChecks(project?: string): Promise<FactFinding[]> {
    if (isTauri()) return invoke<FactFinding[]>("checks_run", { project });
    return team.findings.filter((f) => !team.dismissed.includes(f.key)).map((f) => ({ ...f }));
  },

  async dismissFinding(key: string): Promise<boolean> {
    if (isTauri()) return invoke<boolean>("checks_dismiss", { key });
    team.dismissed = [...team.dismissed, key];
    return true;
  },

  async listNotesNeedingReview(): Promise<ReviewItem[]> {
    if (isTauri()) return invoke<ReviewItem[]>("checks_review_list");
    const counts = new Map<string, ReviewItem>();
    for (const f of team.findings) {
      if (!f.notePath || team.dismissed.includes(f.key)) continue;
      const item = counts.get(f.notePath) ?? { notePath: f.notePath, noteTitle: f.noteTitle, findingCount: 0, reason: "" };
      item.findingCount += 1;
      item.reason = `${item.findingCount} thing(s) may be out of date`;
      counts.set(f.notePath, item);
    }
    return [...counts.values()];
  },
};
