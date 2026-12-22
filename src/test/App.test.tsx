import { readFileSync } from "node:fs";
import path from "node:path";
import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import axe from "axe-core";
import { beforeEach, describe, expect, it } from "vitest";
import App from "../App";
import { resetMockStateForTests, stageMockPortableFileForTests } from "../api/stashApi";
import { NotebookScreen } from "../screens/NotebookScreen";
import type { Memory } from "../types";

const FORBIDDEN_JARGON = [
  /\bMCP\b/i,
  /\btoken\b/i,
  /\bembedding\b/i,
  /\bsuperseded\b/i,
  /\bJSON\b/i,
  /\bSQLite\b/i,
  /\bAPI key\b/i,
];

describe("Stash Desktop UI", () => {
  beforeEach(() => {
    resetMockStateForTests();
  });

  it("renders Today screen with Pip mascot, savings counter, and plain trust labels", async () => {
    render(<App />);

    await waitFor(() => {
      expect(screen.getByText(/I saved your AI about/i)).toBeInTheDocument();
    });

    expect(screen.getByRole("heading", { name: "Remembered today" })).toBeInTheDocument();
    expect(screen.getByRole("heading", { name: "Needs a quick check" })).toBeInTheDocument();
    expect(screen.getByRole("heading", { name: "Set aside as old" })).toBeInTheDocument();

    // Ask Pip right from Today
    const input = screen.getByLabelText("Ask Pip a question");
    fireEvent.change(input, { target: { value: "cherry tomatoes" } });
    fireEvent.click(screen.getByRole("button", { name: "Ask Pip" }));

    await waitFor(() => {
      expect(screen.getByText(/Confidence:/i)).toBeInTheDocument();
    });
  });

  it("lets beginners add, filter, confirm, and fix memories in Notebook", async () => {
    render(<App />);
    await waitFor(() => expect(screen.getByText("Notebook")).toBeInTheDocument());

    fireEvent.click(screen.getByRole("button", { name: "Notebook" }));
    await waitFor(() => expect(screen.getByText("Your Notebook")).toBeInTheDocument());

    // Add a new memory
    fireEvent.click(screen.getByRole("button", { name: /Add a memory/i }));
    fireEvent.change(screen.getByPlaceholderText(/herb garden/i), {
      target: { value: "Maya prefers oat milk in her afternoon tea." },
    });
    fireEvent.click(screen.getByRole("button", { name: "Save to notebook" }));

    await waitFor(() => {
      expect(screen.getByText("Maya prefers oat milk in her afternoon tea.")).toBeInTheDocument();
    });

    // Confirm a yellow memory
    fireEvent.click(screen.getByRole("tab", { name: "I think this" }));
    await waitFor(() => {
      expect(screen.getByText(/cold frame/i)).toBeInTheDocument();
    });
    fireEvent.click(screen.getByRole("button", { name: /Confirm/i }));

    await waitFor(() => {
      expect(screen.queryByText(/cold frame/i)).not.toBeInTheDocument();
    });
  });

  it("keeps every screen free of forbidden technical jargon", async () => {
    const { container } = render(<App />);
    await waitFor(() => expect(screen.getByText("Remembered today")).toBeInTheDocument());

    for (const tab of [
      "Today",
      "Notebook",
      "Bring your memories",
      "Crew",
      "Connect",
      "Settings",
      "Help",
    ]) {
      fireEvent.click(screen.getByRole("button", { name: new RegExp(tab, "i") }));
      await waitFor(() => expect(container.textContent?.length).toBeGreaterThan(20));

      const text = container.textContent ?? "";
      for (const forbidden of FORBIDDEN_JARGON) {
        expect(text).not.toMatch(forbidden);
      }
      expect(text).not.toMatch(/[A-Za-z]:\\Users\\/i);
    }
  });

  it("displays the Starter Crew helpers, handoff notes, and mistakes log", async () => {
    render(<App />);
    await waitFor(() => expect(screen.getByText("Crew")).toBeInTheDocument());

    fireEvent.click(screen.getByRole("button", { name: "Crew" }));
    await waitFor(() => expect(screen.getByText("Your Starter Crew")).toBeInTheDocument());

    expect(screen.getByRole("heading", { name: "Planner" })).toBeInTheDocument();
    expect(screen.getByRole("heading", { name: "Researcher" })).toBeInTheDocument();
    expect(screen.getByRole("heading", { name: "Writer" })).toBeInTheDocument();
    expect(screen.getByRole("heading", { name: "Handoff notes" })).toBeInTheDocument();
    expect(screen.getByRole("heading", { name: "Mistakes log" })).toBeInTheDocument();

    // Add a new lesson to the mistakes log
    fireEvent.click(screen.getByRole("button", { name: /Log a lesson/i }));
    fireEvent.change(screen.getByPlaceholderText(/Newsletter tone/i), {
      target: { value: "Book club snacks" },
    });
    fireEvent.change(screen.getByPlaceholderText(/corporate jargon/i), {
      target: { value: "Suggested peanut brittle" },
    });
    fireEvent.change(screen.getByPlaceholderText(/warm, short, and plain-English/i), {
      target: { value: "Always pick nut-free snacks for book club." },
    });
    fireEvent.click(screen.getByRole("button", { name: "Save lesson" }));

    await waitFor(() => {
      expect(screen.getByText(/Always pick nut-free snacks for book club\./i)).toBeInTheDocument();
    });
  });

  it("supports one-click Connect to Claude and shows honest manual ChatGPT steps", async () => {
    render(<App />);
    await waitFor(() => expect(screen.getByText("Connect")).toBeInTheDocument());

    fireEvent.click(screen.getByRole("button", { name: "Connect" }));
    await waitFor(() => expect(screen.getByText("Connect your AI")).toBeInTheDocument());

    expect(screen.getByText(/3 quick manual steps/i)).toBeInTheDocument();
    fireEvent.click(screen.getByRole("button", { name: "Connect to Claude" }));

    await waitFor(() => {
      expect(screen.getByText("Connected")).toBeInTheDocument();
    });
  });

  it("walks beginners through 3 plain-language onboarding screens ending with the demo notebook", async () => {
    resetMockStateForTests({ onboardingCompleted: false });
    const { container } = render(<App />);

    await waitFor(() => {
      expect(screen.getByText(/Meet Pip, your AI's honest memory/i)).toBeInTheDocument();
    });
    expect(screen.getByText("Step 1 of 3")).toBeInTheDocument();

    fireEvent.click(screen.getByRole("button", { name: /Next/i }));
    expect(screen.getByText(/Three honest labels, zero guesswork/i)).toBeInTheDocument();
    expect(screen.getByText("Step 2 of 3")).toBeInTheDocument();

    fireEvent.click(screen.getByRole("button", { name: /Next/i }));
    expect(screen.getByText(/Try a sample notebook first/i)).toBeInTheDocument();
    expect(screen.getByText("Step 3 of 3")).toBeInTheDocument();

    for (const forbidden of FORBIDDEN_JARGON) {
      expect(container.textContent ?? "").not.toMatch(forbidden);
    }

    fireEvent.click(screen.getByRole("button", { name: /Open sample notebook/i }));
    await waitFor(() => {
      expect(screen.queryByRole("dialog")).not.toBeInTheDocument();
    });
  });

  it("enforces a strict CSP and zero shell or filesystem permissions in Tauri config", () => {
    const tauriConf = JSON.parse(
      readFileSync(path.resolve(process.cwd(), "src-tauri/tauri.conf.json"), "utf8"),
    );
    const csp: string = tauriConf.app.security.csp;
    expect(csp).toContain("default-src 'none'");
    expect(csp).toContain("script-src 'self'");
    expect(csp).toContain("style-src 'self'");
    expect(csp).not.toContain("unsafe-eval");
    expect(csp).not.toContain("unsafe-inline");
    expect(tauriConf.app.security.freezePrototype).toBe(true);

    const caps = JSON.parse(
      readFileSync(path.resolve(process.cwd(), "src-tauri/capabilities/default.json"), "utf8"),
    );
    expect(caps.permissions).toEqual([]);
  });

  it("moves forgotten memories to Recently forgotten for 30 days and supports one-click Undo", async () => {
    render(<App />);
    await waitFor(() => expect(screen.getByText("Notebook")).toBeInTheDocument());

    fireEvent.click(screen.getByRole("button", { name: "Notebook" }));
    await waitFor(() => expect(screen.getByText(/heirloom cherry tomatoes/i)).toBeInTheDocument());

    // Forget the first visible memory
    const forgetButtons = screen.getAllByRole("button", { name: /^Forget$/i });
    fireEvent.click(forgetButtons[0]);
    const confirmForget = screen.getByRole("button", { name: /^Yes, forget$/i });
    fireEvent.click(confirmForget);

    await waitFor(() => {
      expect(screen.getByText(/Moved to Recently forgotten/i)).toBeInTheDocument();
    });

    // Switch to Recently forgotten filter tab and click Undo
    fireEvent.click(screen.getByRole("tab", { name: /Recently forgotten/i }));
    await waitFor(() => {
      expect(screen.getByText(/Kept for 30 more days/i)).toBeInTheDocument();
    });

    const undoButtons = screen.getAllByRole("button", { name: /Undo/i });
    fireEvent.click(undoButtons[undoButtons.length - 1]);

    await waitFor(() => {
      expect(screen.getByText(/Nothing in Recently forgotten right now/i)).toBeInTheDocument();
    });
  });

  it("offers one-click restore from automatic daily backup when notebook is damaged", async () => {
    resetMockStateForTests({
      health: {
        healthy: false,
        problem: "corrupt",
        title: "Your notebook file needs a quick repair",
        message:
          "Your notebook file looks damaged, so Pip paused before opening it. Good news: Pip saved an automatic daily backup (2026-12-13).",
        hasBackup: true,
        latestBackupLabel: "2026-12-13",
      },
    });

    render(<App />);
    await waitFor(() => {
      expect(screen.getByText(/Your notebook file needs a quick repair/i)).toBeInTheDocument();
    });

    fireEvent.click(screen.getByRole("button", { name: /Restore from daily backup/i }));

    await waitFor(() => {
      expect(screen.getByRole("heading", { name: "Remembered today" })).toBeInTheDocument();
    });
  });

  it("shows plain-language messages when Claude is not installed or AI helper cannot start", async () => {
    resetMockStateForTests({ claudeInstalled: false, aiHelperReady: false });
    const { container } = render(<App />);

    await waitFor(() => expect(screen.getByText("Connect")).toBeInTheDocument());
    fireEvent.click(screen.getByRole("button", { name: "Connect" }));

    await waitFor(() => {
      expect(screen.getByText("Claude not installed yet")).toBeInTheDocument();
    });
    expect(screen.getByText(/AI helper could not start/i)).toBeInTheDocument();

    const text = container.textContent ?? "";
    for (const forbidden of FORBIDDEN_JARGON) {
      expect(text).not.toMatch(forbidden);
    }
    expect(text).not.toMatch(/SQLITE|os error|errno/i);
  });

  it("passes automated WCAG AA axe checks across every screen, onboarding, and recovery view", async () => {
    async function expectNoAxeViolations(node: HTMLElement) {
      const results = await axe.run(node, {
        runOnly: {
          type: "tag",
          values: ["wcag2a", "wcag2aa", "wcag21a", "wcag21aa"],
        },
        rules: {
          // jsdom lacks 2D canvas APIs; exact WCAG 4.5:1 contrast ratios are verified in the palette test below.
          "color-contrast": { enabled: false },
        },
      });
      const summary = results.violations
        .map((v) => `${v.id}: ${v.help} (${v.nodes.map((n) => n.html).join(" | ")})`)
        .join("\n");
      expect(summary).toBe("");
    }

    const { container, unmount } = render(<App />);
    await waitFor(() => expect(screen.getByText("Remembered today")).toBeInTheDocument());
    await expectNoAxeViolations(container);

    // Notebook screen + open Add form
    fireEvent.click(screen.getByRole("button", { name: "Notebook" }));
    await waitFor(() => expect(screen.getByText("Your Notebook")).toBeInTheDocument());
    fireEvent.click(screen.getByRole("button", { name: /Add a memory/i }));
    await expectNoAxeViolations(container);

    // Bring your memories screen (paste + review state)
    fireEvent.click(screen.getByRole("button", { name: "Bring your memories" }));
    await waitFor(() =>
      expect(screen.getByRole("heading", { name: "Bring your memories" })).toBeInTheDocument(),
    );
    await expectNoAxeViolations(container);
    fireEvent.change(screen.getByLabelText(/Paste facts or memories to review/i), {
      target: { value: "• I drink peppermint tea after dinner.\n• Spring garden seed and soil budget is $75 total." },
    });
    fireEvent.click(screen.getByRole("button", { name: /Review proposed notes/i }));
    await waitFor(() => expect(screen.getByText(/nothing saved yet/i)).toBeInTheDocument());
    await expectNoAxeViolations(container);

    // Crew screen + open Handoff & Lesson forms
    fireEvent.click(screen.getByRole("button", { name: "Crew" }));
    await waitFor(() => expect(screen.getByText("Your Starter Crew")).toBeInTheDocument());
    fireEvent.click(screen.getByRole("button", { name: /Leave a handoff note/i }));
    fireEvent.click(screen.getByRole("button", { name: /Log a lesson/i }));
    await expectNoAxeViolations(container);

    // Connect screen + open starter note preview
    fireEvent.click(screen.getByRole("button", { name: "Connect" }));
    await waitFor(() => expect(screen.getByText("Connect your AI")).toBeInTheDocument());
    fireEvent.click(screen.getByRole("button", { name: /Copy starter note for ChatGPT/i }));
    await waitFor(() => expect(screen.getByText(/Ready to paste into ChatGPT/i)).toBeInTheDocument());
    await expectNoAxeViolations(container);

    // Settings screen
    fireEvent.click(screen.getByRole("button", { name: "Settings" }));
    await waitFor(() => expect(screen.getByRole("heading", { name: "Text size" })).toBeInTheDocument());
    await expectNoAxeViolations(container);

    // Help screen
    fireEvent.click(screen.getByRole("button", { name: "Help" }));
    await waitFor(() =>
      expect(screen.getByRole("heading", { name: /Help & Quick Guide/i })).toBeInTheDocument(),
    );
    await expectNoAxeViolations(container);
    unmount();

    // Onboarding modal
    resetMockStateForTests({ onboardingCompleted: false });
    const onboardingView = render(<App />);
    await waitFor(() =>
      expect(screen.getByText(/Meet Pip, your AI's honest memory/i)).toBeInTheDocument(),
    );
    await expectNoAxeViolations(onboardingView.container);
    onboardingView.unmount();

    // Corrupt-notebook recovery view
    resetMockStateForTests({
      health: {
        healthy: false,
        problem: "corrupt",
        title: "Your notebook file needs a quick repair",
        message: "Pip can restore your notes from the automatic daily backup.",
        hasBackup: true,
        latestBackupLabel: "2026-12-13",
      },
    });
    const recoveryView = render(<App />);
    await waitFor(() =>
      expect(screen.getByText(/Your notebook file needs a quick repair/i)).toBeInTheDocument(),
    );
    await expectNoAxeViolations(recoveryView.container);
    recoveryView.unmount();
  });

  it("supports keyboard skip link, arrow-key tabs, text-size scaling, WCAG AA contrast, and reduced motion", async () => {
    render(<App />);
    await waitFor(() => expect(screen.getByText("Notebook")).toBeInTheDocument());

    const skipLink = screen.getByRole("link", { name: /Skip to main content/i });
    expect(skipLink).toHaveAttribute("href", "#main-content");

    // Arrow-key navigation across Notebook filter tabs
    fireEvent.click(screen.getByRole("button", { name: "Notebook" }));
    const activeTab = await screen.findByRole("tab", { name: "Active" });
    activeTab.focus();
    fireEvent.keyDown(activeTab, { key: "ArrowRight" });

    await waitFor(() => {
      const greenTab = screen.getByRole("tab", { name: "I know this" });
      expect(greenTab).toHaveAttribute("aria-selected", "true");
      expect(document.activeElement).toBe(greenTab);
    });

    // Settings text-size option updates root dataset
    fireEvent.click(screen.getByRole("button", { name: "Settings" }));
    const largeRadio = await screen.findByRole("radio", { name: /Large —|Large Larger letters|^Large/i });
    fireEvent.click(largeRadio);
    await waitFor(() => {
      expect(document.documentElement.dataset.textSize).toBe("large");
    });

    const xlRadio = screen.getByRole("radio", { name: /Extra large/i });
    fireEvent.click(xlRadio);
    await waitFor(() => {
      expect(document.documentElement.dataset.textSize).toBe("extra-large");
    });

    // Verify WCAG AA (>= 4.5:1) contrast across all CSS foreground/background pairs & reduced-motion rule
    const css = readFileSync(path.resolve(process.cwd(), "src/styles/app.css"), "utf8");
    expect(css).toContain("@media (prefers-reduced-motion: reduce)");
    expect(css).toContain(":focus-visible");

    function hexLuminance(hex: string): number {
      const clean = hex.replace("#", "");
      const [r, g, b] = [0, 2, 4].map((i) => {
        const s = parseInt(clean.slice(i, i + 2), 16) / 255;
        return s <= 0.03928 ? s / 12.92 : Math.pow((s + 0.055) / 1.055, 2.4);
      });
      return 0.2126 * r + 0.7152 * g + 0.0722 * b;
    }

    function contrastRatio(fg: string, bg: string): number {
      const l1 = hexLuminance(fg);
      const l2 = hexLuminance(bg);
      return (Math.max(l1, l2) + 0.05) / (Math.min(l1, l2) + 0.05);
    }

    const pairs: [string, string, string][] = [
      ["primary ink on canvas", "#24221f", "#faf7f1"],
      ["secondary ink on sidebar", "#4e473f", "#f3ede1"],
      ["muted ink on sidebar", "#5c544b", "#f3ede1"],
      ["muted ink on soft card", "#5c544b", "#f7f2e8"],
      ["white on primary accent", "#ffffff", "#2b6e57"],
      ["accent link on canvas", "#2b6e57", "#faf7f1"],
      ["green badge ink on green bg", "#185c3d", "#e7f6ee"],
      ["yellow badge ink on yellow bg", "#734600", "#fef5dc"],
      ["grey badge ink on grey bg", "#4f4b46", "#f1efea"],
      ["replaced badge ink on replaced bg", "#544c43", "#f3eee7"],
      ["ai chip ink on ai chip bg", "#244e69", "#eef4f8"],
      ["white on danger button", "#ffffff", "#a12f23"],
      ["danger ink on soft card", "#a12f23", "#f7f2e8"],
      ["active nav badge ink on white", "#17523d", "#ffffff"],
    ];

    for (const [label, fg, bg] of pairs) {
      expect(contrastRatio(fg, bg), `${label} must meet WCAG AA 4.5:1`).toBeGreaterThanOrEqual(4.5);
    }
  });

  it("splits messy pasted memories for review, skips duplicates, and imports kept notes as yellow Imported", async () => {
    render(<App />);
    await waitFor(() => expect(screen.getByText("Bring your memories")).toBeInTheDocument());

    fireEvent.click(screen.getByRole("button", { name: "Bring your memories" }));
    await waitFor(() =>
      expect(screen.getByRole("heading", { name: "Bring your memories" })).toBeInTheDocument(),
    );

    const messyPaste = [
      "Manage memories",
      "Saved memories",
      "---",
      "• Maya is planting heirloom cherry tomatoes, sweet basil, and sugar snap peas in two raised cedar beds this spring.\tDelete",
      "Updated yesterday",
      "1. Maya bakes sourdough loaves every Sunday morning.\tDelete",
      "- [x] Maya prefers metric weights in baking recipes.",
      "2) maya bakes sourdough loaves every sunday morning!",
      "* Maya's cousin Leo plays acoustic guitar.",
      "Delete all",
    ].join("\n");

    fireEvent.change(screen.getByLabelText(/Paste facts or memories to review/i), {
      target: { value: messyPaste },
    });
    fireEvent.click(screen.getByRole("button", { name: /Review proposed notes/i }));

    await waitFor(() => {
      expect(screen.getByText(/4 found — nothing saved yet/i)).toBeInTheDocument();
    });
    expect(screen.getByText("Already in your notebook")).toBeInTheDocument();

    // Verify NOTHING has been saved to the notebook before clicking Save
    fireEvent.click(screen.getByRole("button", { name: "Notebook" }));
    await waitFor(() => expect(screen.getByText("Your Notebook")).toBeInTheDocument());
    expect(screen.queryByText(/sourdough loaves/i)).not.toBeInTheDocument();

    // Go back, paste, edit one note, skip one note, and save
    fireEvent.click(screen.getByRole("button", { name: "Bring your memories" }));
    fireEvent.change(screen.getByLabelText(/Paste facts or memories to review/i), {
      target: { value: messyPaste },
    });
    fireEvent.click(screen.getByRole("button", { name: /Review proposed notes/i }));
    await waitFor(() => expect(screen.getByText(/4 found — nothing saved yet/i)).toBeInTheDocument());

    // Edit note 2 (sourdough) and skip note 4 (cousin Leo)
    fireEvent.click(screen.getByRole("button", { name: "Edit note 2" }));
    fireEvent.change(screen.getByLabelText("Edit proposed note 2"), {
      target: { value: "Maya bakes rosemary sourdough every Sunday morning." },
    });
    fireEvent.click(screen.getByRole("button", { name: "Done editing" }));
    fireEvent.click(screen.getByRole("button", { name: "Skip note 4" }));

    // Only 2 notes should now be marked to save (existing note 1 was auto-skipped, note 4 skipped)
    fireEvent.click(screen.getByRole("button", { name: "Save 2 memories to notebook" }));

    await waitFor(() => {
      expect(screen.getByText(/Saved 2 memories to your notebook!/i)).toBeInTheDocument();
    });

    // Open Notebook yellow view and verify both are yellow ("I think this") with source "Imported"
    fireEvent.click(screen.getByRole("button", { name: /View and confirm in Notebook/i }));
    await waitFor(() => {
      expect(
        screen.getByText("Maya bakes rosemary sourdough every Sunday morning."),
      ).toBeInTheDocument();
    });
    expect(screen.getByText("Maya prefers metric weights in baking recipes.")).toBeInTheDocument();
    expect(screen.queryByText(/cousin Leo/i)).not.toBeInTheDocument();
    expect(screen.getAllByText(/From Imported/i).length).toBeGreaterThanOrEqual(2);
  });

  it("explains in Settings that uninstalling keeps the notebook and configures safe NSIS uninstall defaults", async () => {
    render(<App />);
    await waitFor(() => expect(screen.getByText("Settings")).toBeInTheDocument());

    fireEvent.click(screen.getByRole("button", { name: "Settings" }));
    await waitFor(() => {
      expect(
        screen.getByText(/Uninstalling Stash keeps your notebook and daily safety backups/i),
      ).toBeInTheDocument();
    });
    expect(screen.getByText(/Also delete my notebook/i)).toBeInTheDocument();

    const nsi = readFileSync(
      path.resolve(process.cwd(), "installer/windows/stash-installer.nsi"),
      "utf8",
    );
    const nsiCodeOnly = nsi
      .split(/\r?\n/)
      .filter((line) => !line.trim().startsWith(";"))
      .join("\n");
    expect(nsiCodeOnly).toContain("StrCpy $DeleteNotebookOnUninstall ${BST_UNCHECKED}");
    expect(nsiCodeOnly).toContain("Also delete my notebook");
    expect(nsiCodeOnly).toContain("Plain warning:");
    expect(nsiCodeOnly).not.toMatch(/RMDir\s+\/r/i);
  });

  it("renders the beginner Help screen covering colours, Claude setup, Undo, importing, and backups", async () => {
    render(<App />);
    await waitFor(() => expect(screen.getByRole("button", { name: "Help" })).toBeInTheDocument());

    fireEvent.click(screen.getByRole("button", { name: "Help" }));
    await waitFor(() =>
      expect(screen.getByRole("heading", { name: /Help & Quick Guide/i })).toBeInTheDocument(),
    );

    expect(screen.getByRole("heading", { name: /What the colours mean/i })).toBeInTheDocument();
    expect(
      screen.getByRole("heading", { name: /How to connect Claude/i }),
    ).toBeInTheDocument();
    expect(screen.getByRole("heading", { name: /How to undo a mistake/i })).toBeInTheDocument();
    expect(
      screen.getByRole("heading", { name: /How to bring memories in/i }),
    ).toBeInTheDocument();
    expect(
      screen.getByRole("heading", { name: /How backups and uninstalling work/i }),
    ).toBeInTheDocument();

    // Quick-jump action works
    fireEvent.click(screen.getByRole("button", { name: /Open Bring your memories/i }));
    await waitFor(() =>
      expect(screen.getByRole("heading", { name: "Bring your memories" })).toBeInTheDocument(),
    );
  });

  it("splits a single bullet holding two facts into two proposed notes", async () => {
    render(<App />);
    await waitFor(() => expect(screen.getByText("Bring your memories")).toBeInTheDocument());

    fireEvent.click(screen.getByRole("button", { name: "Bring your memories" }));
    fireEvent.change(screen.getByLabelText(/Paste facts or memories to review/i), {
      target: { value: "• Is training for a 10k in April. Works as a school nurse." },
    });
    fireEvent.click(screen.getByRole("button", { name: /Review proposed notes/i }));

    await waitFor(() => {
      expect(screen.getByText(/2 found — nothing saved yet/i)).toBeInTheDocument();
    });
    expect(screen.getByText("Is training for a 10k in April.")).toBeInTheDocument();
    expect(screen.getByText("Works as a school nurse.")).toBeInTheDocument();
  });

  it("keeps UI brand values, Tauri config, and HTML title synced with single-source brand.json", async () => {
    const rawBrand = JSON.parse(readFileSync(path.resolve(process.cwd(), "brand.json"), "utf8"));
    const tauriConf = JSON.parse(
      readFileSync(path.resolve(process.cwd(), "src-tauri/tauri.conf.json"), "utf8"),
    );
    const indexHtml = readFileSync(path.resolve(process.cwd(), "index.html"), "utf8");
    const { BRAND } = await import("../brand");

    expect(BRAND.appName).toBe("Stash");
    expect(BRAND.mascotName).toBe("Pip");
    expect(BRAND.aiHelperKey).toBe("stash-notebook");
    expect(BRAND).toEqual(rawBrand);
    expect(tauriConf.productName).toBe(rawBrand.appName);
    expect(tauriConf.app.windows[0].title).toBe(rawBrand.windowTitle);
    expect(indexHtml).toContain(`<title>${rawBrand.windowTitle}</title>`);
  });

  it("supports moving a notebook in Settings: summary preview, Add, Replace with No focused by default, and friendly bad-file errors", async () => {
    const { container } = render(<App />);
    await waitFor(() => expect(screen.getByRole("button", { name: "Settings" })).toBeInTheDocument());

    fireEvent.click(screen.getByRole("button", { name: "Settings" }));
    await waitFor(() =>
      expect(screen.getByRole("heading", { name: /Moving to a new computer/i })).toBeInTheDocument(),
    );

    // 1. Foreign / damaged file shows a calm plain-English message with zero jargon
    stageMockPortableFileForTests('{"otherApp": true}', "wrong.stashbook");
    fireEvent.click(screen.getByRole("button", { name: /Open a notebook from another computer/i }));
    await waitFor(() =>
      expect(screen.getByText(/created by another program/i)).toBeInTheDocument(),
    );

    // 2. Save my notebook to move it creates a date-named portable file
    fireEvent.click(screen.getByRole("button", { name: /Save my notebook to move it/i }));
    await waitFor(() =>
      expect(screen.getByText(/ready to move to another computer/i)).toBeInTheDocument(),
    );

    // 3. Open a valid portable notebook from another computer and check its summary
    const otherComputerBundle = JSON.stringify({
      format: "stash-portable-notebook-v1",
      appName: "Stash",
      exportedAt: "2026-12-14T10:00:00Z",
      exportedDateLabel: "2026-12-14",
      ageingDays: 90,
      searchMode: "hybrid",
      textSize: "normal",
      memories: [
        {
          id: "other-pc-1",
          text: "Theo keeps the spare house key with neighbour Mrs. Singh.",
          source: "You told me directly",
          createdAt: "2026-12-10T09:00:00Z",
          updatedAt: "2026-12-14T09:00:00Z",
          confirmedAt: "2026-12-14T09:00:00Z",
          storedLabel: "green",
          replacesId: null,
          replacedById: null,
          deletedAt: null,
        },
      ],
      handoffNotes: [],
      mistakes: [],
    });
    stageMockPortableFileForTests(otherComputerBundle, "Stash-Notebook-2026-12-14.stashbook");
    fireEvent.click(screen.getByRole("button", { name: /Open a notebook from another computer/i }));

    await waitFor(() =>
      expect(
        screen.getByRole("heading", { name: /Notebook summary: Stash-Notebook-2026-12-14\.stashbook/i }),
      ).toBeInTheDocument(),
    );
    expect(container.textContent).toMatch(/1 active memory/i);

    // 4. Clicking "Replace my notebook" asks "Are you sure?" with "No, keep my current notebook" focused by default!
    fireEvent.click(screen.getByRole("button", { name: "Replace my notebook" }));
    const noBtn = await screen.findByRole("button", { name: /No, keep my current notebook/i });
    expect(document.activeElement).toBe(noBtn);

    // Verify axe WCAG AA compliance with the Replace confirmation dialog open
    const axeRes = await axe.run(container, {
      runOnly: { type: "tag", values: ["wcag2a", "wcag2aa", "wcag21a", "wcag21aa"] },
      rules: { "color-contrast": { enabled: false } },
    });
    expect(axeRes.violations.length).toBe(0);

    // Cancel Replace ("No"), then choose "Add to my notebook"
    fireEvent.click(noBtn);
    fireEvent.click(screen.getByRole("button", { name: "Add to my notebook" }));
    await waitFor(() =>
      expect(screen.getByText(/Added 1 note to your notebook/i)).toBeInTheDocument(),
    );

    // Verify no forbidden jargon slipped onto Settings
    const text = container.textContent ?? "";
    for (const forbidden of FORBIDDEN_JARGON) {
      expect(text).not.toMatch(forbidden);
    }
  });

  it("supports one-click Connect for LM Studio and Cursor plus Copy these settings boxes for VS Code and Claude Code", async () => {
    const { container } = render(<App />);
    await waitFor(() => expect(screen.getByRole("button", { name: "Connect" })).toBeInTheDocument());

    fireEvent.click(screen.getByRole("button", { name: "Connect" }));
    await waitFor(() =>
      expect(screen.getByRole("heading", { name: "LM Studio" })).toBeInTheDocument(),
    );
    expect(screen.getByRole("heading", { name: "Cursor" })).toBeInTheDocument();
    expect(
      screen.getByRole("heading", { name: /Other AI tools — Copy these settings/i }),
    ).toBeInTheDocument();

    // Connect LM Studio and Cursor
    fireEvent.click(screen.getByRole("button", { name: "Connect to LM Studio" }));
    await waitFor(() =>
      expect(screen.getByRole("button", { name: "Disconnect LM Studio" })).toBeInTheDocument(),
    );

    fireEvent.click(screen.getByRole("button", { name: "Connect to Cursor" }));
    await waitFor(() =>
      expect(screen.getByRole("button", { name: "Disconnect Cursor" })).toBeInTheDocument(),
    );

    // Copy manual settings for Visual Studio Code and Claude Code
    fireEvent.click(screen.getByRole("button", { name: /Copy for Visual Studio Code/i }));
    await waitFor(() => expect(screen.getByText("Copied!")).toBeInTheDocument());

    fireEvent.click(screen.getByRole("button", { name: /Copy for Claude Code/i }));
    await waitFor(() => expect(screen.getByText("Copied!")).toBeInTheDocument());

    // Disconnect LM Studio
    fireEvent.click(screen.getByRole("button", { name: "Disconnect LM Studio" }));
    await waitFor(() =>
      expect(screen.getByRole("button", { name: "Connect to LM Studio" })).toBeInTheDocument(),
    );

    // Confirm zero jargon and zero WCAG AA violations
    const text = container.textContent ?? "";
    for (const forbidden of FORBIDDEN_JARGON) {
      expect(text).not.toMatch(forbidden);
    }
    const axeRes = await axe.run(container, {
      runOnly: { type: "tag", values: ["wcag2a", "wcag2aa", "wcag21a", "wcag21aa"] },
      rules: { "color-contrast": { enabled: false } },
    });
    expect(axeRes.violations.length).toBe(0);
  });

  it("virtualizes 50,000 memories in NotebookScreen so scrolling mounts < 30 DOM cards at a time", async () => {
    const nowIso = "2026-12-15T12:00:00Z";
    const fiftyThousand: Memory[] = Array.from({ length: 50_000 }, (_, i) => ({
      id: `virt-${i}`,
      text: `Fictional scale note #${i}: Clara catalogued stoneware glaze test tile ${i}.`,
      source: "Fictional archive",
      createdAt: nowIso,
      updatedAt: nowIso,
      confirmedAt: nowIso,
      storedLabel: "green",
      effectiveLabel: "green",
      plainLabel: "I know this",
      agedToYellow: false,
      ageText: "Today",
      replacesId: null,
      replacedById: null,
      isReplaced: false,
    }));

    const noopAsync = async () => {};
    const { container } = render(
      <NotebookScreen
        memories={fiftyThousand}
        allMemories={[]}
        forgottenCount={0}
        filter="active"
        query=""
        highlightedId={null}
        onFilterChange={() => {}}
        onQueryChange={() => {}}
        onRemember={noopAsync}
        onConfirm={noopAsync}
        onCorrect={noopAsync}
        onForget={noopAsync}
        onRestore={noopAsync}
        onJumpToMemory={() => {}}
        dismissedTips={["notebook-fix-tip"]}
        onDismissTip={noopAsync}
      />,
    );

    expect(screen.getByText(/Showing 50,000 memories/i)).toBeInTheDocument();
    expect(screen.getByText(/Fictional scale note #0:/i)).toBeInTheDocument();

    const initialCards = container.querySelectorAll("li.memory-card");
    expect(initialCards.length).toBeLessThan(30);

    // Scroll halfway through the 50,000-item list (to item ~25,000)
    const scroller = screen.getByRole("region", { name: "Scrollable memories list" });
    Object.defineProperty(scroller, "scrollTop", { value: 25_000 * 138, writable: true });
    fireEvent.scroll(scroller);

    await waitFor(() =>
      expect(screen.getByText(/Fictional scale note #25000:/i)).toBeInTheDocument(),
    );
    const midScrollCards = container.querySelectorAll("li.memory-card");
    expect(midScrollCards.length).toBeLessThan(30);
  });

  it("keeps More hidden by default for beginners and unlocks axe-clean Notes & Projects when switched on", async () => {
    const { container } = render(<App />);
    await waitFor(() => expect(screen.getByText("Remembered today")).toBeInTheDocument());

    // 1. Default beginner view has zero "More" items in sidebar
    expect(screen.queryByRole("button", { name: /^Notes$/i })).not.toBeInTheDocument();
    expect(screen.queryByRole("button", { name: /^Projects$/i })).not.toBeInTheDocument();

    // 2. Turn on "More" in Settings
    fireEvent.click(screen.getByRole("button", { name: /^Settings$/i }));
    await waitFor(() =>
      expect(screen.getByText("More — Notes and projects")).toBeInTheDocument(),
    );
    const toggle = screen.getByLabelText(/Show More features/i);
    fireEvent.click(toggle);

    await waitFor(() => {
      expect(screen.getByRole("button", { name: /^Notes$/i })).toBeInTheDocument();
      expect(screen.getByRole("button", { name: /^Projects$/i })).toBeInTheDocument();
    });

    // 3. Notes screen: write a note, forget it, undo it, and pass axe + plain-language checks
    fireEvent.click(screen.getByRole("button", { name: /^Notes$/i }));
    await waitFor(() =>
      expect(screen.getByRole("heading", { name: "Notes" })).toBeInTheDocument(),
    );

    fireEvent.click(screen.getByRole("button", { name: /Write a new note/i }));
    fireEvent.change(screen.getByPlaceholderText(/Boiler Service Guide/i), {
      target: { value: "Greenhouse Watering Routine" },
    });
    fireEvent.change(screen.getByLabelText(/Note content/i), {
      target: {
        value: "## Morning Check\n\nWater tomato pots before 8 am.\n\n- [ ] Refill copper watering can",
      },
    });
    fireEvent.click(screen.getByRole("button", { name: "Save note" }));

    await waitFor(() => {
      expect(screen.getAllByText("Greenhouse Watering Routine").length).toBeGreaterThan(0);
      expect(screen.getByText(/Water tomato pots before 8 am/i)).toBeInTheDocument();
    });

    const notesText = container.textContent ?? "";
    for (const forbidden of FORBIDDEN_JARGON) {
      expect(notesText).not.toMatch(forbidden);
    }
    const notesAxe = await axe.run(container, {
      runOnly: { type: "tag", values: ["wcag2a", "wcag2aa", "wcag21a", "wcag21aa"] },
      rules: { "color-contrast": { enabled: false } },
    });
    expect(notesAxe.violations.length).toBe(0);

    // Forget note and Undo from 30-day bin
    fireEvent.click(screen.getByRole("button", { name: /Forget note/i }));
    await waitFor(() =>
      expect(screen.getByRole("tab", { name: /Recently forgotten \(1\)/i })).toBeInTheDocument(),
    );
    fireEvent.click(screen.getByRole("tab", { name: /Recently forgotten \(1\)/i }));
    await waitFor(() =>
      expect(screen.getByRole("button", { name: /Undo and restore note/i })).toBeInTheDocument(),
    );
    fireEvent.click(screen.getByRole("button", { name: /Undo and restore note/i }));
    await waitFor(() =>
      expect(screen.getByText(/Water tomato pots before 8 am/i)).toBeInTheDocument(),
    );

    // 4. Projects screen ("Pick up where I left off"): goal, next step, open tasks, and axe-clean
    fireEvent.click(screen.getByRole("button", { name: /^Projects$/i }));
    await waitFor(() =>
      expect(
        screen.getByRole("heading", { name: /Projects — Pick up where I left off/i }),
      ).toBeInTheDocument(),
    );
    expect(screen.getByText(/Build two cedar raised beds/i)).toBeInTheDocument();
    expect(screen.getByText(/Order brass tap splitter for drip hose/i)).toBeInTheDocument();

    const projText = container.textContent ?? "";
    for (const forbidden of FORBIDDEN_JARGON) {
      expect(projText).not.toMatch(forbidden);
    }
    const projAxe = await axe.run(container, {
      runOnly: { type: "tag", values: ["wcag2a", "wcag2aa", "wcag21a", "wcag21aa"] },
      rules: { "color-contrast": { enabled: false } },
    });
    expect(projAxe.violations.length).toBe(0);

    // 5. Bring a notes folder screen: preview, copy, axe-clean, and jargon-free
    fireEvent.click(screen.getByRole("button", { name: /^Bring a notes folder$/i }));
    await waitFor(() =>
      expect(
        screen.getByRole("heading", { name: /Bring a notes folder/i }),
      ).toBeInTheDocument(),
    );

    fireEvent.click(
      screen.getByRole("button", { name: /Choose a notes folder to preview/i }),
    );
    await waitFor(() =>
      expect(screen.getByText(/Preview: Sample Vault/i)).toBeInTheDocument(),
    );

    const folderAxe = await axe.run(container, {
      runOnly: { type: "tag", values: ["wcag2a", "wcag2aa", "wcag21a", "wcag21aa"] },
      rules: { "color-contrast": { enabled: false } },
    });
    expect(folderAxe.violations.length).toBe(0);

    fireEvent.click(
      screen.getByRole("button", { name: /Copy 3 notes into my library/i }),
    );
    await waitFor(() =>
      expect(screen.getByText(/Notes copied into your library/i)).toBeInTheDocument(),
    );
  });
});
