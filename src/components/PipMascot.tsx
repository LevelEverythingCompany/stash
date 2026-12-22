import { BRAND } from "../brand";
import type { PipMood } from "../types";

interface PipMascotProps {
  mood?: PipMood;
  size?: number;
  className?: string;
}

const MOOD_LABEL: Record<PipMood, string> = {
  happy: `${BRAND.mascotName} the ${BRAND.mascotSpecies} smiling with an open notebook`,
  thinking: `${BRAND.mascotName} the ${BRAND.mascotSpecies} thinking carefully`,
  unsure: `${BRAND.mascotName} the ${BRAND.mascotSpecies} looking gently curious and unsure`,
  proud: `${BRAND.mascotName} the ${BRAND.mascotSpecies} smiling proudly with a gold star`,
};

/**
 * Pip — our original pocket-owl librarian mascot.
 * Designed as a warm, friendly inline SVG with four expressive moods.
 */
export function PipMascot({ mood = "happy", size = 84, className = "" }: PipMascotProps) {
  const headTilt = mood === "thinking" ? -4 : mood === "unsure" ? 5 : 0;

  return (
    <svg
      width={size}
      height={size}
      viewBox="0 0 120 120"
      fill="none"
      xmlns="http://www.w3.org/2000/svg"
      role="img"
      aria-label={MOOD_LABEL[mood]}
      className={`pip-mascot pip-mood-${mood} ${className}`.trim()}
    >
      {/* Soft warm halo backdrop */}
      <circle cx="60" cy="62" r="50" fill="#F2E9D8" style={{ fill: "var(--pip-halo-outer, #F2E9D8)" }} />
      <circle cx="60" cy="62" r="44" fill="#FAF4E8" style={{ fill: "var(--pip-halo-inner, #FAF4E8)" }} />

      {/* Little feet tucked under */}
      <ellipse cx="48" cy="100" rx="7" ry="4" fill="#D99B38" />
      <ellipse cx="72" cy="100" rx="7" ry="4" fill="#D99B38" />

      {/* Main owl group with gentle mood tilt */}
      <g transform={`rotate(${headTilt} 60 62)`}>
        {/* Ear tufts */}
        <path d="M32 39 C28 24, 42 22, 46 33 Z" fill="#C97E3B" />
        <path d="M88 39 C92 24, 78 22, 74 33 Z" fill="#C97E3B" />

        {/* Left & right wings */}
        <ellipse cx="29" cy="70" rx="10" ry="20" transform="rotate(14 29 70)" fill="#C97E3B" />
        <ellipse cx="91" cy="70" rx="10" ry="20" transform="rotate(-14 91 70)" fill="#C97E3B" />

        {/* Plump warm honey-amber body */}
        <ellipse cx="60" cy="64" rx="32" ry="34" fill="#DE964E" />

        {/* Cozy cream belly */}
        <ellipse cx="60" cy="76" rx="21" ry="20" fill="#FFF8EC" />

        {/* Teal librarian scarf */}
        <path
          d="M36 65 Q60 73 84 65 Q83 72 60 77 Q37 72 36 65 Z"
          fill="#2B6E57"
        />
        <path d="M68 72 L75 70 L78 83 L70 84 Z" fill="#235A47" />

        {/* Cream face discs */}
        <circle cx="47" cy="49" r="14" fill="#FFFDF8" />
        <circle cx="73" cy="49" r="14" fill="#FFFDF8" />

        {/* Soft rosy cheeks */}
        <ellipse cx="36" cy="57" rx="4.5" ry="2.6" fill="#F2B49A" opacity="0.7" />
        <ellipse cx="84" cy="57" rx="4.5" ry="2.6" fill="#F2B49A" opacity="0.7" />

        {/* Eyes vary by mood */}
        {mood === "proud" ? (
          <>
            <path
              d="M41 50 Q47 43 53 50"
              stroke="#2C2E33"
              strokeWidth="3.2"
              strokeLinecap="round"
              fill="none"
            />
            <path
              d="M67 50 Q73 43 79 50"
              stroke="#2C2E33"
              strokeWidth="3.2"
              strokeLinecap="round"
              fill="none"
            />
          </>
        ) : mood === "thinking" ? (
          <>
            <circle cx="49" cy="46.5" r="5.5" fill="#2C2E33" />
            <circle cx="75" cy="46.5" r="5.5" fill="#2C2E33" />
            <circle cx="51" cy="44.5" r="2" fill="#FFFFFF" />
            <circle cx="77" cy="44.5" r="2" fill="#FFFFFF" />
            <path
              d="M39 39 Q47 36 53 39"
              stroke="#8F5524"
              strokeWidth="2.2"
              strokeLinecap="round"
            />
            <path
              d="M67 37 Q74 34 81 38"
              stroke="#8F5524"
              strokeWidth="2.2"
              strokeLinecap="round"
            />
          </>
        ) : mood === "unsure" ? (
          <>
            <circle cx="47" cy="49.5" r="5.5" fill="#2C2E33" />
            <circle cx="73" cy="49.5" r="5.5" fill="#2C2E33" />
            <circle cx="48.8" cy="47.5" r="2" fill="#FFFFFF" />
            <circle cx="74.8" cy="47.5" r="2" fill="#FFFFFF" />
            <path
              d="M39 40 Q46 37 52 39"
              stroke="#8F5524"
              strokeWidth="2.2"
              strokeLinecap="round"
            />
            <path
              d="M67 39 Q74 35 81 40"
              stroke="#8F5524"
              strokeWidth="2.2"
              strokeLinecap="round"
            />
          </>
        ) : (
          <>
            <circle cx="47" cy="49" r="5.8" fill="#2C2E33" />
            <circle cx="73" cy="49" r="5.8" fill="#2C2E33" />
            <circle cx="49" cy="46.8" r="2.2" fill="#FFFFFF" />
            <circle cx="75" cy="46.8" r="2.2" fill="#FFFFFF" />
          </>
        )}

        {/* Friendly little golden beak */}
        <path d="M56 54 L64 54 L60 61 Z" fill="#F2B840" stroke="#D18E22" strokeWidth="1" />

        {/* Tiny open notebook held in front */}
        <g transform="translate(42, 79)">
          <path d="M0 3 Q9 0 18 3 L18 17 Q9 14 0 17 Z" fill="#FFFFFF" stroke="#2B6E57" strokeWidth="1.8" />
          <path d="M18 3 Q27 0 36 3 L36 17 Q27 14 18 17 Z" fill="#FFFFFF" stroke="#2B6E57" strokeWidth="1.8" />
          <line x1="4" y1="7" x2="14" y2="7" stroke="#9BBAA9" strokeWidth="1.5" strokeLinecap="round" />
          <line x1="4" y1="11" x2="13" y2="11" stroke="#9BBAA9" strokeWidth="1.5" strokeLinecap="round" />
          <line x1="22" y1="7" x2="32" y2="7" stroke="#E0A53C" strokeWidth="1.5" strokeLinecap="round" />
          <line x1="22" y1="11" x2="30" y2="11" stroke="#9BBAA9" strokeWidth="1.5" strokeLinecap="round" />
        </g>
      </g>

      {/* Mood accents floating softly outside */}
      {mood === "unsure" && (
        <g transform="translate(88, 12)">
          <circle cx="13" cy="13" r="12" fill="#FEF5DC" stroke="#E09A1F" strokeWidth="2" />
          <text
            x="13"
            y="18"
            textAnchor="middle"
            fontSize="15"
            fontWeight="700"
            fill="#8A5600"
            fontFamily="system-ui, sans-serif"
          >
            ?
          </text>
        </g>
      )}

      {mood === "thinking" && (
        <g>
          <circle cx="96" cy="26" r="3" fill="#2B6E57" opacity="0.55" />
          <circle cx="104" cy="18" r="4.5" fill="#2B6E57" opacity="0.8" />
        </g>
      )}

      {mood === "proud" && (
        <g transform="translate(88, 12)">
          <circle cx="13" cy="13" r="12" fill="#E7F6EE" stroke="#2B9E68" strokeWidth="2" />
          <path
            d="M13 6 L14.9 10.2 L19.5 10.7 L16 13.7 L17 18.2 L13 15.8 L9 18.2 L10 13.7 L6.5 10.7 L11.1 10.2 Z"
            fill="#E5A224"
          />
        </g>
      )}
    </svg>
  );
}
