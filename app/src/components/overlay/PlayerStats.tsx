import React from "react";
import type { PlayerView } from "../../bindings/PlayerView";
import type { ItemView } from "../../bindings/ItemView";
import { championImage, itemImage, useDataDragonVersion } from "../../hooks/useDataDragonVersion";
import { PANEL, SIDE, type Side } from "./theme";

// Roles whose 2026 role quest reward lives in the Role Quest slot (Bot: boots,
// Support: Control Wards); the pocket is shown for them even while empty.
const QUEST_POCKET_ROLES = ["BOTTOM", "UTILITY"];

const ItemIcon: React.FC<{ item: ItemView | null; version: string; className: string }> = ({ item, version, className }) => (
  <div className={`relative w-6 h-6 shrink-0 ${className}`}>
    {item && (
      <img
        src={itemImage(version, item.id)}
        alt=""
        className="w-full h-full"
        // Items removed from Data Dragon: leave the slot empty rather than a broken image.
        onError={(e) => (e.currentTarget.style.visibility = "hidden")}
      />
    )}
    {item && item.count > 1 && (
      <span className="absolute -bottom-1 -right-1 px-0.5 text-[9px] leading-3 font-bold text-white bg-black/80 rounded-sm tabular-nums">
        {item.count}
      </span>
    )}
  </div>
);

/**
 * Inventory slots 0-5 left to right, then the special pockets on the outer
 * edge: the Role Quest slot, and outermost the trinket (only one can be held).
 */
const Items: React.FC<{ player: PlayerView; side: Side; version: string }> = ({ player, side, version }) => {
  const showQuest = player.quest_item !== null || QUEST_POCKET_ROLES.includes(player.position);
  const pockets = [
    // Space is kept even when hidden, so the inventory columns line up across rows.
    <ItemIcon
      key="quest"
      item={player.quest_item}
      version={version}
      className={showQuest ? "bg-[#e2c27d]/10 ring-1 ring-[#e2c27d]/70 shadow-[0_0_6px_rgba(226,194,125,0.45)]" : "invisible"}
    />,
    <ItemIcon key="trinket" item={player.trinket} version={version} className="bg-white/5 rounded-full overflow-hidden" />,
  ];
  const inventory = (
    <div className="flex gap-0.5">
      {player.items.map((item, slot) => (
        <ItemIcon key={slot} item={item} version={version} className="bg-black/25 ring-1 ring-[#e2c27d]/15" />
      ))}
    </div>
  );
  return side === "blue" ? (
    <div className="flex items-center gap-1.5">
      {[...pockets].reverse()}
      {inventory}
    </div>
  ) : (
    <div className="flex items-center gap-1.5">
      {inventory}
      {pockets}
    </div>
  );
};

/** One player's half of a row; the red half is mirrored so both read from the centre outward. */
const PlayerCells: React.FC<{ player?: PlayerView; side: Side; version: string }> = ({ player, side, version }) => {
  const red = side === "red";
  if (!player) return <div className="flex-1" />;
  const dead = player.is_dead;
  return (
    <div className={`flex-1 flex items-center gap-3 ${red ? "" : "flex-row-reverse"}`}>
      <div className={`relative w-9 h-9 shrink-0 border ${SIDE[side].border} rounded-sm shadow-[0_0_6px_rgba(0,0,0,0.6)]`}>
        <img
          src={championImage(version, player.champion_key)}
          alt={player.champion}
          className={`w-full h-full object-cover ${dead ? "grayscale brightness-50" : ""}`}
        />
        {dead && (
          <span className="absolute inset-0 flex items-center justify-center text-sm font-black text-white tabular-nums">
            {Math.ceil(player.respawn_timer)}
          </span>
        )}
        <span
          className={`absolute -bottom-0.5 ${red ? "-left-0.5" : "-right-0.5"} min-w-4 px-0.5 text-center text-[10px] leading-4 font-bold text-white ${SIDE[side].accent}`}
        >
          {player.level}
        </span>
      </div>
      <span className={`w-24 truncate text-xs font-semibold ${red ? "text-left" : "text-right"} ${dead ? "text-white/40" : "text-white"}`}>
        {player.name}
      </span>
      <span className="arcane-num w-20 text-center text-sm font-bold text-white">
        {player.kills}/{player.deaths}/{player.assists}
      </span>
      <span className="arcane-num w-10 text-center text-sm text-white/70">{player.creep_score}</span>
      <Items player={player} side={side} version={version} />
    </div>
  );
};

/** Bottom-centre panel: both teams' players paired by lane. Toggled from the Control Panel. */
const PlayerStats: React.FC<{ blue: PlayerView[]; red: PlayerView[] }> = ({ blue, red }) => {
  const version = useDataDragonVersion();
  const rows = Math.max(blue.length, red.length);
  if (rows === 0) return null;
  return (
    <div className="absolute bottom-2 left-1/2 -translate-x-1/2">
      <div className={`${PANEL} rounded-lg px-3 py-2 relative overflow-hidden`}>
        <div className={`absolute left-0 inset-y-3 w-1 rounded-full ${SIDE.blue.accent} opacity-80 shadow-[0_0_10px_#6aaeff]`} />
        <div className={`absolute right-0 inset-y-3 w-1 rounded-full ${SIDE.red.accent} opacity-80 shadow-[0_0_10px_#ff6b80]`} />
        <div className="arcane-title flex gap-3 text-[10px] font-bold uppercase text-[#e2c27d]/70 mb-1">
          <div className="flex-1 flex flex-row-reverse gap-3 pr-12">
            <span className="w-24" />
            <span className="w-20 text-center">K/D/A</span>
            <span className="w-10 text-center">CS</span>
          </div>
          <span className="w-px text-center arcane-star text-[10px]">✦</span>
          <div className="flex-1 flex gap-3 pl-12">
            <span className="w-24" />
            <span className="w-20 text-center">K/D/A</span>
            <span className="w-10 text-center">CS</span>
          </div>
        </div>
        <div className="flex flex-col gap-1">
          {Array.from({ length: rows }, (_, i) => (
            <div key={i} className="flex items-center gap-3">
              <PlayerCells player={blue[i]} side="blue" version={version} />
              <div className="arcane-rule-v self-stretch" />
              <PlayerCells player={red[i]} side="red" version={version} />
            </div>
          ))}
        </div>
      </div>
    </div>
  );
};

export default PlayerStats;
