import React from "react";
import type { ViewState } from "../../bindings/ViewState";
import { formatTime } from "../../lib/time";
import { PANEL, SIDE } from "./theme";
import { BaronIcon, ElementIcon, GrubIcon, HeraldIcon } from "./icons";

// How long the drake timer says "<team> took it" after a dragon is taken.
const TAKEN_LABEL_SECS = 20;

/**
 * Baron (top-left) and dragon (top-right) respawn timers. Right after a
 * dragon is taken, the drake timer says which team took it. (The soul is
 * shown by the scoreboard, on the owner's side.)
 */
const ObjectiveTimers: React.FC<{ state?: ViewState }> = ({ state }) => {
  const game = state?.game;
  const gametime = game?.game_time ?? 0;
  const drake = game?.next_drake;
  const drakeTime = (drake?.respawn_time ?? 300) - gametime;
  // The rift's element once it transforms (after the 2nd dragon); after a soul, the next dragon is the Elder.
  const soul = drake?.soul ?? null;
  const soulOwner = drake?.soul_owner ?? null;
  const nextDrake = soulOwner ? "Elder" : soul;
  const teamName = (side: "blue" | "red") => (side === "blue" ? state?.teams.blue : state?.teams.red) ?? side;

  // Right after a take: "<team> 獲得" in the team's colour instead of the dragon's name.
  const taken = drake?.last_taken;
  const justTaken = taken && gametime - taken.time < TAKEN_LABEL_SECS ? taken : null;

  const baronName = game?.next_baron.name ?? "Grub";
  const baronTime = (game?.next_baron.respawn_time ?? 330) - gametime;

  return (
    <>
      {/* バロン(グラブ・ヘラルド)のリスポーンタイマー */}
      <div className="absolute top-2 left-2">
        <Timer side="left" icon={<BaronSideIcon name={baronName} />} label={baronName} time={formatTime(baronTime, true)} />
      </div>

      {/* 右端: ドラゴンのタイマー(ソウルはスコアバーの外側、獲得チームの側に出す) */}
      <div className="absolute top-2 right-2">
        <Timer
          side="right"
          icon={<ElementIcon element={nextDrake} className="w-7 h-7" />}
          label={justTaken ? `${teamName(justTaken.side)} 獲得` : (nextDrake ?? "Drake")}
          labelClass={justTaken ? SIDE[justTaken.side].text : "arcane-gold"}
          time={formatTime(drakeTime, true)}
        />
      </div>
    </>
  );
};

/** The top-left timer's objective: voidgrubs, then the Herald, then Baron. */
const BaronSideIcon: React.FC<{ name: string }> = ({ name }) => {
  const Icon = name === "Grub" ? GrubIcon : name === "Herald" ? HeraldIcon : BaronIcon;
  return (
    <span className="arcane-gold inline-flex">
      <Icon className="w-7 h-7" title={name} />
    </span>
  );
};

const Timer: React.FC<{
  side: "left" | "right";
  icon: React.ReactNode;
  label: string;
  labelClass?: string;
  time: string;
}> = ({ side, icon, label, labelClass = "arcane-gold", time }) => (
  <div
    className={`${PANEL} ${side === "left" ? "flex-row pr-3" : "flex-row-reverse pl-3"} flex items-center gap-2 rounded-md p-1.5`}
  >
    <div className="arcane-frame w-11 h-11 rounded-sm overlay-bg-well flex items-center justify-center">{icon}</div>
    <div className="flex flex-col items-center min-w-14">
      <span className="arcane-num text-2xl font-bold text-white leading-tight">{time}</span>
      <span className={`arcane-title text-[10px] font-bold uppercase whitespace-nowrap ${labelClass}`}>{label}</span>
    </div>
  </div>
);

export default ObjectiveTimers;
