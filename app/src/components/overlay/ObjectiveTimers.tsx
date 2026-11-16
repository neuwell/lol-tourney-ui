import React from "react";
import type { ViewState } from "../../bindings/ViewState";
import { formatTime } from "../../lib/time";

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
  {/* バロンのリスポーンタイマー */}
  <div className="fixed top left-0 w-30 h-12 bg-black/80 flex">
    <img src={baronName + ".jpg"} alt="Baron" className="w-12 h-12 mr-2" />
    <div className="flex flex-col items-center">
      <p className="text-2xl font-bold text-white">{formatTime(baronTime, true)}</p>
      <p className="text-xs text-gray-400 tracking-wide">{baronName} </p>
    </div>
  </div>

  {/* ドラゴンのリスポーンタイマー */}
  <div className="fixed top right-0 w-30 h-12 bg-black/80 flex justify-end">
    <div className="flex flex-col items-center">
      <p className="text-2xl font-bold text-white">{formatTime(drakeTime, true)}</p>
      <p className="text-xs text-gray-400 tracking-wide">{soul ?? "Drake"}</p>
    </div>
    <img
      src={soul ? `Dragon${soul}.png` : "ElderDragon.jpg"}
      alt={soul ?? "Drake"}
      className="w-12 h-12 ml-2"
      onError={(e) => { e.currentTarget.src = "ElderDragon.jpg"; }}
    />
  </div>
    </>
  );
};

export default ObjectiveTimers;
