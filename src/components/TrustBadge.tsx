import type { TrustLabel } from "../types";

interface TrustBadgeProps {
  label: TrustLabel;
  isReplaced?: boolean;
  isForgotten?: boolean;
  agedToYellow?: boolean;
}

export function TrustBadge({
  label,
  isReplaced = false,
  isForgotten = false,
  agedToYellow = false,
}: TrustBadgeProps) {
  if (isForgotten) {
    return (
      <span className="trust-badge trust-forgotten">
        <span className="trust-dot" aria-hidden="true" />
        Recently forgotten
      </span>
    );
  }

  if (isReplaced) {
    return (
      <span className="trust-badge trust-replaced">
        <span className="trust-dot" aria-hidden="true" />
        Set aside as old
      </span>
    );
  }

  if (label === "green") {
    return (
      <span className="trust-badge trust-green">
        <span className="trust-dot" aria-hidden="true" />
        I know this
      </span>
    );
  }

  if (label === "yellow") {
    return (
      <span
        className="trust-badge trust-yellow"
        title={agedToYellow ? "Older note — tap Confirm if it is still true" : "Needs a quick check"}
      >
        <span className="trust-dot" aria-hidden="true" />
        I think this
      </span>
    );
  }

  return (
    <span className="trust-badge trust-grey">
      <span className="trust-dot" aria-hidden="true" />
      I don&apos;t know this yet
    </span>
  );
}
