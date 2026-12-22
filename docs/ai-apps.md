# Desktop AI App Connections on Windows

Research date: **December 15, 2026** (all sources read on December 15, 2026 from official public documentation).

This note records which desktop AI applications on Windows can launch our local `stash-mcp` helper over standard input/output (`stdio`) today, how each app stores its settings, which two apps we added as one-click connections alongside Claude Desktop, and why the remaining tools use a safe **"Copy these settings"** box instead.

---

## Candidate comparison table

| AI App | Beginner-friendly Windows desktop UI? | Local `stdio` helper support? | Documented Windows config location & format | Integration chosen | Official documentation source (read 2026-12-15) |
| --- | --- | --- | --- | --- | --- |
| **Claude Desktop** | Yes — point-and-click chat app | Yes | `%APPDATA%\Claude\claude_desktop_config.json` with top-level `"mcpServers"` object | **One-click Connect** (already built; preserved) | [Model Context Protocol — For Claude Desktop Users](https://modelcontextprotocol.io/quickstart/user) (read 2026-12-15) |
| **LM Studio** | Yes — point-and-click desktop chat app for private local models (no terminal needed) | Yes | `%USERPROFILE%\.lmstudio\mcp.json` with top-level `"mcpServers"` object | **One-click Connect (Added #1)** | [LM Studio Docs — MCP (`mcp.json`)](https://lmstudio.ai/docs/app/plugins/mcp) (read 2026-12-15) |
| **Cursor** | Yes — standalone Windows desktop app with a single stable user-wide file | Yes | `%USERPROFILE%\.cursor\mcp.json` with top-level `"mcpServers"` object | **One-click Connect (Added #2)** | [Cursor Docs — Model Context Protocol](https://docs.cursor.com/context/model-context-protocol) (read 2026-12-15) |
| **Visual Studio Code (Copilot Chat)** | Developer code editor with multiple config scopes | Yes | User config `%APPDATA%\Code\User\mcp.json` uses top-level `"servers"` (plus `"inputs"`), while Copilot portable config uses `"mcpServers"` in `%USERPROFILE%\.copilot\mcp-config.json` or workspace `.vscode\mcp.json` | **"Copy these settings" box** with plain 3-step guide | [VS Code Docs — Use MCP servers in VS Code](https://code.visualstudio.com/docs/copilot/customization/mcp-servers) (read 2026-12-15) |
| **Claude Code** | No — command-line terminal tool | Yes | Global state/settings in `%USERPROFILE%\.claude.json` or per-folder `.mcp.json`; official docs recommend `claude mcp add` CLI rather than external edits | **"Copy these settings" box** with plain 3-step guide | [Claude Code Docs — Connect Claude Code to tools via MCP](https://code.claude.com/docs/en/mcp) (read 2026-12-15) |
| **ChatGPT** | Yes — web/desktop chat app | Not directly to a local `stdio` process without a remote HTTPS connector | No local `stdio` config file | **3 picture-led steps + Copy starter note** (no public tunnel required) | [OpenAI Help — Connectors & Custom Instructions](https://help.openai.com/) (checked in Launch Decision Pack) |

---

## Why we chose LM Studio and Cursor for one-click Connect

1. **LM Studio** gives privacy-conscious beginners a friendly desktop chat window that runs local AI models completely offline on Windows, and it documents a single user-wide `%USERPROFILE%\.lmstudio\mcp.json` file with the exact same `"mcpServers"` structure as Claude Desktop.
2. **Cursor** is a widely used desktop AI app on Windows with a single, stable, documented user-wide `%USERPROFILE%\.cursor\mcp.json` file using the exact same `"mcpServers"` structure.

### Documented schema shared by Claude Desktop, LM Studio, and Cursor

```json
{
  "mcpServers": {
    "stash-notebook": {
      "command": "C:\\Program Files\\Stash\\stash-mcp.exe",
      "args": []
    }
  }
}
```

---

## Why Visual Studio Code and Claude Code use "Copy these settings"

- **Visual Studio Code:** Official VS Code documentation supports both editor-managed user files (`"servers"` top-level key with `"type": "stdio"`) and workspace/Copilot files (`"mcpServers"`), plus a built-in `Chat: Open Customizations` command palette flow. Rather than guessing which scope a developer prefers, the Connect screen provides a one-click **Copy these settings for Visual Studio Code** button and three plain steps.
- **Claude Code:** Claude Code is a terminal agent whose `%USERPROFILE%\.claude.json` file also stores internal CLI state and project overrides. Anthropic's official documentation recommends registering local `stdio` helpers through `claude mcp add --transport stdio --scope user ...`, so the Connect screen copies that exact setup line safely to the clipboard.

---

## Non-negotiable safety rules enforced for every one-click app

Every one-click connector (**Claude Desktop**, **LM Studio**, and **Cursor**) shares the exact same safety engine in `crates/stash-core/src/connect.rs`:

1. **Distinctive helper key:** Registers under our brand `aiHelperKey` (`"stash-notebook"` today), never `"stash"`.
2. **Strict ownership check (`is_our_entry`):** An entry is treated as ours **only** when its `"command"` file stem is `stash-mcp`. Any unrelated helper — even one named `"stash"` or `"stash-notebook"` that runs another program — is **never** modified, overwritten, or removed.
3. **Backup before every write:** Before changing an existing config file, we copy it to `<name>.backup-YYYYMMDD-HHMMSS.json` in the same folder.
4. **Never overwrite damaged files:** If an existing config file contains malformed text or an unexpected top-level structure, we stop immediately with a plain-English message and leave the file untouched.
5. **Startup health check first:** Clicking Connect verifies that the app's folder exists on the computer and that `stash-mcp` starts and answers a local `ping` cleanly before writing anything.
