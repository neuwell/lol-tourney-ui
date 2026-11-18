import React from "react";
import type { ViewState } from "../../bindings/ViewState";
import type { TeamScore } from "../../bindings/TeamScore";
import { formatTime } from "../../lib/time";
import { PANEL, SIDE, type Side } from "./theme";
import { ElementIcon, elementHex, GoldIcon, GrubIcon, InhibitorIcon, TowerIcon } from "./icons";
import type { TeamBase } from "../../bindings/TeamBase";
import type { Structure } from "../../bindings/Structure";
import SlideDown from "./SlideDown";
import Clock from "./Clock";
import { teamGold, useDataDragonVersion, useItemCosts } from "../../hooks/useDataDragonVersion";

const Stat: React.FC<{ icon: React.ReactNode; value: React.ReactNode; large?: boolean }> = ({ icon, value, large }) => (
  <div className="flex items-center gap-1.5">
    <span className="arcane-gold">{icon}</span>
    <span className={`arcane-num font-bold ${large ? "text-2xl" : "text-lg"}`}>{value}</span>
  </div>
);

// The three dragons before the soul, growing towards the soul slot.
const DRAGON_SLOTS = ["w-[18px] h-[18px]", "w-[21px] h-[21px]", "w-6 h-6"];
const DRAGON_ICONS = ["w-3.5 h-3.5", "w-4 h-4", "w-5 h-5"];

/** The first three elemental dragons, in fixed slots: an empty slot is a dashed ring. */
const DragonSlots: React.FC<{ dragons: string[]; side: Side }> = ({ dragons, side }) => (
  // Oldest at the outer edge, so the row grows towards the soul slot (mirrored for red).
  <div className={`flex items-center gap-1 ${side === "blue" ? "" : "flex-row-reverse"}`}>
    {DRAGON_SLOTS.map((size, i) => {
      const kind = dragons[i];
      return (
        <span
          key={i}
          className={`${size} flex items-center justify-center rounded-full ${
            kind === undefined ? "border border-dashed border-white/25" : ""
          }`}
        >
          {/* Unknown elements (entered by hand before the rift transformed) get the plain dragon. */}
          {kind !== undefined && <ElementIcon element={kind} className={DRAGON_ICONS[i]} />}
        </span>
      );
    })}
  </div>
);

/**
 * The fourth slot, the soul: a large medallion between towers and gold.
 * Empty, a dashed ring with the rift's soul element faintly inside (once the
 * rift has transformed); taken, an opaque disc in the element's colour with
 * an element-and-gold double ring and "SOUL" under it, so it reads clearly
 * over whatever the game shows behind the bar.
 */
const SoulSlot: React.FC<{ element: string | null; taken: boolean }> = ({ element, taken }) => {
  const hex = elementHex(element) ?? "#d9bd82";
  return (
    <div className="flex items-center shrink-0">
      {taken ? (
        <div
          title="Dragon Soul"
          className="relative w-12 h-12 rounded-full bg-[#15161b] flex items-center justify-center"
          style={{ boxShadow: `0 0 0 2px ${hex}, 0 0 0 3.5px #15161b, 0 0 0 4.5px #d9bd82` }}
        >
          <div className="absolute inset-0 rounded-full" style={{ background: `${hex}40` }} />
          <ElementIcon element={element} className="relative w-7 h-7 -mt-1" />
          {/* A tag on the bottom rim (centred by flex: OBS may ignore `translate`, see below). */}
          <div className="absolute inset-x-0 -bottom-1.5 flex justify-center">
            <span className="px-1 rounded-sm bg-[#15161b] border border-[#d9bd82]/70 arcane-title arcane-gold text-[8px] font-bold leading-[11px]">
              SOUL
            </span>
          </div>
        </div>
      ) : (
        <div className="w-12 h-12 rounded-full border-2 border-dashed border-white/20 flex items-center justify-center">
          {element && (
            <span className="opacity-30">
              <ElementIcon element={element} className="w-7 h-7" />
            </span>
          )}
        </div>
      )}
    </div>
  );
};

/**
 * One team's half, mirrored for red so both read outward-in:
 * name over voidgrubs | towers over the first three dragons | soul slot | gold.
 */
const TeamHalf: React.FC<{
  side: Side;
  name: string;
  score?: TeamScore;
  hasSoul: boolean;
  soulElement: string | null;
  fallbackGold: number | null;
}> = ({ side, name, score, hasSoul, soulElement, fallbackGold }) => {
  // A TeamScore field is null until something provides it (gold: the
  // scoreboard OCR, or else the players' item values; voidgrubs: the
  // announcement OCR); it starts from 0 like a fresh game.
  const gold = (score?.gold ?? fallbackGold ?? 0) / 1000;
  // Elders aren't listed here (their buff shows in the drake timer's area).
  const dragons = (score?.dragons ?? []).filter((kind) => kind !== "Elder");
  // The fourth elemental dragon secures the soul.
  const taken = hasSoul || dragons.length >= 4;
  const blue = side === "blue";
  return (
    <div className={`flex-1 flex items-stretch gap-4 text-white ${blue ? "" : "flex-row-reverse"}`}>
      <div className={`flex-1 min-w-0 flex flex-col ${blue ? "items-start" : "items-end"}`}>
        <div className="h-12 flex items-center">
          <span className={`arcane-title text-xl font-black uppercase ${SIDE[side].text}`}>{name}</span>
        </div>
        <div className="h-7 flex items-center [&_span.arcane-num]:text-base">
          <Stat icon={<GrubIcon title="Voidgrubs" className="w-4 h-4" />} value={score?.grubs ?? 0} />
        </div>
      </div>
      <div className={`flex flex-col ${blue ? "items-end" : "items-start"}`}>
        <div className="h-12 flex items-center">
          <Stat icon={<TowerIcon title="Towers" />} value={score?.towers ?? 0} />
        </div>
        <div className="h-7 flex items-center">
          <DragonSlots dragons={dragons} side={side} />
        </div>
      </div>
      <SoulSlot element={taken ? (dragons[3] ?? soulElement) : soulElement} taken={taken} />
      {/* Gold is the most important, so larger and next to the kills. */}
      <div className="flex items-center">
        <Stat icon={<GoldIcon title="Gold" className="w-6 h-6" />} value={`${gold.toFixed(1)}k`} large />
      </div>
    </div>
  );
};

/** One inhibitor or nexus turret: gold while standing, greyed out with a respawn countdown while down. */
const StructureCell: React.FC<{ s: Structure; now: number; icon: React.ReactNode; side: Side }> = ({
  s,
  now,
  icon,
  side,
}) => (
  <div className="flex flex-col items-center w-7">
    {/* Standing: the team's colour; down: grey with the respawn countdown. */}
    <span className={s.destroyed ? "text-[#ffffff40]" : SIDE[side].text}>{icon}</span>
    <Clock
      text={s.destroyed && s.respawn_time !== null ? formatTime(s.respawn_time - now) : ""}
      className="arcane-num text-[11px] leading-tight text-[#ffffffd9] h-3.5"
    />
  </div>
);

/** A team's inhibitors (top, mid, bot) and nexus turrets, shown while any of its inhibitors is down. */
const BasePanel: React.FC<{ base: TeamBase; now: number; side: Side }> = ({ base, now, side }) => {
  const inhibitors = base.inhibitors.map((s, i) => (
    <StructureCell key={`i${i}`} s={s} now={now} side={side} icon={<InhibitorIcon title={["Top", "Mid", "Bot"][i]} />} />
  ));
  const nexus = base.nexus_turrets.map((s, i) => (
    <StructureCell key={`n${i}`} s={s} now={now} side={side} icon={<TowerIcon title="Nexus turret" />} />
  ));
  // Inhibitors next to the bar, nexus turrets on the outside (mirrored for blue).
  return (
    <div
      className={`${PANEL} relative rounded-b-md h-12 flex items-center gap-0.5 ${
        side === "blue" ? "flex-row-reverse px-1.5" : "px-1.5"
      }`}
    >
      {inhibitors}
      <div className="arcane-rule-v self-stretch my-2 mx-0.5" />
      {nexus}
    </div>
  );
};

/** Top-centre bar: team names, objectives, kills and the game clock. */
const Scoreboard: React.FC<{ state?: ViewState }> = ({ state }) => {
  const game = state?.game;
  const blue = game?.scoreboard.blue;
  const red = game?.scoreboard.red;
  const soulOwner = game?.next_drake.soul_owner ?? null;
  const soulElement = game?.next_drake.soul ?? null;
  // Team gold when the scoreboard couldn't be read: the players' gold as the stats table shows it.
  const itemCosts = useItemCosts(useDataDragonVersion());
  const fallbackGold = (side: Side) => teamGold(game?.roster[side] ?? [], itemCosts);

  return (
    // Centred by left/right 0 and auto margins rather than a translate: OBS's
    // built-in browser can be an older Chromium that ignores Tailwind 4's
    // `translate` property, which left the bar shifted right.
    <div className="absolute top-0 left-0 right-0 mx-auto w-[920px]">
      <div className={`relative flex items-stretch ${PANEL} rounded-b-lg overflow-hidden`}>
        {/* Side colour bars that fade out top and bottom. */}
        <div className={`absolute left-0 inset-y-2 w-1 rounded-full ${SIDE.blue.accent}`} />
        <div className={`absolute right-0 inset-y-2 w-1 rounded-full ${SIDE.red.accent}`} />

        <div className="flex-1 pl-6 pr-4">
          <TeamHalf side="blue" name={state?.teams.blue ?? "Blue"} score={blue} hasSoul={soulOwner === "blue"} soulElement={soulElement} fallbackGold={fallbackGold("blue")} />
        </div>

        <div className="arcane-rule-v my-2" />
        <div className="w-44 flex flex-col items-center justify-center py-1">
          <div className="flex items-center gap-3">
            <span className="arcane-num text-4xl font-black text-[#cfe4ff]">{blue?.kills ?? 0}</span>
            <span className="arcane-star text-sm">✦</span>
            <span className="arcane-num text-4xl font-black text-[#ffd3da]">{red?.kills ?? 0}</span>
          </div>
          <Clock text={formatTime(game?.game_time ?? 0)} className="arcane-num arcane-gold text-sm font-bold" />
        </div>
        <div className="arcane-rule-v my-2" />

        <div className="flex-1 pl-4 pr-6">
          <TeamHalf side="red" name={state?.teams.red ?? "Red"} score={red} hasSoul={soulOwner === "red"} soulElement={soulElement} fallbackGold={fallbackGold("red")} />
        </div>
      </div>

      {/* Outside the bar on each team's side: its base, while one of its inhibitors is down. */}
      {(["blue", "red"] as const).map((side) => {
        const base = game?.bases?.[side];
        const showBase = Boolean(base?.inhibitors.some((s) => s.destroyed));
        // Drops in from the top when it appears and slides back up when it goes.
        return (
          <div
            key={side}
            className={`absolute top-0 w-max flex items-start gap-2 ${
              side === "blue" ? "right-full mr-2 flex-row-reverse" : "left-full ml-2"
            }`}
          >
            <SlideDown show={showBase}>
              {base && <BasePanel base={base} now={game?.game_time ?? 0} side={side} />}
            </SlideDown>
          </div>
        );
      })}
    </div>
  );
};

export default Scoreboard;
