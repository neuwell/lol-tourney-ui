import React from "react";
import type { ViewState } from "../../bindings/ViewState";
import type { TeamScore } from "../../bindings/TeamScore";
import { formatTime } from "../../lib/time";
import { PANEL, SIDE, type Side } from "./theme";
import { ElementIcon, GoldIcon, GrubIcon, InhibitorIcon, TowerIcon } from "./icons";
import type { TeamBase } from "../../bindings/TeamBase";
import type { Structure } from "../../bindings/Structure";

// Shown while a TeamScore field is null, i.e. until the spectator-screen OCR provides it.
const PLACEHOLDER = {
  blue: { gold: 15200, grubs: 4, dragons: ["Chemtech"] },
  red: { gold: 14800, grubs: 2, dragons: ["Hextech", "Infernal"] },
};

const Stat: React.FC<{ icon: React.ReactNode; value: React.ReactNode; large?: boolean }> = ({ icon, value, large }) => (
  <div className="flex items-center gap-1.5">
    <span className="arcane-gold">{icon}</span>
    <span className={`arcane-num font-bold ${large ? "text-2xl" : "text-lg"}`}>{value}</span>
  </div>
);

const Dragons: React.FC<{ dragons: string[]; side: Side }> = ({ dragons, side }) => (
  <div className={`flex gap-1 ${side === "blue" ? "flex-row-reverse" : ""}`}>
    {dragons.map((kind, i) => (
      // Unknown elements (entered by hand before the rift transformed) get the plain dragon.
      <span key={i} className="w-6 h-6 flex items-center justify-center">
        <ElementIcon element={kind} className="w-5 h-5" />
      </span>
    ))}
  </div>
);

/** One team's half: name and stats, mirrored for red so both read outward-in. */
const TeamHalf: React.FC<{ side: Side; name: string; score?: TeamScore }> = ({ side, name, score }) => {
  const p = PLACEHOLDER[side];
  const gold = (score?.gold ?? p.gold) / 1000;
  // Outer edge -> centre: name, towers, gold (gold is the most important, so larger and next to the kills).
  const stats = [
    <Stat key="towers" icon={<TowerIcon title="Towers" />} value={score?.towers ?? 0} />,
    <Stat key="gold" icon={<GoldIcon title="Gold" className="w-6 h-6" />} value={`${gold.toFixed(1)}k`} large />,
  ];
  const grubs = (
    <Stat key="grubs" icon={<GrubIcon title="Voidgrubs" className="w-4 h-4" />} value={score?.grubs ?? p.grubs} />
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
        <Dragons dragons={score?.dragons ?? p.dragons} side={side} />
      </div>
    </div>
  );
};

/** One inhibitor or nexus turret: gold while standing, greyed out with a respawn countdown while down. */
const StructureCell: React.FC<{ s: Structure; now: number; icon: React.ReactNode }> = ({ s, now, icon }) => (
  <div className="flex flex-col items-center w-8">
    <span className={s.destroyed ? "text-white/25" : "arcane-gold"}>{icon}</span>
    <span className="arcane-num text-[11px] leading-tight text-white/85 h-3.5">
      {s.destroyed && s.respawn_time !== null ? formatTime(s.respawn_time - now) : ""}
    </span>
  </div>
);

/** A team's inhibitors (top, mid, bot) and nexus turrets, shown while any of its inhibitors is down. */
const BasePanel: React.FC<{ base: TeamBase; now: number; side: Side }> = ({ base, now, side }) => {
  const inhibitors = base.inhibitors.map((s, i) => (
    <StructureCell key={`i${i}`} s={s} now={now} icon={<InhibitorIcon title={["Top", "Mid", "Bot"][i]} />} />
  ));
  const nexus = base.nexus_turrets.map((s, i) => (
    <StructureCell key={`n${i}`} s={s} now={now} icon={<TowerIcon title="Nexus turret" />} />
  ));
  // Inhibitors next to the bar, nexus turrets on the outside (mirrored for blue).
  return (
    <div className={`${PANEL} relative rounded-b-md h-12 px-2 flex items-center gap-1 ${side === "blue" ? "flex-row-reverse" : ""}`}>
      {inhibitors}
      <div className="arcane-rule-v self-stretch my-2 mx-1" />
      {nexus}
    </div>
  );
};

/** Top-centre bar: team names, objectives, kills and the game clock. */
const Scoreboard: React.FC<{ state?: ViewState }> = ({ state }) => {
  const game = state?.game;
  const blue = game?.scoreboard.blue;
  const red = game?.scoreboard.red;
  const soul = game?.next_drake.soul;
  const soulOwner = game?.next_drake.soul_owner ?? null;

  return (
    <div className="absolute top-0 left-1/2 -translate-x-1/2 w-[820px]">
      <div className={`relative flex items-stretch ${PANEL} rounded-b-lg overflow-hidden`}>
        {/* Side colour bars that fade out top and bottom. */}
        <div className={`absolute left-0 inset-y-2 w-1 rounded-full ${SIDE.blue.accent}`} />
        <div className={`absolute right-0 inset-y-2 w-1 rounded-full ${SIDE.red.accent}`} />

        <div className="flex-1 pl-6 pr-4">
          <TeamHalf side="blue" name={state?.teams.blue ?? "Blue"} score={blue} />
        </div>

        <div className="arcane-rule-v my-2" />
        <div className="w-44 flex flex-col items-center justify-center py-1">
          <div className="flex items-center gap-3">
            <span className="arcane-num text-4xl font-black text-[#cfe4ff]">{blue?.kills ?? 0}</span>
            <span className="arcane-star text-sm">✦</span>
            <span className="arcane-num text-4xl font-black text-[#ffd3da]">{red?.kills ?? 0}</span>
          </div>
          <span className="arcane-num arcane-gold text-sm font-bold">{formatTime(game?.game_time ?? 0)}</span>
        </div>
        <div className="arcane-rule-v my-2" />

        <div className="flex-1 pl-4 pr-6">
          <TeamHalf side="red" name={state?.teams.red ?? "Red"} score={red} />
        </div>
      </div>

      {/* Outside the bar on each team's side: its base (while an inhibitor is down), then the soul. */}
      {(["blue", "red"] as const).map((side) => {
        const base = game?.bases[side];
        const showBase = base?.inhibitors.some((s) => s.destroyed);
        const showSoul = soul && soulOwner === side;
        if (!showBase && !showSoul) return null;
        return (
          <div
            key={side}
            className={`absolute top-0 w-max flex items-start gap-2 ${
              side === "blue" ? "right-full mr-2 flex-row-reverse" : "left-full ml-2"
            }`}
          >
            {showBase && base && <BasePanel base={base} now={game?.game_time ?? 0} side={side} />}
            {showSoul && (
              <div className={`${PANEL} relative rounded-b-md h-12 px-3 flex items-center gap-2`}>
                <ElementIcon element={soul} className="w-6 h-6" />
                <span className="arcane-title arcane-gold text-xs font-bold uppercase whitespace-nowrap">{soul} Soul</span>
              </div>
            )}
          </div>
        );
      })}
    </div>
  );
};

export default Scoreboard;
