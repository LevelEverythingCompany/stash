import { fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import axe from "axe-core";
import { beforeEach, describe, expect, it } from "vitest";
import App from "../App";
import { resetMockStateForTests, stashApi } from "../api/stashApi";

const FORBIDDEN_JARGON = [/\bMCP\b/i, /\btoken\b/i, /\bembedding\b/i, /\bsuperseded\b/i, /\bJSON\b/i, /\bSQLite\b/i, /\bAPI key\b/i];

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

describe("Round 6: Your AI team, Proof board and Checks", () => {
  beforeEach(async () => {
    resetMockStateForTests();
    await stashApi.updateShowMore(true);
  });

  it("stays hidden for beginners until More is switched on", async () => {
    await stashApi.updateShowMore(false);
    render(<App />);
    await waitFor(() => expect(screen.getByText("Remembered today")).toBeInTheDocument());
    expect(screen.queryByRole("button", { name: /^Your AI team$/ })).not.toBeInTheDocument();
    expect(screen.queryByRole("button", { name: /^Proof board$/ })).not.toBeInTheDocument();
  });

  it("shows who's on with self-reported names, lets you reply, and is plain and accessible", async () => {
    const { container } = render(<App />);
    fireEvent.click(await screen.findByRole("button", { name: /^Your AI team$/ }));
    await screen.findByRole("heading", { name: "Your AI team" });

    expect(await screen.findByText(/A helper that says it is Claude Desktop/)).toBeInTheDocument();
    expect(screen.getByText(/helpers can't give each other orders in your name/i)).toBeInTheDocument();
    await expectPlainAndAccessible(container);

    fireEvent.click(screen.getByRole("button", { name: /That's right/ }));
    await waitFor(() => expect(screen.queryByRole("button", { name: /That's right/ })).not.toBeInTheDocument());

    fireEvent.click(screen.getByRole("button", { name: /Fence posts/ }));
    expect(await screen.findByText(/Which supplier did you prefer/)).toBeInTheDocument();
    fireEvent.change(screen.getByLabelText("Your reply"), { target: { value: "Go with the cheaper one." } });
    fireEvent.click(screen.getByRole("button", { name: "Send reply" }));
    expect(await screen.findByText("Go with the cheaper one.")).toBeInTheDocument();
    await expectPlainAndAccessible(container);

    const firstRemove = screen.getAllByRole("button", { name: "Remove" })[0];
    fireEvent.click(firstRemove);
    const removedSection = await screen.findByRole("region", { name: "Recently removed messages" });
    fireEvent.click(within(removedSection).getByRole("button", { name: /Undo/ }));
    await waitFor(() =>
      expect(screen.queryByRole("region", { name: "Recently removed messages" })).not.toBeInTheDocument(),
    );
  });

  it("lets only you confirm a helper's verdict or suggested rule on the Proof board", async () => {
    const { container } = render(<App />);
    fireEvent.click(await screen.findByRole("button", { name: /^Proof board$/ }));
    await screen.findByRole("heading", { name: "Proof board" });
    const waiting = await screen.findByRole("region", { name: "Waiting for you" });
    expect(within(waiting).getByText(/The garden tap is frost-proof/)).toBeInTheDocument();
    expect(within(waiting).getByText(/Never stain the fence in direct sun/)).toBeInTheDocument();
    await expectPlainAndAccessible(container);

    fireEvent.click(within(waiting).getByRole("button", { name: "Yes, it's proven" }));
    fireEvent.click(await screen.findByRole("button", { name: "Make it a rule" }));
    await waitFor(() => expect(screen.queryByRole("region", { name: "Waiting for you" })).not.toBeInTheDocument());
    expect(screen.getByRole("heading", { name: "Proven" })).toBeInTheDocument();
    const claims = await stashApi.listClaims();
    expect(claims[0].status).toBe("proven");
    const rules = await stashApi.listDoNots();
    expect(rules[0].status).toBe("active");
  });

  it("lists things that might be out of date and lets you mark one fine", async () => {
    const { container } = render(<App />);
    fireEvent.click(await screen.findByRole("button", { name: /^Checks$/ }));
    await screen.findByRole("heading", { name: /Checks — what might be out of date/ });
    expect(await screen.findByText(/The plumber is coming next week/)).toBeInTheDocument();
    await expectPlainAndAccessible(container);
    fireEvent.click(screen.getByRole("button", { name: "It's fine" }));
    expect(await screen.findByText(/Nothing looks out of date/)).toBeInTheDocument();
  });

  it("clears the team when you delete everything", async () => {
    await stashApi.deleteEverything();
    expect(await stashApi.listHelpers()).toEqual([]);
    expect(await stashApi.listMessages()).toEqual([]);
    expect(await stashApi.listClaims()).toEqual([]);
    expect(await stashApi.listDoNots()).toEqual([]);
  });
});
