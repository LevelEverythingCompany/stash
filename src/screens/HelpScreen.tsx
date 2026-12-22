import {
  ArrowRight,
  ClipboardPaste,
  FileText,
  HelpCircle,
  Plug,
  RotateCcw,
  ShieldCheck,
} from "lucide-react";
import { BRAND } from "../brand";
import { PipMascot } from "../components/PipMascot";
import { TrustBadge } from "../components/TrustBadge";

interface HelpScreenProps {
  onOpenConnect: () => void;
  onOpenForgotten: () => void;
  onOpenImport: () => void;
  onOpenSettings: () => void;
  onReplayTour: () => void;
}

export function HelpScreen({
  onOpenConnect,
  onOpenForgotten,
  onOpenImport,
  onOpenSettings,
  onReplayTour,
}: HelpScreenProps) {
  return (
    <div className="screen-stack">
      <header className="screen-header">
        <div>
          <h1>Help &amp; Quick Guide</h1>
          <p className="subtitle">
            Plain-English answers to the five things beginners ask most — so you always feel in
            control of what your AI remembers.
          </p>
        </div>
        <div className="inline-actions inline-actions-tight">
          <button type="button" className="btn btn-ghost btn-sm" onClick={onReplayTour}>
            Replay 3-step welcome tour
          </button>
          <PipMascot mood="happy" size={64} />
        </div>
      </header>

      {/* 1. What the colours mean */}
      <section className="panel-card help-card" aria-labelledby="help-colours-heading">
        <div className="panel-title-group">
          <HelpCircle size={19} className="icon-green" aria-hidden="true" />
          <h2 id="help-colours-heading">1. What the colours mean</h2>
        </div>
        <p className="muted-copy">
          Every note in {BRAND.appName} wears an honest colour label, and your connected AI says that label
          out loud before answering:
        </p>
        <ul className="help-label-list">
          <li>
            <TrustBadge label="green" />
            <div>
              <strong>Green — &ldquo;I know this&rdquo;:</strong> Something you typed yourself
              or confirmed recently. Only you can make something green.
            </div>
          </li>
          <li>
            <TrustBadge label="yellow" />
            <div>
              <strong>Yellow — &ldquo;I think this&rdquo;:</strong> An older note (green notes gently
              turn yellow after 90 days by default), something your AI saved for you, or a note
              you pasted in through <strong>Bring your memories</strong>. One click on <strong>Confirm</strong> or{" "}
              <strong>Still true</strong> turns it green.
            </div>
          </li>
          <li>
            <TrustBadge label="grey" />
            <div>
              <strong>Grey — &ldquo;I don&apos;t know this yet&rdquo;:</strong> Shown whenever
              nothing in your notebook answers the question. Grey is never saved as a fact — your AI
              simply admits it doesn&apos;t know yet and asks you.
            </div>
          </li>
          <li>
            <TrustBadge label="green" isReplaced />
            <div>
              <strong>Set aside as old:</strong> When you click <strong>Fix</strong> to update a
              fact, {BRAND.mascotName} keeps the older wording tucked away so you can always see what changed.
            </div>
          </li>
        </ul>
        <p className="muted-small">
          Notes your AI saves during a chat also show a <strong>Saved by your AI</strong> badge so
          you can always tell them apart from notes you typed yourself.
        </p>
      </section>

      <div className="help-grid">
        {/* 2. How to connect Claude */}
        <section className="panel-card help-card" aria-labelledby="help-connect-heading">
          <div className="panel-title-group">
            <Plug size={18} className="icon-green" aria-hidden="true" />
            <h2 id="help-connect-heading">2. How to connect Claude (or use ChatGPT)</h2>
          </div>
          <ol className="help-steps-list">
            <li>
              Install and open <strong>Claude Desktop</strong>, <strong>LM Studio</strong>, or{" "}
              <strong>Cursor</strong> at least once on your computer.
            </li>
            <li>
              In {BRAND.appName}, open <strong>Connect</strong> and click{" "}
              <strong>Connect to Claude</strong> (or <strong>Connect to LM Studio</strong> /{" "}
              <strong>Connect to Cursor</strong>). {BRAND.appName} backs up your AI app&apos;s
              settings first and leaves every other helper untouched.
            </li>
            <li>
              Close and reopen your AI app once, then ask:{" "}
              <em>&ldquo;What do you remember about me?&rdquo;</em>
            </li>
          </ol>
          <p className="muted-small">
            Using <strong>ChatGPT</strong>? Click <strong>Copy starter note for ChatGPT</strong> on
            the Connect screen and follow the 3 picture steps. Using{" "}
            <strong>Visual Studio Code</strong> or <strong>Claude Code</strong>? Use the{" "}
            <strong>Copy these settings</strong> cards at the bottom of Connect.
          </p>
          <div className="help-card-footer">
            <button type="button" className="btn btn-secondary btn-sm" onClick={onOpenConnect}>
              Open Connect
              <ArrowRight size={14} aria-hidden="true" />
            </button>
          </div>
        </section>

        {/* 3. How to undo */}
        <section className="panel-card help-card" aria-labelledby="help-undo-heading">
          <div className="panel-title-group">
            <RotateCcw size={18} className="icon-yellow" aria-hidden="true" />
            <h2 id="help-undo-heading">3. How to undo a mistake</h2>
          </div>
          <p className="muted-copy">
            Clicked <strong>Forget</strong> by accident, or your AI forgot a note you still wanted?
            Don&apos;t worry — nothing vanishes right away:
          </p>
          <ul className="help-steps-list">
            <li>
              Forgotten notes rest in <strong>Notebook → Recently forgotten</strong> for{" "}
              <strong>30 days</strong> (hidden from your AI while there).
            </li>
            <li>
              Click <strong>Undo</strong> on the green banner right after forgetting, or open the{" "}
              <strong>Recently forgotten</strong> tab anytime within 30 days and click{" "}
              <strong>Undo</strong> to bring it straight back.
            </li>
          </ul>
          <div className="help-card-footer">
            <button type="button" className="btn btn-secondary btn-sm" onClick={onOpenForgotten}>
              Open Recently forgotten
              <ArrowRight size={14} aria-hidden="true" />
            </button>
          </div>
        </section>

        {/* 4. How to bring memories in */}
        <section className="panel-card help-card" aria-labelledby="help-import-heading">
          <div className="panel-title-group">
            <ClipboardPaste size={18} className="icon-green" aria-hidden="true" />
            <h2 id="help-import-heading">4. How to bring memories in</h2>
          </div>
          <p className="muted-copy">
            Already have saved memories in ChatGPT (under{" "}
            <strong>Settings → Personalization → Manage memories</strong>) or a list of facts about
            yourself?
          </p>
          <ol className="help-steps-list">
            <li>
              Open <strong>Bring your memories</strong> and paste your list or paragraph.
            </li>
            <li>
              Click <strong>Review proposed notes</strong>. Nothing is saved yet — you can{" "}
              <strong>Keep</strong>, <strong>Edit</strong>, or <strong>Skip</strong> each item, and
              duplicates already in your notebook are skipped automatically.
            </li>
            <li>
              Save the ones you like. They arrive as yellow (<strong>I think this</strong>) from{" "}
              <strong>Imported</strong> until you confirm them.
            </li>
          </ol>
          <div className="help-card-footer">
            <button type="button" className="btn btn-secondary btn-sm" onClick={onOpenImport}>
              Open Bring your memories
              <ArrowRight size={14} aria-hidden="true" />
            </button>
          </div>
        </section>

        {/* 5. How to back up */}
        <section className="panel-card help-card" aria-labelledby="help-backup-heading">
          <div className="panel-title-group">
            <ShieldCheck size={18} className="icon-green" aria-hidden="true" />
            <h2 id="help-backup-heading">5. How backups and uninstalling work</h2>
          </div>
          <ul className="help-steps-list">
            <li>
              <strong>Automatic daily backups:</strong> {BRAND.mascotName} quietly keeps the last 14 daily safety
              backups on your computer. If a crash or power cut ever damages your notebook, {BRAND.mascotName}
              {" "}offers a one-click restore.
            </li>
            <li>
              <strong>Readable export anytime:</strong> In <strong>Settings</strong>, click{" "}
              <strong>Export readable notebook</strong> to save a plain-English copy anywhere you
              choose, or click <strong>Save backup now</strong>.
            </li>
            <li>
              <strong>Moving to a new computer:</strong> In <strong>Settings</strong>, click{" "}
              <strong>Save my notebook to move it</strong> to save one complete file (notes,
              colours, history, 30-day forgotten bin, skills, and crew notes), then click{" "}
              <strong>Open a notebook from another computer</strong> on your new PC to add or
              replace safely.
            </li>
            <li>
              <strong>Safe uninstall:</strong> Uninstalling {BRAND.appName} keeps your notebook on your
              computer by default so reinstalling never loses your notes.
            </li>
          </ul>
          <div className="help-card-footer">
            <button type="button" className="btn btn-secondary btn-sm" onClick={onOpenSettings}>
              Open Settings &amp; Backups
              <ArrowRight size={14} aria-hidden="true" />
            </button>
          </div>
        </section>

        {/* 6. More — Long notes, projects, and bringing a notes folder */}
        <section className="panel-card help-card" aria-labelledby="help-more-heading">
          <div className="panel-title-group">
            <FileText size={18} className="icon-green" aria-hidden="true" />
            <h2 id="help-more-heading">6. Want long notes and projects? Turn on More</h2>
          </div>
          <p className="muted-copy">
            By default, {BRAND.appName} stays simple and calm. Whenever you want a full personal
            library too, open <strong>Settings</strong> and tick{" "}
            <strong>Show More features (Notes and Projects)</strong>:
          </p>
          <ul className="help-steps-list">
            <li>
              <strong>Notes:</strong> Write long notes with headings and checklists, saved as plain{" "}
              <code>.md</code> files you can open in Notepad or Obsidian anytime.
            </li>
            <li>
              <strong>Projects:</strong> Pick right back up with each project&apos;s goal, next
              step, open tasks, and what changed since you last looked.
            </li>
            <li>
              <strong>Bring a notes folder:</strong> Copy an existing folder of <code>.md</code> or{" "}
              <code>.txt</code> notes into your library without touching your original folder.
            </li>
          </ul>
          <div className="help-card-footer">
            <button type="button" className="btn btn-secondary btn-sm" onClick={onOpenSettings}>
              Turn on More in Settings
              <ArrowRight size={14} aria-hidden="true" />
            </button>
          </div>
        </section>

        {/* 7. Your AI team — helpers working together, proof, and checks */}
        <section className="panel-card help-card" aria-labelledby="help-team-heading">
          <div className="panel-title-group">
            <FileText size={18} className="icon-green" aria-hidden="true" />
            <h2 id="help-team-heading">7. Your AI team</h2>
          </div>
          <p className="muted-copy">
            If you use more than one AI helper, they can share your notebook and leave each other
            notes. With More turned on you&apos;ll find three extra screens:
          </p>
          <ul className="help-steps-list">
            <li>
              <strong>Your AI team:</strong> see which helpers are working right now, read what
              they left for you, and reply. A helper&apos;s name is what its app says about itself
              until you tap <strong>That&apos;s right</strong> or rename it. You can pause a helper
              so it can read but not write.
            </li>
            <li>
              <strong>Proof board:</strong> things your helpers believe, and whether anyone has
              checked them. A helper can say &quot;I think this is true&quot;, but only you can mark
              it proven, and only you can turn a suggested rule into a real one.
            </li>
            <li>
              <strong>Checks:</strong> dates that have passed, &quot;next week&quot; in old notes,
              files that have moved, and links to notes you replaced. All checked on this
              computer; nothing is looked up online.
            </li>
          </ul>
          <p className="muted-copy">
            A message from one helper is only ever a suggestion. Helpers can&apos;t give each other
            orders in your name, and anything they remove can be brought back for 30 days.
          </p>
        </section>

        {/* 8. Privacy, capture and skills */}
        <section className="panel-card help-card" aria-labelledby="help-privacy-heading">
          <div className="panel-title-group">
            <FileText size={18} className="icon-green" aria-hidden="true" />
            <h2 id="help-privacy-heading">8. Privacy, capture and skills</h2>
          </div>
          <ul className="help-steps-list">
            <li>
              <strong>Who can see a note:</strong> open a note and choose Normal, Private (your AI
              can use it but is told to keep it between you), or Has secrets (your AI never sees
              it). Only you can change this.
            </li>
            <li>
              <strong>Passwords are hidden:</strong> anything that looks like a password, PIN, door
              code, key or card number is shown to your AI as [hidden secret]. Dates, phone numbers
              and prices are left alone.
            </li>
            <li>
              <strong>Capture:</strong> save a .txt or .md file into your inbox folder (for example
              from your phone through a cloud drive) and it&apos;s filed into your notes within
              about 5 minutes. Stash never changes or deletes the files in that folder.
            </li>
            <li>
              <strong>Skills:</strong> short how-to steps your AI loads when it needs them. Write
              your own, or approve the ones your AI suggests. Nothing it suggests is used until you
              approve it.
            </li>
          </ul>
        </section>
      </div>
    </div>
  );
}
