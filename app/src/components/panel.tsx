import React, { useEffect, useRef, useState } from "react";

/*
 * The Control Panel's look, shared by its tabs (GameStatus.tsx,
 * ReplayPanel.tsx): dark cards, fixed-size buttons and one-line status text.
 */

export type Side = "blue" | "red";

export const card = "bg-[#1b1d23] border border-[#2a2d36] rounded-lg px-4 py-3";
export const sectionTitle = "text-xs font-semibold text-[#8b90a0] uppercase tracking-wide mb-2";
export const muted = "text-[#8b90a0]";
export const faint = "text-[#5f6473]";
export const field = "h-8 bg-[#121318] border border-[#343845] rounded px-2 text-[#e6e8ee] placeholder:text-[#5f6473]";
export const code = "bg-[#121318] border border-[#2a2d36] rounded px-1.5 text-[#c9ccd6]";
export const button =
  "h-8 shrink-0 px-2 rounded text-sm font-medium whitespace-nowrap transition-colors disabled:opacity-35 disabled:cursor-not-allowed";
export const grey = `${button} bg-[#2a2d36] text-[#d6d9e2] hover:bg-[#343845] disabled:hover:bg-[#2a2d36]`;
// Team colours as on the overlay (overlay/theme.ts).
export const sideButton: Record<Side, string> = {
  blue: `${button} bg-[#2f6fc4] text-white hover:bg-[#3a7fd8] disabled:hover:bg-[#2f6fc4]`,
  red: `${button} bg-[#c23a52] text-white hover:bg-[#d4475f] disabled:hover:bg-[#c23a52]`,
};
export const sideText: Record<Side, string> = { blue: "text-[#8fbcf5]", red: "text-[#f5949f]" };

export const GOOD = "text-emerald-400";
export const WARN = "text-amber-400";
export const BAD = "text-rose-400";

/** An on/off button whose two states have the same size. */
export const Toggle: React.FC<{ on: boolean; onClick: () => void; labels?: [string, string]; className?: string }> = ({
  on,
  onClick,
  labels = ["ON", "OFF"],
  className = "w-20",
}) => (
  <button
    onClick={onClick}
    aria-pressed={on}
    className={`${button} ${className} ${on ? "bg-emerald-600 text-white hover:bg-emerald-500" : "bg-[#2a2d36] text-[#b4b8c4] hover:bg-[#343845]"}`}
  >
    {on ? labels[0] : labels[1]}
  </button>
);

/** How long a HoldButton is held before it acts (0.5 s). */
const HOLD_MS = 500;

/**
 * A button that acts only once held down for HOLD_MS (with the mouse, or Space
 * or Enter), so a stray click does nothing. A bar fills while it is held;
 * letting go or leaving the button before it is full cancels.
 */
export const HoldButton: React.FC<{
  onHold: () => void;
  disabled?: boolean;
  pressed?: boolean;
  title?: string;
  className?: string;
  children: React.ReactNode;
}> = ({ onHold, disabled = false, pressed, title, className = "", children }) => {
  const [holding, setHolding] = useState(false);
  // What it calls is the latest, without starting the wait again.
  const act = useRef(onHold);
  useEffect(() => {
    act.current = onHold;
  });
  useEffect(() => {
    if (!holding) return;
    if (disabled) {
      setHolding(false);
      return;
    }
    const timer = setTimeout(() => {
      setHolding(false);
      act.current();
    }, HOLD_MS);
    return () => clearTimeout(timer);
  }, [holding, disabled]);
  const cancel = () => setHolding(false);
  const isPress = (e: React.KeyboardEvent) => e.key === " " || e.key === "Enter";
  return (
    <button
      disabled={disabled}
      aria-pressed={pressed}
      title={title}
      onPointerDown={(e) => e.button === 0 && setHolding(true)}
      onPointerUp={cancel}
      onPointerLeave={cancel}
      onPointerCancel={cancel}
      onKeyDown={(e) => isPress(e) && !e.repeat && setHolding(true)}
      onKeyUp={(e) => isPress(e) && cancel()}
      onBlur={cancel}
      className={`${button} relative overflow-hidden select-none ${className}`}
    >
      <span
        className="absolute inset-0 origin-left bg-white/25"
        style={{ transform: `scaleX(${holding ? 1 : 0})`, transition: holding ? `transform ${HOLD_MS}ms linear` : "none" }}
        aria-hidden
      />
      <span className="relative">{children}</span>
    </button>
  );
};

/** One line of text that never wraps or changes the layout's height; the full text is in the tooltip. */
export const Line: React.FC<{ children: React.ReactNode; title?: string; className?: string }> = ({ children, title, className = "" }) => (
  <span className={`block h-5 leading-5 truncate ${className}`} title={title}>
    {children}
  </span>
);

/**
 * A small flat "?" that shows its explanation on hover (or keyboard focus),
 * in place of explanation text always on screen. `align` keeps the bubble
 * inside the window for marks near the right edge. Clicking it does nothing
 * (it may sit inside a button).
 */
export const Hint: React.FC<{ children: React.ReactNode; align?: "left" | "right" }> = ({ children, align = "left" }) => (
  <span
    className="group/hint relative inline-flex align-middle normal-case tracking-normal font-normal"
    tabIndex={0}
    aria-label="説明"
    onClick={(e) => e.stopPropagation()}
  >
    <span className="w-4 h-4 rounded-full border border-[#4a4f5c] text-[10px] font-semibold leading-none flex items-center justify-center text-[#8b90a0] cursor-help select-none group-hover/hint:border-[#d9bd82] group-hover/hint:text-[#d9bd82]">
      ?
    </span>
    <span
      role="tooltip"
      className={`pointer-events-none invisible opacity-0 transition-opacity duration-150 group-hover/hint:visible group-hover/hint:opacity-100 group-focus/hint:visible group-focus/hint:opacity-100 absolute top-6 ${
        align === "right" ? "right-0" : "left-0"
      } z-50 w-80 rounded-md border border-[#343845] bg-[#23262e] px-3 py-2 text-xs leading-relaxed text-[#c9ccd6] text-left whitespace-normal shadow-[0_8px_24px_#0008]`}
    >
      {children}
    </span>
  </span>
);
