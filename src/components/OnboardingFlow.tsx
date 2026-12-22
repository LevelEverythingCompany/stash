import { useEffect, useRef, useState, type KeyboardEvent } from "react";
import { ArrowLeft, ArrowRight, ShieldCheck, Sparkles } from "lucide-react";
import { BRAND } from "../brand";
import { PipMascot } from "./PipMascot";
import { TrustBadge } from "./TrustBadge";

interface OnboardingFlowProps {
  onFinish: (loadDemo: boolean) => Promise<void>;
}

export function OnboardingFlow({ onFinish }: OnboardingFlowProps) {
  const [step, setStep] = useState<1 | 2 | 3>(1);
  const [busy, setBusy] = useState(false);
  const cardRef = useRef<HTMLDivElement | null>(null);

  useEffect(() => {
    const primary = cardRef.current?.querySelector<HTMLButtonElement>(".btn-primary");
    primary?.focus();
  }, [step]);

  function handleDialogKeyDown(e: KeyboardEvent<HTMLDivElement>) {
    if (e.key !== "Tab" || !cardRef.current) return;
    const focusable = Array.from(
      cardRef.current.querySelectorAll<HTMLElement>(
        'button:not(:disabled), [href], input:not(:disabled), select:not(:disabled), textarea:not(:disabled), [tabindex]:not([tabindex="-1"])',
      ),
    );
    if (focusable.length === 0) return;
    const first = focusable[0];
    const last = focusable[focusable.length - 1];
    if (e.shiftKey && document.activeElement === first) {
      e.preventDefault();
      last.focus();
    } else if (!e.shiftKey && document.activeElement === last) {
      e.preventDefault();
      first.focus();
    }
  }

  async function finish(loadDemo: boolean) {
    setBusy(true);
    try {
      await onFinish(loadDemo);
    } finally {
      setBusy(false);
    }
  }

  return (
    <div
      className="onboarding-backdrop"
      role="dialog"
      aria-modal="true"
      aria-labelledby="onboarding-title"
      onKeyDown={handleDialogKeyDown}
    >
      <div className="onboarding-card" ref={cardRef}>
        <div className="onboarding-progress" aria-label={`Step ${step} of 3`}>
          {[1, 2, 3].map((idx) => (
            <span
              key={idx}
              className={`progress-dot ${step === idx ? "active" : step > idx ? "done" : ""}`}
            />
          ))}
          <span className="muted-small progress-label">Step {step} of 3</span>
        </div>

        {step === 1 && (
          <div className="onboarding-body">
            <PipMascot mood="happy" size={116} />
            <h1 id="onboarding-title">Meet {BRAND.mascotName}, your AI&apos;s honest memory</h1>
            <p className="onboarding-lead">
              {BRAND.appName} gives your AI a friendly notebook you can open, read, and edit anytime — so you
              never have to start over from scratch.
            </p>
            <div className="onboarding-pill-note">
              <ShieldCheck size={18} aria-hidden="true" />
              <span>Everything stays privately on your computer. No accounts, no cloud uploads.</span>
            </div>
          </div>
        )}

        {step === 2 && (
          <div className="onboarding-body">
            <PipMascot mood="thinking" size={108} />
            <h1 id="onboarding-title">Three honest labels, zero guesswork</h1>
            <p className="onboarding-lead">
              Your AI always tells you how sure it is before answering:
            </p>
            <ul className="label-explain-list">
              <li>
                <TrustBadge label="green" />
                <span>Things you told your AI directly or confirmed recently.</span>
              </li>
              <li>
                <TrustBadge label="yellow" />
                <span>Older notes that gently invite a quick check-in.</span>
              </li>
              <li>
                <TrustBadge label="grey" />
                <span>When nothing matches, your AI says so and asks — never guesses.</span>
              </li>
            </ul>
          </div>
        )}

        {step === 3 && (
          <div className="onboarding-body">
            <PipMascot mood="proud" size={112} />
            <h1 id="onboarding-title">Try a sample notebook first</h1>
            <p className="onboarding-lead">
              Explore fictional notes about Maya&apos;s spring garden and book club before
              connecting any AI. Ask {BRAND.mascotName} a question, confirm an older note, and clear the sample
              whenever you&apos;re ready.
            </p>
            <div className="onboarding-final-actions">
              <button
                type="button"
                className="btn btn-primary btn-lg"
                disabled={busy}
                onClick={() => finish(true)}
              >
                <Sparkles size={17} aria-hidden="true" />
                {busy ? "Setting up..." : "Open sample notebook"}
              </button>
              <button
                type="button"
                className="btn btn-ghost"
                disabled={busy}
                onClick={() => finish(false)}
              >
                Start with an empty notebook
              </button>
            </div>
          </div>
        )}

        <div className="onboarding-footer">
          {step > 1 ? (
            <button
              type="button"
              className="btn btn-ghost"
              disabled={busy}
              onClick={() => setStep((s) => (s === 3 ? 2 : 1))}
            >
              <ArrowLeft size={16} aria-hidden="true" />
              Back
            </button>
          ) : (
            <span />
          )}

          {step < 3 && (
            <button
              type="button"
              className="btn btn-primary"
              onClick={() => setStep((s) => (s === 1 ? 2 : 3))}
            >
              Next
              <ArrowRight size={16} aria-hidden="true" />
            </button>
          )}
        </div>
      </div>
    </div>
  );
}
