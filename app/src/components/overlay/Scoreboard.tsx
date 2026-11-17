import React from "react";
import type { ViewState } from "../../bindings/ViewState";
import type { TeamScore } from "../../bindings/TeamScore";
import { formatTime } from "../../lib/time";
import { PANEL, SIDE, type Side } from "./theme";
import { ElementIcon, GoldIcon, GrubIcon, InhibitorIcon, TowerIcon } from "./icons";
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

/** Index of the dragon that secured the soul: the fourth elemental (non-Elder) one. */
const soulDragonIndex = (dragons: string[]) => {
  let elemental = 0;
  return dragons.findIndex((kind) => kind !== "Elder" && ++elemental === 4);
};

const Dragons: React.FC<{ dragons: string[]; side: Side; hasSoul: boolean }> = ({ dragons: taken, side, hasSoul }) => {
  // Elders aren't listed here (their buff shows in the drake timer's area).
  const dragons = taken.filter((kind) => kind !== "Elder");
  const soulAt = hasSoul ? soulDragonIndex(dragons) : -1;
  return (
    <div className={`flex gap-1 ${side === "blue" ? "flex-row-reverse" : ""}`}>
      {dragons.map((kind, i) => (
        // Unknown elements (entered by hand before the rift transformed) get the plain dragon.
        // The soul dragon is ringed in gold.
        <span
          key={i}
          title={i === soulAt ? "Dragon Soul" : undefined}
          className={`w-6 h-6 flex items-center justify-center rounded-full ${
            i === soulAt ? "ring-[1.5px] ring-[#d9bd82] overlay-bg-well" : ""
          }`}
        >
          <ElementIcon element={kind} className={i === soulAt ? "w-4 h-4" : "w-5 h-5"} />
        </span>
      ))}
    </div>
  );
};

/** One team's half: name and stats, mirrored for red so both read outward-in. */
const TeamHalf: React.FC<{ side: Side; name: string; score?: TeamScore; hasSoul: boolean; fallbackGold: number | null }> = ({
  side,
  name,
  score,
  hasSoul,
  fallbackGold,
}) => {
  // A TeamScore field is null until something provides it (gold: the
  // scoreboard OCR, or else the players' item values; voidgrubs: the
  // announcement OCR); it starts from 0 like a fresh game.
  const gold = (score?.gold ?? fallbackGold ?? 0) / 1000;
  // Outer edge -> centre: name, towers, gold (gold is the most important, so larger and next to the kills).
  const stats = [
    <Stat key="towers" icon={<TowerIcon title="Towers" />} value={score?.towers ?? 0} />,
    <Stat key="gold" icon={<GoldIcon title="Gold" className="w-6 h-6" />} value={`${gold.toFixed(1)}k`} large />,
  ];
  const grubs = (
    <Stat key="grubs" icon={<GrubIcon title="Voidgrubs" className="w-4 h-4" />} value={score?.grubs ?? 0} />
  );
  const blue = side === "blue";
  return (
    <div className="flex-1 flex flex-col">
      <div className={`flex items-center justify-between gap-5 h-12 ${blue ? "" : "flex-row-reverse"}`}>
        <span className={`arcane-title text-xl font-black uppercase ${SIDE[side].text}`}>{name}</span>
        <div className={`flex items-center gap-4 text-white ${blue ? "" : "flex-row-reverse"}`}>{stats}</div>
      </div>
      {/* Second row: voidgrubs at the outer edge, dragons towards the centre. */}
      <div className={`h-7 flex items-center justify-between text-white ${blue ? "" : "flex-row-reverse"}`}>
        <div className="[&_span.arcane-num]:text-base">{grubs}</div>
        <Dragons dragons={score?.dragons ?? []} side={side} hasSoul={hasSoul} />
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
  // Team gold when the scoreboard couldn't be read: the players' gold as the stats table shows it.
  const itemCosts = useItemCosts(useDataDragonVersion());
  const fallbackGold = (side: Side) => teamGold(game?.roster[side] ?? [], itemCosts);

  return (
    // Centred by left/right 0 and auto margins rather than a translate: OBS's
    // built-in browser can be an older Chromium that ignores Tailwind 4's
    // `translate` property, which left the bar shifted right.
    <div className="absolute top-0 left-0 right-0 mx-auto w-[820px]">
      <div className={`relative flex items-stretch ${PANEL} rounded-b-lg overflow-hidden`}>
        {/* Side colour bars that fade out top and bottom. */}
        <div className={`absolute left-0 inset-y-2 w-1 rounded-full ${SIDE.blue.accent}`} />
        <div className={`absolute right-0 inset-y-2 w-1 rounded-full ${SIDE.red.accent}`} />

        <div className="flex-1 pl-6 pr-4">
          <TeamHalf side="blue" name={state?.teams.blue ?? "Blue"} score={blue} hasSoul={soulOwner === "blue"} fallbackGold={fallbackGold("blue")} />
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
          <TeamHalf side="red" name={state?.teams.red ?? "Red"} score={red} hasSoul={soulOwner === "red"} fallbackGold={fallbackGold("red")} />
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
