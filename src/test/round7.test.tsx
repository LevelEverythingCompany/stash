import { fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import axe from "axe-core";
import { beforeEach, describe, expect, it } from "vitest";
import App from "../App";
import { resetMockStateForTests, stashApi } from "../api/stashApi";

const FORBIDDEN_JARGON = [/\bMCP\b/i, /\btoken\b/i, /\bembedding\b/i, /\bsuperseded\b/i, /\bJSON\b/i, /\bSQLite\b/i, /\bAPI key\b/i, /\bredaction\b/i];

async function expectPlainAndAccessible(container: HTMLElement) {
  const text = container.textContent ?? "";
  for (const forbidden of FORBIDDEN_JARGON) {
    expect(text).not.toMatch(forbidden);
  }
  const res = await axe.run(container, {
    runOnly: { type: "tag", values: ["wcag2a", "wcag2aa", "wcag21a", "wcag21aa"] },
    rules: { "color-contrast": { enabled: false } },
  });
  expect(res.violations.map((v) => v.id)).toEqual([]);
}

describe("Round 7: Capture, Skills and privacy labels", () => {
  beforeEach(async () => {
    resetMockStateForTests();
    await stashApi.updateShowMore(true);
  });

  it("keeps Capture and Skills behind More for beginners", async () => {
    await stashApi.updateShowMore(false);
    render(<App />);
    await waitFor(() => expect(screen.getByText("Remembered today")).toBeInTheDocument());
    expect(screen.queryByRole("button", { name: /^Capture$/ })).not.toBeInTheDocument();
    expect(screen.queryByRole("button", { name: /^Skills$/ })).not.toBeInTheDocument();
  });

  it("explains capture in plain words, files on request and is accessible", async () => {
    const { container } = render(<App />);
    fireEvent.click(await screen.findByRole("button", { name: /^Capture$/ }));
    await screen.findByRole("heading", { name: /Capture/ });
    expect(screen.getByText(/never changes, moves or deletes your files/)).toBeInTheDocument();
    expect(screen.getByText(/Stash itself never goes online/)).toBeInTheDocument();
    await expectPlainAndAccessible(container);

    fireEvent.click(screen.getByRole("button", { name: /File now/ }));
    expect(await screen.findByText(/0 new, 0 new versions, 0 unchanged, 0 skipped/)).toBeInTheDocument();

    fireEvent.click(screen.getByRole("button", { name: /Choose a different folder/ }));
    expect(await screen.findByText(/Google Drive/)).toBeInTheDocument();
    fireEvent.click(screen.getByRole("button", { name: /Go back to the notebook's own Inbox folder/ }));
    await waitFor(() => expect(screen.queryByText(/Google Drive\\Stash inbox/)).not.toBeInTheDocument());
  });

  it("holds an AI's suggested skill until you approve it", async () => {
    const { container } = render(<App />);
    fireEvent.click(await screen.findByRole("button", { name: /^Skills$/ }));
    const waiting = await screen.findByRole("region", { name: /waiting for you/ });
    expect(within(waiting).getByText("garden-diary")).toBeInTheDocument();
    const active = screen.getByRole("region", { name: /Skills your AI can use/ });
    expect(within(active).queryByText("garden-diary")).not.toBeInTheDocument();
    expect(within(active).getByText("stash-notebook")).toBeInTheDocument();
    await expectPlainAndAccessible(container);

    fireEvent.click(within(waiting).getByRole("button", { name: "Approve" }));
    await waitFor(() => expect(screen.queryByRole("region", { name: /waiting for you/ })).not.toBeInTheDocument());
    expect(within(screen.getByRole("region", { name: /Skills your AI can use/ })).getByText("garden-diary")).toBeInTheDocument();
    const skills = await stashApi.listSkills();
    expect(skills.find((s) => s.name === "garden-diary")?.plainLabel).toBe("suggested by your AI, approved by you");
  });

  it("lets you write your own skill but not remove a built-in one", async () => {
    render(<App />);
    fireEvent.click(await screen.findByRole("button", { name: /^Skills$/ }));
    fireEvent.click(await screen.findByRole("button", { name: /New skill/ }));
    fireEvent.change(screen.getByLabelText(/Name/), { target: { value: "Bin Day" } });
    fireEvent.change(screen.getByLabelText(/When should your AI use it/), { target: { value: "Remind me which bin goes out." } });
    fireEvent.change(screen.getByLabelText(/The steps/), { target: { value: "Check the Bins note for this week's colour." } });
    fireEvent.click(screen.getByRole("button", { name: "Save skill" }));
    expect(await screen.findByText("bin-day")).toBeInTheDocument();
    await expect(stashApi.deleteSkill("stash-team")).rejects.toThrow(/Built-in skills/);
  });

  it("only you can change a note's privacy, and AI-style saves keep it", async () => {
    const doc = await stashApi.saveNote({ path: "Home/Alarm.md", title: "Alarm", body: "The fob is in the blue tin." });
    expect(doc.summary.privacy).toBe("normal");
    const marked = await stashApi.setNotePrivacy("Home/Alarm.md", "needs-redaction");
    expect(marked.summary.privacy).toBe("needs-redaction");
    const resaved = await stashApi.saveNote({ path: "Home/Alarm.md", body: "The fob is in the red tin." });
    expect(resaved.summary.privacy).toBe("needs-redaction");
    expect(await stashApi.countSecretsInText(`password: ${"Gr33n"}-kettle`)).toBeGreaterThan(0);
    expect(await stashApi.countSecretsInText("Change the password soon.")).toBe(0);
  });
});
