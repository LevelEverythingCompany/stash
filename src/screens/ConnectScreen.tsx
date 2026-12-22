import { useState } from "react";
import { AlertTriangle, Check, CheckCircle2, Copy, Plug, RefreshCw, ShieldCheck, Unplug } from "lucide-react";
import { sanitizePlainError } from "../api/stashApi";
import { BRAND } from "../brand";
import { PipMascot } from "../components/PipMascot";
import type { AiAppConnectionStatus, AiAppId, ClaudeConnectionStatus } from "../types";

interface ConnectScreenProps {
  claudeStatus: ClaudeConnectionStatus | null;
  aiAppStatuses?: AiAppConnectionStatus[];
  onConnectClaude: () => Promise<void>;
  onDisconnectClaude: () => Promise<void>;
  onConnectAiApp?: (appId: AiAppId) => Promise<void>;
  onDisconnectAiApp?: (appId: AiAppId) => Promise<void>;
  onRefreshStatus: () => Promise<void>;
  onCopyChatgptStarter: () => Promise<string>;
  onCopyManualSettings?: (targetApp: "vscode" | "claude_code") => Promise<string>;
  dismissedTips: string[];
  onDismissTip: (tipId: string) => Promise<void>;
}

function ChatGptStepPicture({ step }: { step: 1 | 2 | 3 }) {
  if (step === 1) {
    return (
      <svg viewBox="0 0 220 120" className="step-picture" role="img" aria-label="Illustration of opening Settings in ChatGPT">
        <rect x="4" y="4" width="212" height="112" rx="14" fill="#FAF7F1" stroke="#E4DAC8" strokeWidth="2" />
        <rect x="14" y="16" width="54" height="88" rx="8" fill="#EFE8DA" />
        <rect x="22" y="26" width="38" height="8" rx="4" fill="#C9BEAA" />
        <rect x="22" y="42" width="32" height="7" rx="3.5" fill="#D8CEBC" />
        <rect x="20" y="78" width="42" height="18" rx="6" fill="#2B6E57" />
        <text x="41" y="90" textAnchor="middle" fontSize="8.5" fontWeight="700" fill="#FFFFFF" fontFamily="system-ui, sans-serif">
          Settings
        </text>
        <rect x="80" y="20" width="124" height="80" rx="8" fill="#FFFFFF" stroke="#E4DAC8" strokeWidth="1.5" />
        <rect x="92" y="34" width="68" height="9" rx="4.5" fill="#EAE2D4" />
        <rect x="92" y="52" width="100" height="24" rx="7" fill="#E7F6EE" stroke="#2B9E68" strokeWidth="1.5" />
        <text x="142" y="67" textAnchor="middle" fontSize="9.5" fontWeight="700" fill="#1B6543" fontFamily="system-ui, sans-serif">
          Apps &amp; Connectors
        </text>
      </svg>
    );
  }
  if (step === 2) {
    return (
      <svg viewBox="0 0 220 120" className="step-picture" role="img" aria-label={`Illustration of adding a new connector or pasting ${BRAND.appName} starter notes in ChatGPT`}>
        <rect x="4" y="4" width="212" height="112" rx="14" fill="#FAF7F1" stroke="#E4DAC8" strokeWidth="2" />
        <rect x="18" y="18" width="184" height="84" rx="10" fill="#FFFFFF" stroke="#E4DAC8" strokeWidth="1.5" />
        <text x="32" y="37" fontSize="10" fontWeight="700" fill="#24221F" fontFamily="system-ui, sans-serif">
          Add {BRAND.appName} to ChatGPT
        </text>
        <rect x="32" y="46" width="156" height="22" rx="6" fill="#FAF7F1" stroke="#D6C8B2" />
        <text x="42" y="60" fontSize="8.5" fill="#595249" fontFamily="system-ui, sans-serif">
          Personalize → Custom instructions
        </text>
        <rect x="32" y="75" width="96" height="18" rx="6" fill="#2B6E57" />
        <text x="80" y="87" textAnchor="middle" fontSize="8.5" fontWeight="700" fill="#FFFFFF" fontFamily="system-ui, sans-serif">
          Paste {BRAND.appName} notes
        </text>
      </svg>
    );
  }
  return (
    <svg viewBox="0 0 220 120" className="step-picture" role="img" aria-label="Illustration of ChatGPT replying with honest trust labels">
      <rect x="4" y="4" width="212" height="112" rx="14" fill="#FAF7F1" stroke="#E4DAC8" strokeWidth="2" />
      <rect x="74" y="16" width="128" height="26" rx="10" fill="#EFE8DA" />
      <text x="84" y="32" fontSize="8.5" fill="#24221F" fontFamily="system-ui, sans-serif">
        Continue my garden plan
      </text>
      <rect x="18" y="50" width="174" height="52" rx="10" fill="#FFFFFF" stroke="#B8E3CB" strokeWidth="1.5" />
      <rect x="28" y="58" width="64" height="15" rx="7.5" fill="#E7F6EE" />
      <text x="60" y="68.5" textAnchor="middle" fontSize="8" fontWeight="700" fill="#1B6543" fontFamily="system-ui, sans-serif">
        I know this
      </text>
      <text x="28" y="87" fontSize="8.2" fill="#24221F" fontFamily="system-ui, sans-serif">
        You&apos;re planting cherry tomatoes
      </text>
      <text x="28" y="97" fontSize="8.2" fill="#595249" fontFamily="system-ui, sans-serif">
        and basil in two cedar beds!
      </text>
    </svg>
  );
}

export function ConnectScreen({
  claudeStatus,
  aiAppStatuses,
  onConnectClaude,
  onDisconnectClaude,
  onConnectAiApp,
  onDisconnectAiApp,
  onRefreshStatus,
  onCopyChatgptStarter,
  onCopyManualSettings,
  dismissedTips,
  onDismissTip,
}: ConnectScreenProps) {
  const [busyApp, setBusyApp] = useState<string | null>(null);
  const [errorMsg, setErrorMsg] = useState<string | null>(null);
  const [copiedNote, setCopiedNote] = useState(false);
  const [starterPreview, setStarterPreview] = useState<string | null>(null);
  const [copiedManualTarget, setCopiedManualTarget] = useState<"vscode" | "claude_code" | null>(
    null,
  );

  const fallbackClaude: AiAppConnectionStatus = {
    appId: "claude_desktop",
    appName: "Claude Desktop",
    shortName: "Claude",
    subtitle:
      "Connect with one click so Claude can read, remember, and check your notebook automatically.",
    connected: claudeStatus?.connected ?? false,
    installed: claudeStatus?.claudeInstalled ?? true,
    backupCreated: claudeStatus?.backupCreated ?? false,
    statusMessage:
      claudeStatus?.statusMessage ??
      "Connect with one click so Claude can read, remember, and check your notebook automatically.",
    aiHelperReady: claudeStatus?.aiHelperReady ?? true,
    aiHelperMessage: claudeStatus?.aiHelperMessage ?? null,
  };

  const apps: AiAppConnectionStatus[] =
    aiAppStatuses && aiAppStatuses.length > 0 ? aiAppStatuses : [fallbackClaude];

  const anyConnected = apps.some((a) => a.connected);
  const aiHelperReady = apps[0]?.aiHelperReady ?? claudeStatus?.aiHelperReady ?? true;
  const aiHelperMessage = apps[0]?.aiHelperMessage ?? claudeStatus?.aiHelperMessage;

  async function handleConnectApp(app: AiAppConnectionStatus) {
    setBusyApp(app.appId);
    setErrorMsg(null);
    try {
      if (app.appId === "claude_desktop" && !onConnectAiApp) {
        await onConnectClaude();
      } else if (onConnectAiApp) {
        await onConnectAiApp(app.appId);
      } else {
        await onConnectClaude();
      }
    } catch (err) {
      setErrorMsg(sanitizePlainError(err));
    } finally {
      setBusyApp(null);
    }
  }

  async function handleDisconnectApp(app: AiAppConnectionStatus) {
    setBusyApp(app.appId);
    setErrorMsg(null);
    try {
      if (app.appId === "claude_desktop" && !onDisconnectAiApp) {
        await onDisconnectClaude();
      } else if (onDisconnectAiApp) {
        await onDisconnectAiApp(app.appId);
      } else {
        await onDisconnectClaude();
      }
    } catch (err) {
      setErrorMsg(sanitizePlainError(err));
    } finally {
      setBusyApp(null);
    }
  }

  async function handleRecheck() {
    setBusyApp("refresh");
    setErrorMsg(null);
    try {
      await onRefreshStatus();
    } catch (err) {
      setErrorMsg(sanitizePlainError(err));
    } finally {
      setBusyApp(null);
    }
  }

  async function handleCopyStarter() {
    const text = await onCopyChatgptStarter();
    setStarterPreview(text);
    try {
      await navigator.clipboard.writeText(text);
    } catch {
      // Clipboard API may be unavailable in headless tests; preview box stays visible to copy.
    }
    setCopiedNote(true);
    setTimeout(() => setCopiedNote(false), 3000);
  }

  async function handleCopyManual(target: "vscode" | "claude_code") {
    if (!onCopyManualSettings) return;
    try {
      const snippet = await onCopyManualSettings(target);
      try {
        await navigator.clipboard.writeText(snippet);
      } catch {
        // Headless test environments may not implement navigator.clipboard
      }
      setCopiedManualTarget(target);
      setTimeout(() => {
        setCopiedManualTarget((cur) => (cur === target ? null : cur));
      }, 3000);
    } catch (err) {
      setErrorMsg(sanitizePlainError(err));
    }
  }

  const showConnectTip = !dismissedTips.includes("connect-first-line");

  return (
    <div className="screen-stack">
      <header className="screen-header">
        <div>
          <h1>Connect your AI</h1>
          <p className="subtitle">
            Let your favorite AI open your private {BRAND.appName} notebook so you never have to
            repeat yourself — and so it always tells you what it knows, thinks, or doesn&apos;t know
            yet.
          </p>
        </div>
        <PipMascot mood={anyConnected ? "proud" : "happy"} size={68} />
      </header>

      {errorMsg && (
        <div className="warning-banner" role="alert">
          <span>{errorMsg}</span>
        </div>
      )}

      {!aiHelperReady && (
        <div className="warning-banner" role="alert">
          <AlertTriangle size={17} aria-hidden="true" />
          <div>
            <strong>AI helper could not start:</strong>{" "}
            {aiHelperMessage ??
              `The AI connection could not start right now. Please reopen ${BRAND.appName} and try again.`}
          </div>
          <button
            type="button"
            className="btn btn-ghost btn-sm"
            disabled={busyApp !== null}
            onClick={handleRecheck}
          >
            Try again
          </button>
        </div>
      )}

      {/* One-click safe desktop AI apps: Claude Desktop, LM Studio, Cursor */}
      {apps.map((app) => {
        const isBusy = busyApp === app.appId || busyApp === "refresh";
        const headingId = `connect-${app.appId}-heading`;
        return (
          <section key={app.appId} className="panel-card connect-card" aria-labelledby={headingId}>
            <div className="connect-header">
              <div>
                <div className="connect-title-row">
                  <h2 id={headingId}>{app.appName}</h2>
                  {app.connected ? (
                    <span className="connected-pill">
                      <CheckCircle2 size={15} aria-hidden="true" />
                      Connected
                    </span>
                  ) : !app.installed ? (
                    <span className="trust-badge trust-yellow">
                      {app.shortName} not installed yet
                    </span>
                  ) : (
                    <span className="trust-badge trust-grey">Not connected yet</span>
                  )}
                </div>
                <p className="muted-copy">{app.statusMessage || app.subtitle}</p>
              </div>

              <div className="inline-actions">
                {app.connected ? (
                  <button
                    type="button"
                    className="btn btn-ghost"
                    disabled={isBusy}
                    onClick={() => handleDisconnectApp(app)}
                  >
                    <Unplug size={16} aria-hidden="true" />
                    {app.appId === "claude_desktop"
                      ? "Disconnect"
                      : `Disconnect ${app.shortName}`}
                  </button>
                ) : !app.installed ? (
                  <button
                    type="button"
                    className="btn btn-secondary"
                    disabled={isBusy}
                    onClick={handleRecheck}
                  >
                    <RefreshCw size={16} aria-hidden="true" />
                    {isBusy ? "Checking..." : `Check again for ${app.shortName}`}
                  </button>
                ) : (
                  <button
                    type="button"
                    className="btn btn-primary"
                    disabled={isBusy}
                    onClick={() => handleConnectApp(app)}
                  >
                    <Plug size={16} aria-hidden="true" />
                    {isBusy ? "Connecting..." : `Connect to ${app.shortName}`}
                  </button>
                )}
              </div>
            </div>

            <div className="safety-note">
              <ShieldCheck size={17} aria-hidden="true" />
              <span>
                <strong>Safe &amp; reversible:</strong> Before changing anything, {BRAND.appName}{" "}
                saves a backup copy of your {app.shortName} settings and leaves every other helper
                untouched.
              </span>
            </div>
          </section>
        );
      })}

      {showConnectTip && (
        <aside className="gentle-tip" aria-label="Suggested first line">
          <div className="gentle-tip-text">
            <strong>Try this once connected:</strong> Ask your connected AI{" "}
            <em>&ldquo;What do you remember about my garden plan?&rdquo;</em> — it will quote your
            notebook word for word with green and yellow trust labels.
          </div>
          <button
            type="button"
            className="btn-link"
            onClick={() => onDismissTip("connect-first-line")}
          >
            Got it
          </button>
        </aside>
      )}

      {/* ChatGPT — Picture-led, honest step-by-step */}
      <section className="panel-card connect-card" aria-labelledby="connect-chatgpt-heading">
        <div className="connect-header">
          <div>
            <div className="connect-title-row">
              <h2 id="connect-chatgpt-heading">ChatGPT</h2>
              <span className="trust-badge trust-yellow">3 quick manual steps</span>
            </div>
            <p className="muted-copy">
              ChatGPT does not let desktop apps connect automatically yet. Follow these three quick
              steps inside ChatGPT so it can follow your notebook and honesty labels right away.
            </p>
          </div>

          <button type="button" className="btn btn-secondary" onClick={handleCopyStarter}>
            {copiedNote ? <Check size={16} aria-hidden="true" /> : <Copy size={16} aria-hidden="true" />}
            {copiedNote ? "Copied starter note!" : "Copy starter note for ChatGPT"}
          </button>
        </div>

        <ol className="picture-steps-grid">
          <li className="picture-step-card">
            <span className="step-number">Step 1</span>
            <ChatGptStepPicture step={1} />
            <h3>Open ChatGPT Settings</h3>
            <p className="muted-small">
              Click your name in the bottom-left of ChatGPT, then open{" "}
              <strong>Settings → Apps &amp; Connectors</strong> (or{" "}
              <strong>Personalization</strong> on free plans).
            </p>
          </li>

          <li className="picture-step-card">
            <span className="step-number">Step 2</span>
            <ChatGptStepPicture step={2} />
            <h3>Add your {BRAND.appName} connector or starter note</h3>
            <p className="muted-small">
              If your plan has Custom Connectors, add {BRAND.appName} there. Otherwise, click{" "}
              <strong>Copy starter note</strong> above and paste it into Custom Instructions or a
              new chat.
            </p>
          </li>

          <li className="picture-step-card">
            <span className="step-number">Step 3</span>
            <ChatGptStepPicture step={3} />
            <h3>Say hello and watch the labels</h3>
            <p className="muted-small">
              Ask ChatGPT about one of your saved notes. It will answer with{" "}
              <em>I know this</em>, <em>I think this</em>, or <em>I don&apos;t know that yet</em>.
            </p>
          </li>
        </ol>

        {starterPreview && (
          <div className="starter-preview">
            <div className="starter-preview-head">
              <strong>Ready to paste into ChatGPT</strong>
              <button
                type="button"
                className="btn-link"
                onClick={() => setStarterPreview(null)}
              >
                Hide
              </button>
            </div>
            <pre
              className="starter-preview-text"
              tabIndex={0}
              role="region"
              aria-label="ChatGPT starter note preview"
            >
              {starterPreview}
            </pre>
          </div>
        )}
      </section>

      {/* Other AI tools — Copy these settings instead of writing their config files */}
      <section className="panel-card connect-card" aria-labelledby="connect-manual-heading">
        <div className="connect-header">
          <div>
            <div className="connect-title-row">
              <h2 id="connect-manual-heading">Other AI tools — Copy these settings</h2>
              <span className="trust-badge trust-grey">Manual setup</span>
            </div>
            <p className="muted-copy">
              {BRAND.appName} never edits Visual Studio Code or Claude Code files directly because
              those developer tools manage several scopes of their own. Copy the ready-made settings
              below instead.
            </p>
          </div>
        </div>

        <div className="help-grid">
          <div className="picture-step-card">
            <h3>Visual Studio Code (Copilot Chat)</h3>
            <ol className="help-steps-list">
              <li>Click <strong>Copy these settings</strong> below.</li>
              <li>
                In Visual Studio Code, press <strong>Ctrl + Shift + P</strong> and open{" "}
                <strong>Chat: Open Customizations</strong> (or{" "}
                <strong>Open User Configuration</strong>).
              </li>
              <li>Paste the copied block into your user helpers list and save.</li>
            </ol>
            <button
              type="button"
              className="btn btn-secondary btn-sm"
              onClick={() => handleCopyManual("vscode")}
            >
              {copiedManualTarget === "vscode" ? (
                <Check size={15} aria-hidden="true" />
              ) : (
                <Copy size={15} aria-hidden="true" />
              )}
              {copiedManualTarget === "vscode"
                ? "Copied!"
                : "Copy for Visual Studio Code"}
            </button>
          </div>

          <div className="picture-step-card">
            <h3>Claude Code (Command-line tool)</h3>
            <ol className="help-steps-list">
              <li>Click <strong>Copy these settings</strong> below.</li>
              <li>Open your command window where you run Claude Code and paste the setup line once.</li>
              <li>Start a new session and ask what it remembers from your notebook.</li>
            </ol>
            <button
              type="button"
              className="btn btn-secondary btn-sm"
              onClick={() => handleCopyManual("claude_code")}
            >
              {copiedManualTarget === "claude_code" ? (
                <Check size={15} aria-hidden="true" />
              ) : (
                <Copy size={15} aria-hidden="true" />
              )}
              {copiedManualTarget === "claude_code"
                ? "Copied!"
                : "Copy for Claude Code"}
            </button>
          </div>
        </div>
      </section>
    </div>
  );
}
