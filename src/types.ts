export type TrustLabel = "green" | "yellow" | "grey";
export type Confidence = "high" | "medium" | "low";
export type SearchMode = "hybrid" | "keyword";
export type TextSize = "normal" | "large" | "extra-large";
export type MemoryFilter = "active" | "green" | "yellow" | "replaced" | "forgotten" | "all";
export type PipMood = "happy" | "thinking" | "unsure" | "proud";

export interface Memory {
  id: string;
  text: string;
  source: string;
  createdAt: string;
  updatedAt: string;
  confirmedAt: string;
  storedLabel: TrustLabel;
  effectiveLabel: TrustLabel;
  plainLabel: string;
  agedToYellow: boolean;
  ageText: string;
  replacesId: string | null;
  replacedById: string | null;
  isReplaced: boolean;
  deletedAt?: string | null;
  isForgotten?: boolean;
  forgottenDaysLeft?: number | null;
}

export interface Passage {
  memoryId: string;
  quote: string;
  trustLabel: TrustLabel;
  plainLabel: string;
  source: string;
  ageText: string;
  createdAt: string;
  confirmedAt: string;
  relevance: number;
  kind?: "memory" | "note";
  notePath?: string | null;
  noteTitle?: string | null;
  section?: string | null;
  noteTrust?: string | null;
  privacyNotice?: string | null;
}

export interface NotFoundInfo {
  trustLabel: TrustLabel;
  plainLabel: string;
  missingTopics: string[];
  message: string;
}

export interface Disagreement {
  summary: string;
  memoryAId: string;
  memoryAQuote: string;
  memoryALabel: string;
  memoryBId: string;
  memoryBQuote: string;
  memoryBLabel: string;
}

export interface SearchSavings {
  returnedWords: number;
  searchedWords: number;
  savedWords: number;
  savedWordsToday: number;
  savedWordsAllTime: number;
}

export interface MistakeEntry {
  id: string;
  topic: string;
  helper: string;
  whatHappened: string;
  whatToDoInstead: string;
  createdAt: string;
  ageText: string;
}

export interface HandoffNote {
  id: string;
  fromHelper: string;
  toHelper: string;
  topic: string;
  summary: string;
  nextStep: string;
  createdAt: string;
  ageText: string;
}

export interface AskResult {
  question: string;
  passages: Passage[];
  notFound: NotFoundInfo | null;
  disagreements: Disagreement[];
  warnings: MistakeEntry[];
  confidence: Confidence;
  savings: SearchSavings;
  searchMode: SearchMode;
  suggestedAiLine: string | null;
  hiddenForPrivacy?: number;
}

export interface AppSettings {
  ageingDays: number;
  searchMode: SearchMode;
  textSize: TextSize;
  onboardingCompleted: boolean;
  dismissedTips: string[];
  dataFolderLabel: string;
  showMore?: boolean;
}

export interface TodaySummary {
  rememberedToday: Memory[];
  unsureMemories: Memory[];
  replacedMemories: Memory[];
  totalActiveMemories: number;
  totalGreenMemories: number;
  totalYellowMemories: number;
  savedWordsToday: number;
  savedWordsAllTime: number;
  ageingDays: number;
}

export type NotebookProblemKind = "healthy" | "corrupt" | "locked" | "disk_full" | "other";

export interface NotebookHealth {
  healthy: boolean;
  problem: NotebookProblemKind;
  title: string;
  message: string;
  hasBackup: boolean;
  notesBackupMissing?: boolean;
  latestBackupLabel: string | null;
}

export type AiAppId = "claude_desktop" | "lm_studio" | "cursor";

export interface AiAppConnectionStatus {
  appId: AiAppId;
  appName: string;
  shortName: string;
  subtitle: string;
  connected: boolean;
  installed: boolean;
  backupCreated: boolean;
  statusMessage: string;
  aiHelperReady?: boolean;
  aiHelperMessage?: string | null;
}

export interface ClaudeConnectionStatus {
  connected: boolean;
  claudeInstalled: boolean;
  backupCreated: boolean;
  statusMessage: string;
  aiHelperReady?: boolean;
  aiHelperMessage?: string | null;
}

export interface CrewHelper {
  id: string;
  name: string;
  tagline: string;
  roleSummary: string;
  whenToUse: string;
  starterLine: string;
  handsOffTo: string;
}

export interface ProposedMemory {
  id: string;
  text: string;
  alreadyExists: boolean;
  matchingExistingText: string | null;
  defaultKeep: boolean;
}

export interface ImportPreview {
  proposals: ProposedMemory[];
  duplicateInPasteCount: number;
  alreadyInNotebookCount: number;
}

export interface ImportCommitResult {
  saved: Memory[];
  skippedDuplicates: number;
}

export type PortableImportMode = "add" | "replace";

export interface PortableNotebookPreview {
  noteFileCount?: number;
  libraryItemCount?: number;
  approvalCount?: number;
  fileLabel: string;
  exportedDateLabel: string;
  oldestNoteDate: string | null;
  newestNoteDate: string | null;
  activeMemoryCount: number;
  replacedHistoryCount: number;
  forgottenBinCount: number;
  handoffCount: number;
  mistakeCount: number;
  crewNoteCount: number;
  totalMemoryCount: number;
}

export interface PortableImportResult {
  addedNoteFiles?: number;
  mode: PortableImportMode;
  addedMemories: number;
  skippedDuplicates: number;
  keptNewerCorrections: number;
  addedCrewNotes: number;
  backupCreated: boolean;
  waitingForApproval?: number;
}

export type NoteTrust = "verified" | "unconfirmed" | "draft";
export type NoteSource = "you" | "your AI" | "imported";
export type NoteFilter = "active" | "verified" | "unconfirmed" | "draft" | "replaced" | "all";

export interface NoteTaskItem {
  text: string;
  done: boolean;
  section: string;
  lineNumber: number;
}

export interface PendingAiNoteProposal {
  proposedTitle: string | null;
  proposedBody: string;
  summary: string;
  createdAt: string;
}

export interface NoteSummary {
  path: string;
  folder: string;
  title: string;
  project: string | null;
  tags: string[];
  source: NoteSource;
  sourceLabel: string;
  trust: NoteTrust;
  effectiveTrustLabel: TrustLabel;
  plainLabel: string;
  agedToYellow: boolean;
  verifiedAt: string | null;
  createdAt: string;
  updatedAt: string;
  ageText: string;
  replacedBy: string | null;
  isReplaced: boolean;
  wordCount: number;
  openTaskCount: number;
  hasPendingProposal: boolean;
  /** Who may see the note. "needs-redaction" is shown as "Has secrets" and never reaches an AI. */
  privacy: NotePrivacy;
}

export interface NoteSectionOutline {
  heading: string;
  wordCount: number;
}

export interface NoteDocument {
  summary: NoteSummary;
  body: string;
  rawMarkdown: string;
  sections: NoteSectionOutline[];
  openTasks: NoteTaskItem[];
  outgoingLinks: string[];
  goal: string | null;
  status: string | null;
  nextStep: string | null;
  pendingProposal: PendingAiNoteProposal | null;
}

export interface ForgottenNoteSummary {
  trashId: string;
  originalPath: string;
  title: string;
  deletedAt: string;
  ageText: string;
  daysLeft: number;
}

export interface ProjectTaskEntry {
  notePath: string;
  noteTitle: string;
  section: string;
  text: string;
  lineNumber: number;
}

export interface ProjectSummary {
  name: string;
  overviewPath: string;
  goal: string;
  status: string;
  nextStep: string;
  noteCount: number;
  openTaskCount: number;
  changedSinceLastViewCount: number;
  updatedAt: string;
  ageText: string;
  lastViewedAt: string | null;
}

export interface ProjectDetail {
  summary: ProjectSummary;
  openTasks: ProjectTaskEntry[];
  changedSinceLastView: NoteSummary[];
  newestNotes: NoteSummary[];
  allNotes: NoteSummary[];
}

export interface SkippedFileEntry {
  relativeName: string;
  reason: string;
}

export interface FolderImportPreview {
  folderName: string;
  noteCount: number;
  subfolderCount: number;
  totalBytes: number;
  totalSizeLabel: string;
  skippedTotal: number;
  skippedHiddenOrSystem: number;
  skippedShortcutsOrLinks: number;
  skippedOtherFormats: number;
  skippedOversizedOrBinary: number;
  skippedExamples: SkippedFileEntry[];
}

export interface FolderImportProgress {
  running: boolean;
  cancelled: boolean;
  finished: boolean;
  processed: number;
  total: number;
  copiedNotes: number;
  skippedFiles: number;
  currentLabel: string;
  errorMessage: string | null;
}

// --- Round 6: your AI team, the proof board and checks ---

export interface HelperStatus {
  key: string;
  reportedName: string;
  displayName: string | null;
  confirmed: boolean;
  muted: boolean;
  label: string;
  lastSeen: string;
  lastSeenText: string;
  active: boolean;
  workingProject: string | null;
  workingOn: string | null;
}

export interface TeamMessage {
  id: string;
  threadId: string;
  replyTo: string | null;
  fromKind: "you" | "helper";
  fromHelper: string | null;
  fromLabel: string;
  toTarget: string;
  toLabel: string;
  subject: string;
  body: string;
  project: string | null;
  needsReply: boolean;
  createdAt: string;
  ageText: string;
  doneAt: string | null;
  removedAt: string | null;
  unreadForYou: boolean;
}

export type ClaimStatus = "needs_proof" | "proven" | "disproved";

export interface Claim {
  id: string;
  text: string;
  project: string | null;
  notePath: string | null;
  status: ClaimStatus;
  statusLabel: string;
  evidence: string | null;
  decidedAt: string | null;
  pendingStatus: "proven" | "disproved" | null;
  pendingEvidence: string | null;
  pendingByLabel: string | null;
  pendingAt: string | null;
  createdByLabel: string;
  createdAt: string;
  ageText: string;
  removedAt: string | null;
}

export interface DoNot {
  id: string;
  project: string;
  rule: string;
  reason: string;
  status: "active" | "proposed" | "rejected";
  proposedByLabel: string;
  createdAt: string;
  ageText: string;
  removedAt: string | null;
}

export interface FactFinding {
  key: string;
  kind: string;
  notePath: string | null;
  noteTitle: string;
  section: string | null;
  detail: string;
}

export interface ReviewItem {
  notePath: string;
  noteTitle: string;
  findingCount: number;
  reason: string;
}

// --- Round 7: privacy labels, capture inbox and skills ---

export type NotePrivacy = "normal" | "private" | "needs-redaction";

export interface CaptureSkip {
  file: string;
  reason: string;
}

export interface CaptureReport {
  folder: string;
  newNotes: number;
  newVersions: number;
  unchanged: number;
  skipped: number;
  skippedFiles: CaptureSkip[];
  filed: string[];
  markedHasSecrets: string[];
  finishedAt: string | null;
}

export interface CaptureSettings {
  folder: string;
  isDefault: boolean;
  auto: boolean;
  lastReport: CaptureReport | null;
}

export type SkillSource = "built-in" | "you" | "your-ai";
export type SkillStatus = "active" | "proposed";

export interface SkillSummary {
  name: string;
  description: string;
  source: SkillSource;
  status: SkillStatus;
  plainLabel: string;
  proposedBy: string | null;
  updatedAt: string | null;
}

export interface SkillDocument {
  summary: SkillSummary;
  instructions: string;
}
