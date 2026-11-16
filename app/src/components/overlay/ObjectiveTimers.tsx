import React from "react";
import type { ViewState } from "../../bindings/ViewState";
import { formatTime } from "../../lib/time";
import { PANEL } from "./theme";

/** Baron (top-left) and dragon (top-right) respawn timers. Unchanged from the previous overlay. */
const ObjectiveTimers: React.FC<{ state?: ViewState }> = ({ state }) => {
  const game = state?.game;
  const gametime = game?.game_time ?? 0;
  const drakeTime = (game?.next_drake.respawn_time ?? 300) - gametime;
  // Known once the rift transforms (after the 2nd dragon); icons are public/Dragon<Element>.png.
  const soul = game?.next_drake.soul ?? null;
  const baronName = game?.next_baron.name ?? "Grub";
  const baronTime = (game?.next_baron.respawn_time ?? 330) - gametime;

  return (
    <>
      {/* バロン(グラブ・ヘラルド)のリスポーンタイマー */}
      <Timer side="left" image={`${baronName}.jpg`} label={baronName} time={formatTime(baronTime, true)} />
      {/* ドラゴンのリスポーンタイマー(マップ変化後はソウルの属性) */}
      <Timer
        side="right"
        image={soul ? `Dragon${soul}.png` : "ElderDragon.jpg"}
        label={soul ?? "Drake"}
        time={formatTime(drakeTime, true)}
      />
    </>
  );
};

const Timer: React.FC<{ side: "left" | "right"; image: string; label: string; time: string }> = ({
  side,
  image,
  label,
  time,
}) => (
  <div
    className={`${PANEL} absolute top-2 ${side === "left" ? "left-2 flex-row" : "right-2 flex-row-reverse"} flex items-center gap-2 rounded-md p-1.5 pr-3 ${side === "right" ? "pl-3 pr-1.5" : ""}`}
  >
    <img
      src={image}
      alt={label}
      className="arcane-frame w-11 h-11 rounded-sm object-cover"
      onError={(e) => {
        e.currentTarget.src = "ElderDragon.jpg";
      }}
    />
    <div className="flex flex-col items-center min-w-14">
      <span className="arcane-num text-2xl font-bold text-white leading-tight">{time}</span>
      <span className="arcane-title arcane-gold text-[10px] font-bold uppercase">{label}</span>
    </div>
  </div>
);

export default ObjectiveTimers;
