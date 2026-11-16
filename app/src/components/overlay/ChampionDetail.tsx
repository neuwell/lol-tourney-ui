import React from "react";
import type { PlayerView } from "../../bindings/PlayerView";
import { championImage } from "../../hooks/useDataDragonVersion";
import { Items, SpellsAndKeystone, formatGold } from "./Loadout";
import { SIDE, type Side } from "./theme";

const ROLE_LABEL: Record<string, string> = {
  TOP: "Top",
  JUNGLE: "Jungle",
  MIDDLE: "Mid",
  BOTTOM: "Bot",
  UTILITY: "Support",
};

const Stat: React.FC<{ label: string; value: React.ReactNode }> = ({ label, value }) => (
  <div className="flex flex-col items-center py-1">
    <span className="arcane-num text-[15px] font-bold text-white leading-tight">{value}</span>
    <span className="arcane-title text-[9px] font-bold uppercase text-[#d9bd82]/70">{label}</span>
  </div>
);

/**
 * Info bar (left of the bottom bar): one player's details, rotating with the
 * banners. HP / mana aren't available for other players from the game client,
 * so it shows what playerlist provides.
 */
const ChampionDetail: React.FC<{
  player?: PlayerView;
  side: Side;
  teamKills: number;
  gameTime: number;
  version: string;
  runeIcons: Record<number, string>;
}> = ({ player, side, teamKills, gameTime, version, runeIcons }) => {
  if (!player) return <div className="h-full" />;
  const minutes = gameTime / 60;
  const kda = player.deaths === 0 ? "Perfect" : ((player.kills + player.assists) / player.deaths).toFixed(1);
  const csPerMin = minutes > 0 ? (player.creep_score / minutes).toFixed(1) : "0.0";
  const kp = teamKills > 0 ? `${Math.round(((player.kills + player.assists) / teamKills) * 100)}%` : "—";
  const dead = player.is_dead;

  return (
    // The base colour, almost opaque: calm to look at, and it hides the
    // incoming card underneath while the outgoing one fades out.
    <div className="h-full flex flex-col justify-between px-3 py-2.5 overlay-bg-solid">
      {/* Who */}
      <div className="flex items-center gap-2.5">
        <div className={`relative w-12 h-12 shrink-0 border ${SIDE[side].border} rounded-sm`}>
          <img
            src={championImage(version, player.champion_key)}
            alt={player.champion}
            className={`w-full h-full object-cover ${dead ? "grayscale brightness-50" : ""}`}
          />
          {dead && (
            <span className="absolute inset-0 flex items-center justify-center text-lg font-black text-white tabular-nums">
              {Math.ceil(player.respawn_timer)}
            </span>
          )}
          <span
            className={`absolute -bottom-0.5 -right-0.5 min-w-4 px-0.5 text-center text-[10px] leading-4 font-bold text-white ${SIDE[side].accent}`}
          >
            {player.level}
          </span>
        </div>
        <div className="min-w-0 flex flex-col">
          <span className={`arcane-title text-base font-black uppercase truncate leading-tight ${SIDE[side].text}`}>
            {player.name}
          </span>
          <span className="text-xs text-white/85 truncate">{player.champion}</span>
          <span className="arcane-title arcane-gold text-[10px] font-bold uppercase">{ROLE_LABEL[player.position] ?? ""}</span>
        </div>
      </div>

      {/* Numbers */}
      <div className="grid grid-cols-3 border-y border-[#d9bd82]/15">
        <Stat label="K/D/A" value={`${player.kills}/${player.deaths}/${player.assists}`} />
        <Stat label="KDA" value={kda} />
        <Stat label="Kill Part." value={kp} />
        <Stat label="CS" value={player.creep_score} />
        <Stat label="CS/min" value={csPerMin} />
        <Stat label="Item Gold" value={formatGold(player.item_gold)} />
      </div>

      {/* Build */}
      <div className="flex flex-col items-center gap-1.5">
        <div className="flex items-center gap-2 max-w-full">
          <SpellsAndKeystone player={player} version={version} runeIcons={runeIcons} />
          <span className="text-[11px] text-white/75 truncate">{player.keystone_name}</span>
        </div>
        <Items player={player} side="red" version={version} />
      </div>
    </div>
  );
};

export default ChampionDetail;
