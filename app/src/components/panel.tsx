import React from "react";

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

/** One line of text that never wraps or changes the layout's height; the full text is in the tooltip. */
export const Line: React.FC<{ children: React.ReactNode; title?: string; className?: string }> = ({ children, title, className = "" }) => (
  <span className={`block h-5 leading-5 truncate ${className}`} title={title}>
    {children}
  </span>
);
