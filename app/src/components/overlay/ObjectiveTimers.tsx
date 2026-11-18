import React from "react";
import type { ViewState } from "../../bindings/ViewState";
import { formatTime } from "../../lib/time";
import { PANEL, SIDE } from "./theme";
import { BaronIcon, ElementIcon, GrubIcon, HeraldIcon } from "./icons";
import CrossFade from "./CrossFade";
import Clock from "./Clock";
import { useLiveGameTime } from "../../hooks/useLiveGameTime";
import SlideDown from "./SlideDown";
import type { Buff } from "../../bindings/Buff";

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

  const baronBuff = game?.buffs?.baron ?? null;
  const elderBuff = game?.buffs?.elder ?? null;
  const liveTime = useLiveGameTime(gametime, Boolean(baronBuff || elderBuff));
  const buffLeft = (b: Buff) => formatBuffTime(b.expires_at - liveTime);

  const baronName = game?.next_baron.name ?? "Grub";
  const baronTime = (game?.next_baron.respawn_time ?? 480) - gametime;

  // Each column belongs to a side: left = blue, right = red. A buff shows on its
  // holder's side: in the objective's own slot when that's the holder's column
  // (blue Baron, red Elder), otherwise in an extra slot under the holder's
  // column (blue Elder, red Baron), while the objective's slot keeps its timer.
  const baronBuffPanel = (b: Buff) => (
    <BuffPanel
      buffSide={b.side}
      icon={
        <span className={`${SIDE[b.side].text} inline-flex`}>
          <BaronIcon className="w-7 h-7" title="Baron buff" />
        </span>
      }
      // The colour tells whose buff it is; the text says which.
      label="Baron Buff"
      time={buffLeft(b)}
    />
  );
  const elderBuffPanel = (b: Buff) => (
    <BuffPanel
      buffSide={b.side}
      icon={<ElementIcon element="Elder" className="w-7 h-7" title="Elder buff" colourClass={SIDE[b.side].text} />}
      label="Elder Buff"
      time={buffLeft(b)}
    />
  );
  const baronInOwnSlot = baronBuff?.side === "blue" ? baronBuff : null;
  const elderInOwnSlot = elderBuff?.side === "red" ? elderBuff : null;
  const elderUnderBaron = elderBuff?.side === "blue" ? elderBuff : null;
  const baronUnderDrake = baronBuff?.side === "red" ? baronBuff : null;
  // While an objective's buff is shown in the other column, its own slot keeps
  // its usual look but reads "SLAIN" instead of a respawn time.
  const baronText = baronUnderDrake ? "SLAIN" : formatTime(baronTime, true);
  const drakeText = elderUnderBaron ? "SLAIN" : formatTime(drakeTime, true);
  const baronTimer = (
    <Timer
      side="left"
      icon={<BaronSideIcon name={baronName} />}
      iconClass={baronUnderDrake ? SLAIN_ICON : ""}
      label={baronName}
      time={baronText}
    />
  );

  return (
    <>
      {/* 左上(青の列): バロン(グラブ・ヘラルド)。青のバロンバフはこの枠に、青のエルダーバフはこの下に。赤がバロンバフ中はタイマーに小さく「SLAIN」 */}
      <div className="absolute top-2 left-2 flex flex-col items-start gap-1.5">
        <Slot id={baronInOwnSlot ? "buff" : "timer"} live={baronText === "LIVE"}>{baronInOwnSlot ? baronBuffPanel(baronInOwnSlot) : baronTimer}</Slot>
        <ExtraSlot buff={elderUnderBaron}>{elderUnderBaron && elderBuffPanel(elderUnderBaron)}</ExtraSlot>
      </div>

      {/* 右上(赤の列): ドラゴン。赤のエルダーバフはこの枠に、赤のバロンバフはこの下に。青がエルダーバフ中はタイマーに小さく「SLAIN」 */}
      <div className="absolute top-2 right-2 flex flex-col items-end gap-1.5">
        <Slot id={elderInOwnSlot ? "buff" : "timer"} live={drakeText === "LIVE"}>
          {elderInOwnSlot ? (
            elderBuffPanel(elderInOwnSlot)
          ) : (
            <Timer
              side="right"
              icon={<ElementIcon element={nextDrake} className="w-7 h-7" />}
              iconClass={elderUnderBaron ? SLAIN_ICON : ""}
              label={justTaken ? `${teamName(justTaken.side)} 獲得` : (nextDrake ?? "Drake")}
              labelClass={justTaken ? SIDE[justTaken.side].text : "arcane-gold"}
              time={drakeText}
            />
          )}
        </Slot>
        <ExtraSlot buff={baronUnderDrake}>{baronUnderDrake && baronBuffPanel(baronUnderDrake)}</ExtraSlot>
      </div>
    </>
  );
};

/** A buff shown under the other objective's slot: drops in from behind it, slides away when it ends. */
const ExtraSlot: React.FC<{ buff: Buff | null; children: React.ReactNode }> = ({ buff, children }) => (
  <SlideDown show={buff !== null}>
    <div className={BUFF_SLOT}>{children}</div>
  </SlideDown>
);

/** Buff time left in seconds only: whole seconds above 10, one decimal from 10 down. */
const formatBuffTime = (secs: number) => {
  const left = Math.max(0, secs);
  return left > 10 ? String(Math.ceil(left)) : left.toFixed(1);
};

// One area per objective: its respawn timer, or (while it lasts) the buff it
// gave, which lays its parts out in one row and so is wider (about 1.5x) and
// stands out. While the objective is up ("LIVE") the timer stretches to 1.2x,
// between the two, so going live catches the eye. The width eases between them.
const SLOT = "w-[150px] h-14 transition-[width] duration-500 ease-in-out";
const LIVE_SLOT = "w-[180px] h-14 transition-[width] duration-500 ease-in-out";
const BUFF_SLOT = "w-[230px] h-14 transition-[width] duration-500 ease-in-out";

/** Swaps between timer and buff in the same place with a soft fade; `live` widens the timer. */
const Slot: React.FC<{ id: string; live?: boolean; children: React.ReactNode }> = ({ id, live, children }) => (
  <CrossFade id={id} className={`${id === "buff" ? BUFF_SLOT : live ? LIVE_SLOT : SLOT} z-10`}>
    {children}
  </CrossFade>
);

// Greys out an objective's icon while its slot reads "SLAIN".
const SLAIN_ICON = "grayscale opacity-40 transition-[filter,opacity] duration-500";

/** The top-left timer's objective: voidgrubs, then the Herald, then Baron. */
const BaronSideIcon: React.FC<{ name: string }> = ({ name }) => {
  const Icon = name === "Grub" ? GrubIcon : name === "Herald" ? HeraldIcon : BaronIcon;
  return (
    <span className="arcane-gold inline-flex">
      <Icon className="w-7 h-7" title={name} />
    </span>
  );
};

/** The objective's icon in its framed well. */
const IconWell: React.FC<{ icon: React.ReactNode; className?: string }> = ({ icon, className = "" }) => (
  <div
    className={`arcane-frame w-11 h-11 shrink-0 rounded-sm overlay-bg-well flex items-center justify-center overflow-hidden ${className}`}
  >
    {icon}
  </div>
);

/**
 * A buff, in one row from the screen's centre outwards: time left, buff name,
 * icon. Drawn in the holder's colour so it stands out from the timers; it sits
 * in the holder's column (blue left, red right).
 */
const BuffPanel: React.FC<{ buffSide: "blue" | "red"; icon: React.ReactNode; label: string; time: string }> = ({
  buffSide,
  icon,
  label,
  time,
}) => (
  <div
    // Opaque enough to hide the other layer while the slot cross-fades.
    className={`${PANEL} overlay-bg-solid relative w-full h-full flex items-center gap-2.5 rounded-md p-1.5 ${
      buffSide === "blue" ? "flex-row pr-3" : "flex-row-reverse pl-3"
    } ${SIDE[buffSide].buff}`}
  >
    <IconWell icon={icon} />
    <span className={`arcane-title flex-1 min-w-0 text-xs font-bold uppercase whitespace-nowrap text-center ${SIDE[buffSide].text}`}>
      {label}
    </span>
    {/* Fixed width so the name doesn't shift as the seconds tick down. */}
    <Clock text={time} className="arcane-num w-14 shrink-0 text-2xl font-bold text-white leading-tight" />
  </div>
);

const Timer: React.FC<{
  side: "left" | "right";
  icon: React.ReactNode;
  iconClass?: string;
  label: string;
  labelClass?: string;
  time: string;
}> = ({ side, icon, iconClass = "", label, labelClass = "arcane-gold", time }) => (
  <div
    // Opaque enough to hide the other layer while the slot cross-fades.
    className={`${PANEL} overlay-bg-solid relative w-full h-full ${side === "left" ? "flex-row pr-3" : "flex-row-reverse pl-3"} flex items-center gap-2 rounded-md p-1.5`}
  >
    <IconWell icon={icon} className={iconClass} />
    <div className="flex-1 flex flex-col items-center min-w-0">
      <Clock text={time} className="arcane-num text-2xl font-bold text-white leading-tight" />
      <span className={`arcane-title text-[10px] font-bold uppercase whitespace-nowrap ${labelClass}`}>{label}</span>
    </div>
  </div>
);

export default ObjectiveTimers;
