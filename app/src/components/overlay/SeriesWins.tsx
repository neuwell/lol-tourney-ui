import React from "react";
import type { Series } from "../../bindings/Series";
import type { Side } from "./theme";

/**
 * A team's games won in a best of 3 or 5: a mark for each it takes to win
 * the series, gold once won. Nothing in a best of 1. `className` sizes a mark.
 * They fill from the team's outer edge, or from the bottom when `vertical`.
 */
const SeriesWins: React.FC<{ series?: Series; side: Side; vertical?: boolean; className: string }> = ({ series, side, vertical, className }) => {
  if (!series || series.best_of <= 1) return null;
  const needed = Math.floor(series.best_of / 2) + 1;
  const direction = vertical ? "flex-col-reverse" : side === "red" ? "flex-row-reverse" : "";
  return (
    <div className={`flex gap-1 ${direction}`} role="img" aria-label={`${series[side]} / ${needed}`}>
      {Array.from({ length: needed }, (_, i) => (
        <span
          key={i}
          className={`rounded-[2px] ${className} ${i < series[side] ? "bg-[#d9bd82] shadow-[0_0_6px_#d9bd8280]" : "bg-white/20"}`}
        />
      ))}
    </div>
  );
};

export default SeriesWins;
