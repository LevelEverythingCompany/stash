import { useCallback, useEffect, useState } from "react";
import {
  AlertTriangle,
  BadgeCheck,
  CalendarClock,
  BookOpen,
  ClipboardPaste,
  FileText,
  FolderInput,
  FolderKanban,
  Inbox,
  Sparkles,
  HelpCircle,
  Plug,
  Settings,
  MessagesSquare,
  Sun,
  Users,
} from "lucide-react";
import { sanitizePlainError, stashApi } from "./api/stashApi";
import { BRAND } from "./brand";
import { OnboardingFlow } from "./components/OnboardingFlow";
import { PipMascot } from "./components/PipMascot";
import { RecoveryView } from "./components/RecoveryView";
import { ConnectScreen } from "./screens/ConnectScreen";
import { CrewScreen } from "./screens/CrewScreen";
import { FolderImportScreen } from "./screens/FolderImportScreen";
import { HelpScreen } from "./screens/HelpScreen";
import { ImportScreen } from "./screens/ImportScreen";
import { NotebookScreen } from "./screens/NotebookScreen";
import { NotesScreen } from "./screens/NotesScreen";
import { CaptureScreen } from "./screens/CaptureScreen";
import { ChecksScreen } from "./screens/ChecksScreen";
import { SkillsScreen } from "./screens/SkillsScreen";
import { ProjectsScreen } from "./screens/ProjectsScreen";
import { ProofScreen } from "./screens/ProofScreen";
import { SettingsScreen } from "./screens/SettingsScreen";
import { TeamScreen } from "./screens/TeamScreen";
import { TodayScreen } from "./screens/TodayScreen";
import type {
  AiAppConnectionStatus,
  AppSettings,
  ClaudeConnectionStatus,
  CrewHelper,
  HandoffNote,
  Memory,
  MemoryFilter,
  MistakeEntry,
  NotebookHealth,
  SearchMode,
  TextSize,
  TodaySummary,
} from "./types";

export type NavTab =
  | "today"
  | "notebook"
  | "import"
  | "crew"
  | "connect"
  | "settings"
  | "help"
  | "notes"
  | "projects"
  | "folder_import"
  | "team"
  | "proof"
  | "checks"
  | "capture"
  | "skills";

export default function App() {
  const [activeTab, setActiveTab] = useState<NavTab>("today");
  const [health, setHealth] = useState<NotebookHealth | null>(null);
  const [recoveryBusy, setRecoveryBusy] = useState(false);
  const [appError, setAppError] = useState<string | null>(null);

  const [summary, setSummary] = useState<TodaySummary | null>(null);
  const [memories, setMemories] = useState<Memory[]>([]);
  const [allMemories, setAllMemories] = useState<Memory[]>([]);
  const [forgottenCount, setForgottenCount] = useState(0);
  const [filter, setFilter] = useState<MemoryFilter>("active");
  const [query, setQuery] = useState("");
  const [settings, setSettings] = useState<AppSettings | null>(null);
  const [claudeStatus, setClaudeStatus] = useState<ClaudeConnectionStatus | null>(null);
  const [aiAppStatuses, setAiAppStatuses] = useState<AiAppConnectionStatus[]>([]);
  const [crewHelpers, setCrewHelpers] = useState<CrewHelper[]>([]);
  const [handoffs, setHandoffs] = useState<HandoffNote[]>([]);
  const [mistakes, setMistakes] = useState<MistakeEntry[]>([]);
  const [highlightedId, setHighlightedId] = useState<string | null>(null);
  const [openAddOnNotebook, setOpenAddOnNotebook] = useState(false);
  const [replayingTour, setReplayingTour] = useState(false);
  const [jumpNotePath, setJumpNotePath] = useState<string | null>(null);

  const refreshAll = useCallback(
    async (nextFilter: MemoryFilter = filter, nextQuery: string = query) => {
      try {
        const nbHealth = await stashApi.getNotebookHealth();
        setHealth(nbHealth);
        if (!nbHealth.healthy) {
          return;
        }

        const [
          todayData,
          filteredList,
          replacedList,
          forgottenList,
          appSettings,
          claude,
          aiApps,
          helpers,
          handoffList,
          mistakeList,
        ] = await Promise.all([
          stashApi.getTodaySummary(),
          stashApi.listMemories(nextFilter, nextQuery),
          stashApi.listMemories("replaced"),
          stashApi.listMemories("forgotten"),
          stashApi.getSettings(),
          stashApi.getClaudeStatus(),
          stashApi.listAiAppStatuses(),
          stashApi.getStarterCrew(),
          stashApi.listHandoffNotes(),
          stashApi.listMistakes(),
        ]);
        const seenIds = new Set(filteredList.map((m) => m.id));
        const combinedLookup = [
          ...filteredList,
          ...replacedList.filter((m) => !seenIds.has(m.id)),
        ];
        setSummary(todayData);
        setMemories(filteredList);
        setAllMemories(combinedLookup);
        setForgottenCount(forgottenList.length);
        setSettings(appSettings);
        setClaudeStatus(claude);
        setAiAppStatuses(aiApps);
        setCrewHelpers(helpers);
        setHandoffs(handoffList);
        setMistakes(mistakeList);
      } catch (err) {
        setAppError(sanitizePlainError(err));
      }
    },
    [filter, query],
  );

  useEffect(() => {
    void refreshAll();
  }, [refreshAll]);

  useEffect(() => {
    document.title = BRAND.windowTitle;
  }, []);

  // Capture inbox: file new notes when the app opens and check once a minute after that.
  // The notebook itself files at most every 5 minutes and only if automatic filing is on.
  useEffect(() => {
    const tick = () => {
      void stashApi.fileCaptureIfDue().catch(() => undefined);
    };
    tick();
    const timer = window.setInterval(tick, 60_000);
    return () => window.clearInterval(timer);
  }, []);

  useEffect(() => {
    const size = settings?.textSize ?? "normal";
    document.documentElement.dataset.textSize = size;
  }, [settings?.textSize]);

  async function runSafely<T>(fn: () => Promise<T>): Promise<T | undefined> {
    setAppError(null);
    try {
      return await fn();
    } catch (err) {
      setAppError(sanitizePlainError(err));
      return undefined;
    }
  }

  async function handleFilterChange(nextFilter: MemoryFilter) {
    setFilter(nextFilter);
    await runSafely(async () => {
      const list = await stashApi.listMemories(nextFilter, query);
      setMemories(list);
    });
  }

  async function handleQueryChange(nextQuery: string) {
    setQuery(nextQuery);
    await runSafely(async () => {
      const list = await stashApi.listMemories(filter, nextQuery);
      setMemories(list);
    });
  }

  async function handleRemember(text: string, source: string) {
    await stashApi.rememberMemory(text, source);
    setOpenAddOnNotebook(false);
    await refreshAll();
  }

  async function handleConfirm(id: string) {
    await runSafely(async () => {
      await stashApi.confirmMemory(id);
      await refreshAll();
    });
  }

  async function handleCorrect(id: string, newText: string, source?: string) {
    await stashApi.correctMemory(id, newText, source);
    await refreshAll();
  }

  async function handleForget(id: string) {
    await runSafely(async () => {
      await stashApi.forgetMemory(id);
      await refreshAll();
    });
  }

  async function handleRestore(id: string) {
    await runSafely(async () => {
      await stashApi.restoreMemory(id);
      await refreshAll();
    });
  }

  async function handleAsk(question: string) {
    setAppError(null);
    try {
      const res = await stashApi.askLibrarian(question);
      const todayData = await stashApi.getTodaySummary();
      setSummary(todayData);
      return res;
    } catch (err) {
      const plain = sanitizePlainError(err);
      setAppError(plain);
      throw new Error(plain);
    }
  }

  function handleJumpToMemory(id?: string) {
    setFilter("all");
    setQuery("");
    setHighlightedId(id ?? null);
    setActiveTab("notebook");
    void runSafely(async () => {
      const list = await stashApi.listMemories("all");
      setMemories(list);
    });
  }

  async function handleUpdateAgeingDays(days: number) {
    await runSafely(async () => {
      const next = await stashApi.updateAgeingDays(days);
      setSettings(next);
      await refreshAll();
    });
  }

  async function handleUpdateSearchMode(mode: SearchMode) {
    await runSafely(async () => {
      const next = await stashApi.updateSearchMode(mode);
      setSettings(next);
    });
  }

  async function handleUpdateTextSize(size: TextSize) {
    await runSafely(async () => {
      const next = await stashApi.updateTextSize(size);
      setSettings(next);
    });
  }

  async function handleUpdateShowMore(enabled: boolean) {
    await runSafely(async () => {
      const next = await stashApi.updateShowMore(enabled);
      setSettings(next);
      if (
        !enabled &&
        (activeTab === "notes" || activeTab === "projects" || activeTab === "folder_import")
      ) {
        setActiveTab("today");
      }
    });
  }

  async function handleDismissTip(tipId: string) {
    await runSafely(async () => {
      const next = await stashApi.dismissTip(tipId);
      setSettings(next);
    });
  }

  // Corrupt, locked, or disk-full startup recovery screen
  if (health && !health.healthy) {
    return (
      <RecoveryView
        health={health}
        busy={recoveryBusy}
        errorMessage={appError}
        onRestoreBackup={async () => {
          setRecoveryBusy(true);
          setAppError(null);
          try {
            const next = await stashApi.restoreNotebookBackup();
            setHealth(next);
            await refreshAll();
          } catch (err) {
            setAppError(sanitizePlainError(err));
          } finally {
            setRecoveryBusy(false);
          }
        }}
        onStartFresh={async () => {
          setRecoveryBusy(true);
          setAppError(null);
          try {
            const next = await stashApi.startFreshNotebook();
            setHealth(next);
            await refreshAll();
          } catch (err) {
            setAppError(sanitizePlainError(err));
          } finally {
            setRecoveryBusy(false);
          }
        }}
        onRetry={async () => {
          setRecoveryBusy(true);
          setAppError(null);
          try {
            const next = await stashApi.retryOpenNotebook();
            setHealth(next);
            if (next.healthy) {
              await refreshAll();
            }
          } catch (err) {
            setAppError(sanitizePlainError(err));
          } finally {
            setRecoveryBusy(false);
          }
        }}
      />
    );
  }

  const unsureCount = summary?.totalYellowMemories ?? summary?.unsureMemories.length ?? 0;
  const showOnboarding = replayingTour || (settings !== null && !settings.onboardingCompleted);

  return (
    <div className="app-shell">
      <a href="#main-content" className="skip-link">
        Skip to main content
      </a>

      {showOnboarding && (
        <OnboardingFlow
          onFinish={async (loadDemo) => {
            await runSafely(async () => {
              const next = await stashApi.completeOnboarding(loadDemo);
              setSettings(next);
              setReplayingTour(false);
              setActiveTab("today");
              await refreshAll();
            });
          }}
        />
      )}

      <aside className="sidebar" aria-label="Primary navigation">
        <div className="brand-lockup">
          <PipMascot mood={unsureCount > 0 ? "unsure" : "happy"} size={46} />
          <div>
            <p className="brand-title">{BRAND.appName}</p>
            <p className="brand-sub">{BRAND.tagline}</p>
          </div>
        </div>

        <nav className="nav-list" aria-label="Main sections">
          <button
            type="button"
            className={`nav-item ${activeTab === "today" ? "active" : ""}`}
            aria-current={activeTab === "today" ? "page" : undefined}
            onClick={() => setActiveTab("today")}
          >
            <Sun size={18} aria-hidden="true" />
            <span>Today</span>
            {unsureCount > 0 && <span className="nav-badge">{unsureCount}</span>}
          </button>

          <button
            type="button"
            className={`nav-item ${activeTab === "notebook" ? "active" : ""}`}
            aria-current={activeTab === "notebook" ? "page" : undefined}
            onClick={() => {
              setOpenAddOnNotebook(false);
              setActiveTab("notebook");
            }}
          >
            <BookOpen size={18} aria-hidden="true" />
            <span>Notebook</span>
          </button>

          <button
            type="button"
            className={`nav-item ${activeTab === "import" ? "active" : ""}`}
            aria-current={activeTab === "import" ? "page" : undefined}
            onClick={() => setActiveTab("import")}
          >
            <ClipboardPaste size={18} aria-hidden="true" />
            <span>Bring your memories</span>
          </button>

          <button
            type="button"
            className={`nav-item ${activeTab === "crew" ? "active" : ""}`}
            aria-current={activeTab === "crew" ? "page" : undefined}
            onClick={() => setActiveTab("crew")}
          >
            <Users size={18} aria-hidden="true" />
            <span>Crew</span>
          </button>

          <button
            type="button"
            className={`nav-item ${activeTab === "connect" ? "active" : ""}`}
            aria-current={activeTab === "connect" ? "page" : undefined}
            onClick={() => setActiveTab("connect")}
          >
            <Plug size={18} aria-hidden="true" />
            <span>Connect</span>
          </button>

          <button
            type="button"
            className={`nav-item ${activeTab === "settings" ? "active" : ""}`}
            aria-current={activeTab === "settings" ? "page" : undefined}
            onClick={() => setActiveTab("settings")}
          >
            <Settings size={18} aria-hidden="true" />
            <span>Settings</span>
          </button>

          <button
            type="button"
            className={`nav-item ${activeTab === "help" ? "active" : ""}`}
            aria-current={activeTab === "help" ? "page" : undefined}
            onClick={() => setActiveTab("help")}
          >
            <HelpCircle size={18} aria-hidden="true" />
            <span>Help</span>
          </button>
        </nav>

        {settings?.showMore && (
          <nav className="nav-list nav-more-section" aria-label="More library features">
            <p className="nav-section-heading">More</p>
            <button
              type="button"
              className={`nav-item ${activeTab === "notes" ? "active" : ""}`}
              aria-current={activeTab === "notes" ? "page" : undefined}
              onClick={() => setActiveTab("notes")}
            >
              <FileText size={18} aria-hidden="true" />
              <span>Notes</span>
            </button>

            <button
              type="button"
              className={`nav-item ${activeTab === "projects" ? "active" : ""}`}
              aria-current={activeTab === "projects" ? "page" : undefined}
              onClick={() => setActiveTab("projects")}
            >
              <FolderKanban size={18} aria-hidden="true" />
              <span>Projects</span>
            </button>

            <button
              type="button"
              className={`nav-item ${activeTab === "folder_import" ? "active" : ""}`}
              aria-current={activeTab === "folder_import" ? "page" : undefined}
              onClick={() => setActiveTab("folder_import")}
            >
              <FolderInput size={18} aria-hidden="true" />
              <span>Bring a notes folder</span>
            </button>

            <button
              type="button"
              className={`nav-item ${activeTab === "team" ? "active" : ""}`}
              aria-current={activeTab === "team" ? "page" : undefined}
              onClick={() => setActiveTab("team")}
            >
              <MessagesSquare size={18} aria-hidden="true" />
              <span>Your AI team</span>
            </button>

            <button
              type="button"
              className={`nav-item ${activeTab === "proof" ? "active" : ""}`}
              aria-current={activeTab === "proof" ? "page" : undefined}
              onClick={() => setActiveTab("proof")}
            >
              <BadgeCheck size={18} aria-hidden="true" />
              <span>Proof board</span>
            </button>

            <button
              type="button"
              className={`nav-item ${activeTab === "checks" ? "active" : ""}`}
              aria-current={activeTab === "checks" ? "page" : undefined}
              onClick={() => setActiveTab("checks")}
            >
              <CalendarClock size={18} aria-hidden="true" />
              <span>Checks</span>
            </button>

            <button
              type="button"
              className={`nav-item ${activeTab === "capture" ? "active" : ""}`}
              aria-current={activeTab === "capture" ? "page" : undefined}
              onClick={() => setActiveTab("capture")}
            >
              <Inbox size={18} aria-hidden="true" />
              <span>Capture</span>
            </button>

            <button
              type="button"
              className={`nav-item ${activeTab === "skills" ? "active" : ""}`}
              aria-current={activeTab === "skills" ? "page" : undefined}
              onClick={() => setActiveTab("skills")}
            >
              <Sparkles size={18} aria-hidden="true" />
              <span>Skills</span>
            </button>
          </nav>
        )}

        <div className="sidebar-footer">
          <strong>
            <span className="live-dot" aria-hidden="true" />
            Private by default
          </strong>
          All memories stay on this computer only.
        </div>
      </aside>

      <main className="main-content" id="main-content" tabIndex={-1}>
        {appError && (
          <div className="app-error-banner" role="alert">
            <AlertTriangle size={18} aria-hidden="true" />
            <span>{appError}</span>
            <button type="button" className="btn-link" onClick={() => setAppError(null)}>
              Dismiss
            </button>
          </div>
        )}

        {activeTab === "today" && (
          <TodayScreen
            summary={summary}
            allMemories={allMemories}
            onConfirm={handleConfirm}
            onCorrect={handleCorrect}
            onForget={handleForget}
            onAsk={handleAsk}
            onOpenNotebook={handleJumpToMemory}
            onAddMemory={() => {
              setOpenAddOnNotebook(true);
              setActiveTab("notebook");
            }}
            dismissedTips={settings?.dismissedTips ?? []}
            onDismissTip={handleDismissTip}
          />
        )}

        {activeTab === "notebook" && (
          <NotebookScreen
            memories={memories}
            allMemories={allMemories}
            forgottenCount={forgottenCount}
            filter={filter}
            query={query}
            highlightedId={highlightedId}
            showAddFormInitially={openAddOnNotebook}
            onFilterChange={handleFilterChange}
            onQueryChange={handleQueryChange}
            onRemember={handleRemember}
            onConfirm={handleConfirm}
            onCorrect={handleCorrect}
            onForget={handleForget}
            onRestore={handleRestore}
            onJumpToMemory={handleJumpToMemory}
            dismissedTips={settings?.dismissedTips ?? []}
            onDismissTip={handleDismissTip}
          />
        )}

        {activeTab === "import" && (
          <ImportScreen
            onPreviewImport={(rawText) => stashApi.previewImportMemories(rawText)}
            onSaveImported={async (approvedTexts) => {
              const res = await stashApi.saveImportedMemories(approvedTexts);
              await refreshAll();
              return res;
            }}
            onOpenNotebook={() => {
              setFilter("yellow");
              setQuery("");
              setActiveTab("notebook");
              void runSafely(async () => {
                const list = await stashApi.listMemories("yellow");
                setMemories(list);
              });
            }}
          />
        )}

        {activeTab === "crew" && (
          <CrewScreen
            helpers={crewHelpers}
            handoffs={handoffs}
            mistakes={mistakes}
            onAddHandoff={async (fromHelper, toHelper, topic, summaryText, nextStep) => {
              await runSafely(async () => {
                await stashApi.addHandoffNote(fromHelper, toHelper, topic, summaryText, nextStep);
                await refreshAll();
              });
            }}
            onDeleteHandoff={async (id) => {
              await runSafely(async () => {
                await stashApi.deleteHandoffNote(id);
                await refreshAll();
              });
            }}
            onLogMistake={async (topic, helper, whatHappened, whatToDoInstead) => {
              await runSafely(async () => {
                await stashApi.logMistake(topic, helper, whatHappened, whatToDoInstead);
                await refreshAll();
              });
            }}
            onDeleteMistake={async (id) => {
              await runSafely(async () => {
                await stashApi.deleteMistake(id);
                await refreshAll();
              });
            }}
            dismissedTips={settings?.dismissedTips ?? []}
            onDismissTip={handleDismissTip}
          />
        )}

        {activeTab === "connect" && (
          <ConnectScreen
            claudeStatus={claudeStatus}
            aiAppStatuses={aiAppStatuses}
            onConnectClaude={async () => {
              const next = await stashApi.connectClaude();
              setClaudeStatus(next);
              setAiAppStatuses(await stashApi.listAiAppStatuses());
            }}
            onDisconnectClaude={async () => {
              const next = await stashApi.disconnectClaude();
              setClaudeStatus(next);
              setAiAppStatuses(await stashApi.listAiAppStatuses());
            }}
            onConnectAiApp={async (appId) => {
              const updated = await stashApi.connectAiApp(appId);
              setAiAppStatuses((prev) =>
                prev.map((a) => (a.appId === appId ? updated : a)),
              );
              if (appId === "claude_desktop") {
                setClaudeStatus(await stashApi.getClaudeStatus());
              }
            }}
            onDisconnectAiApp={async (appId) => {
              const updated = await stashApi.disconnectAiApp(appId);
              setAiAppStatuses((prev) =>
                prev.map((a) => (a.appId === appId ? updated : a)),
              );
              if (appId === "claude_desktop") {
                setClaudeStatus(await stashApi.getClaudeStatus());
              }
            }}
            onRefreshStatus={async () => {
              const [nextClaude, nextApps] = await Promise.all([
                stashApi.getClaudeStatus(),
                stashApi.listAiAppStatuses(),
              ]);
              setClaudeStatus(nextClaude);
              setAiAppStatuses(nextApps);
            }}
            onCopyChatgptStarter={() => stashApi.buildChatgptStarterNote()}
            onCopyManualSettings={(target) => stashApi.buildManualAiSettings(target)}
            dismissedTips={settings?.dismissedTips ?? []}
            onDismissTip={handleDismissTip}
          />
        )}

        {activeTab === "settings" && (
          <SettingsScreen
            settings={settings}
            health={health}
            onUpdateAgeingDays={handleUpdateAgeingDays}
            onUpdateSearchMode={handleUpdateSearchMode}
            onUpdateTextSize={handleUpdateTextSize}
            onUpdateShowMore={handleUpdateShowMore}
            onOpenFolder={async () => {
              await runSafely(() => stashApi.openDataFolder());
            }}
            onChooseFolder={async () => {
              await runSafely(async () => {
                const next = await stashApi.chooseDataFolder();
                if (next) {
                  setSettings(next);
                  await refreshAll();
                }
              });
            }}
            onResetFolder={async () => {
              await runSafely(async () => {
                const next = await stashApi.resetDataFolder();
                setSettings(next);
                await refreshAll();
              });
            }}
            onSaveBackupNow={async () => {
              return Boolean(
                await runSafely(async () => {
                  const next = await stashApi.createDailyBackupNow();
                  setHealth(next);
                  return true;
                }),
              );
            }}
            onExport={async () => {
              const res = await runSafely(() => stashApi.exportNotebook());
              return Boolean(res);
            }}
            onSavePortableNotebook={() => stashApi.savePortableNotebook()}
            onPickPortableNotebook={() => stashApi.pickPortableNotebook()}
            onApplyPortableNotebook={async (mode) => {
              const res = await stashApi.applyPortableNotebook(mode);
              await refreshAll();
              return res;
            }}
            onCancelPortableNotebook={() => stashApi.cancelPortableNotebook()}
            onLoadDemo={async () => {
              await runSafely(async () => {
                await stashApi.loadDemoNotebook();
                await refreshAll();
              });
            }}
            onReplayTour={() => setReplayingTour(true)}
            onDeleteEverything={async () => {
              const cleared = await runSafely(async () => {
                await stashApi.deleteEverything();
                return true;
              });
              await refreshAll().catch(() => undefined);
              return Boolean(cleared);
            }}
          />
        )}

        {activeTab === "help" && (
          <HelpScreen
            onOpenConnect={() => setActiveTab("connect")}
            onOpenForgotten={() => {
              setFilter("forgotten");
              setQuery("");
              setActiveTab("notebook");
              void runSafely(async () => {
                const list = await stashApi.listMemories("forgotten");
                setMemories(list);
              });
            }}
            onOpenImport={() => setActiveTab("import")}
            onOpenSettings={() => setActiveTab("settings")}
            onReplayTour={() => setReplayingTour(true)}
          />
        )}

        {activeTab === "notes" && (
          <NotesScreen
            initialNotePath={jumpNotePath}
            onClearInitialNotePath={() => setJumpNotePath(null)}
            onNotesChanged={() => refreshAll()}
          />
        )}

        {activeTab === "projects" && (
          <ProjectsScreen
            onOpenNoteInNotesScreen={(notePath) => {
              setJumpNotePath(notePath);
              setActiveTab("notes");
            }}
          />
        )}

        {activeTab === "team" && <TeamScreen />}

        {activeTab === "proof" && <ProofScreen />}

        {activeTab === "capture" && <CaptureScreen />}
        {activeTab === "skills" && <SkillsScreen />}
        {activeTab === "checks" && (
          <ChecksScreen
            onOpenNote={(notePath) => {
              setJumpNotePath(notePath);
              setActiveTab("notes");
            }}
          />
        )}

        {activeTab === "folder_import" && (
          <FolderImportScreen
            onOpenNotesScreen={() => setActiveTab("notes")}
            onImportCompleted={() => refreshAll()}
          />
        )}
      </main>
    </div>
  );
}
