import React from "react";
import Clock from "./Clock";
import type { PlayerView } from "../../bindings/PlayerView";
import { championImage, laneGolds } from "../../hooks/useDataDragonVersion";
import { Items, Runes } from "./Loadout";
import { SIDE, type Side } from "./theme";

type Assets = { version: string; runeIcons: Record<number, string> };

/** One player's half of a row; the red half is mirrored so both read from the centre outward. */
const PlayerCells: React.FC<{ player?: PlayerView; side: Side; label?: boolean } & Assets> = ({
  player,
  side,
  label,
  version,
  runeIcons,
}) => {
  const red = side === "red";
  if (!player) return <div className="flex-1" />;
  const dead = player.is_dead;
  return (
    // Every part has a fixed width and doesn't shrink, so the columns line up on every row.
    // The widths are tight: both halves and the diff column only just fit the panel.
    <div className={`flex-1 flex items-center gap-1.5 [&>*]:shrink-0 ${red ? "" : "flex-row-reverse"}`}>
      <div className={`relative w-[42px] h-[42px] shrink-0 border ${SIDE[side].border} rounded-sm`}>
        <img
          src={championImage(version, player.champion_key)}
          alt={player.champion}
          className={`w-full h-full object-cover ${dead ? "grayscale brightness-50" : ""}`}
        />
        {dead && (
          <span className="absolute inset-0 flex items-center justify-center text-base font-black text-white arcane-num">
            <Clock text={String(Math.ceil(player.respawn_timer))} />
          </span>
        )}
        <span
          className={`absolute -bottom-0.5 ${red ? "-left-0.5" : "-right-0.5"} min-w-4 px-0.5 text-center text-[10px] leading-4 font-bold text-white ${SIDE[side].accent}`}
        >
          {player.level}
        </span>
      </div>
      {/* CS matters most for reading a lane, so it sits right by the champion, a size up. */}
      <div className="relative w-10 flex justify-center">
        {label && <ColumnCaption text="CS" />}
        <span className="arcane-num text-lg font-bold text-white leading-tight">{player.creep_score}</span>
      </div>
      {/* Runes only: the summoner spells are left out to give the items more room. */}
      <div className="w-7">
        <Runes player={player} runeIcons={runeIcons} />
      </div>
      {/* K/D/A in the space the player name had (the name is in the banner and the info panel). */}
      <div className="relative w-[88px] flex justify-center">
        {label && <ColumnCaption text="K/D/A" />}
        <span className={`arcane-num text-lg font-bold leading-tight ${dead ? "text-[#ffffff80]" : "text-white"}`}>
          {player.kills}/{player.deaths}/{player.assists}
        </span>
      </div>
      {/* Items larger than in the detail card, to read at a glance. */}
      <Items player={player} side={side} version={version} size="md" />
    </div>
  );
};

/**
 * A column's caption, only in the first row: a small line just above the
 * value, so the value stays centred like every other row.
 */
const ColumnCaption: React.FC<{ text: string; title?: string }> = ({ text, title }) => (
  <span
    // Centred with flex, not a translate (see Scoreboard.tsx); it may be wider than its column.
    className="absolute bottom-full inset-x-0 flex justify-center mb-px arcane-title text-[8px] leading-none font-bold uppercase whitespace-nowrap text-[#d9bd82]/70"
    title={title}
  >
    {text}
  </span>
);

/** Small triangle in the text colour (the ◀ ▶ characters render as coloured emoji in some browsers). */
const Arrow: React.FC<{ pointing: "left" | "right"; className: string }> = ({ pointing, className }) => (
  <svg viewBox="0 0 8 10" className={`w-2 h-2.5 shrink-0 fill-current ${className}`} aria-hidden>
    <path d={pointing === "left" ? "M8 0 L0 5 L8 10 Z" : "M0 0 L8 5 L0 10 Z"} />
  </svg>
);

const GOLD_TITLE = "Difference in total gold (the value of items held when the total can't be read)";

/**
 * Gold difference between the two players of a lane, in thousands
 * without the unit (1.2 = 1,200). The number stays centred; each side has a
 * fixed slot for the arrow, shown only on the side ahead.
 */
const LaneDiff: React.FC<{
  blue?: PlayerView;
  red?: PlayerView;
  label?: boolean;
  itemCosts: Record<number, number>;
}> = ({ blue, red, label, itemCosts }) => {
  if (!blue || !red) return <div className="w-14" />;
  const golds = laneGolds(blue, red, itemCosts);
  const blueGold = golds?.[0] ?? null;
  const redGold = golds?.[1] ?? null;
  // Until Data Dragon's item costs have loaded.
  if (blueGold === null || redGold === null) {
    return (
      <div className="relative w-14 text-center arcane-num text-sm font-bold text-[#ffffff80]">
        {label && <ColumnCaption text="Gold" title={GOLD_TITLE} />}—
      </div>
    );
  }
  const diff = blueGold - redGold;
  const ahead: Side | null = diff > 0 ? "blue" : diff < 0 ? "red" : null;
  return (
    <div className="relative w-14">
      {label && <ColumnCaption text="Gold" title={GOLD_TITLE} />}
      <div className="w-full flex items-center px-0.5">
        <Arrow pointing="left" className={`${SIDE.blue.text} ${ahead === "blue" ? "" : "invisible"}`} />
        <span className={`flex-1 text-center arcane-num text-sm font-bold ${ahead ? SIDE[ahead].text : "text-[#ffffff80]"}`}>
          {ahead ? (Math.abs(diff) / 1000).toFixed(1) : "±0"}
        </span>
        <Arrow pointing="right" className={`${SIDE.red.text} ${ahead === "red" ? "" : "invisible"}`} />
      </div>
    </div>
  );
};

/** Both teams paired by lane, with the lane-by-lane item gold difference in the middle. */
const StatsTable: React.FC<
  { blue: PlayerView[]; red: PlayerView[]; highlight: number; itemCosts: Record<number, number> } & Assets
> = ({ blue, red, highlight, version, runeIcons, itemCosts }) => {
  const rows = Math.max(blue.length, red.length);
  return (
    <div className="h-full flex flex-col justify-center px-3 py-1.5">
      <div className="flex flex-col gap-0.5">
        {Array.from({ length: rows }, (_, i) => (
          <div key={i} className="relative flex items-center gap-1.5 px-2 py-px">
            {/* The lane shown in the banners: a thin gold bar at each end of the row. */}
            {["left-0", "right-0"].map((edge) => (
              <span
                key={edge}
                className={`absolute ${edge} inset-y-0 my-auto w-[3px] h-3/5 rounded-full bg-[#d9bd82] transition-opacity duration-[1200ms] ease-in-out ${
                  i === highlight ? "opacity-80" : "opacity-0"
                }`}
              />
            ))}
            <PlayerCells player={blue[i]} side="blue" label={i === 0} version={version} runeIcons={runeIcons} />
            <LaneDiff blue={blue[i]} red={red[i]} label={i === 0} itemCosts={itemCosts} />
            <PlayerCells player={red[i]} side="red" label={i === 0} version={version} runeIcons={runeIcons} />
          </div>
        ))}
      </div>
    </div>
  );
};

export default StatsTable;
