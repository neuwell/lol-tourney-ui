import React from "react";
import Clock from "./Clock";
import type { PlayerView } from "../../bindings/PlayerView";
import { championImage, playerGold, spellImage } from "../../hooks/useDataDragonVersion";
import { CooldownVeil, Items, formatGold } from "./Loadout";
import { SIDE, type Side } from "./theme";
import Marquee from "./Marquee";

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
  itemCosts: Record<number, number>;
}> = ({ player, side, teamKills, gameTime, version, runeIcons, itemCosts }) => {
  if (!player) return <div className="h-full" />;
  const minutes = gameTime / 60;
  const kda = player.deaths === 0 ? "Perfect" : ((player.kills + player.assists) / player.deaths).toFixed(1);
  const csPerMin = minutes > 0 ? (player.creep_score / minutes).toFixed(1) : "0.0";
  const kp = teamKills > 0 ? `${Math.round(((player.kills + player.assists) / teamKills) * 100)}%` : "—";
  const dead = player.is_dead;
  // Total gold, or the value of the items held when it can't be read.
  const gold = playerGold(player, itemCosts);

  return (
    // The base colour, fully opaque: the game never shows through the card,
    // and it hides the incoming card underneath while the outgoing one fades out.
    // Four rows (who | numbers | spells and runes | items), spaced evenly.
    <div className="h-full flex flex-col justify-evenly px-3 py-1 overlay-bg-full">
      {/* Who */}
      <div className="flex items-center gap-2.5">
        <div className={`relative w-12 h-12 shrink-0 border ${SIDE[side].border} rounded-sm`}>
          <img
            src={championImage(version, player.champion_key)}
            alt={player.champion}
            className={`w-full h-full object-cover ${dead ? "grayscale brightness-50" : ""}`}
          />
          {dead && (
            <span className="absolute inset-0 flex items-center justify-center text-lg font-black text-white arcane-num">
              <Clock text={String(Math.ceil(player.respawn_timer))} />
            </span>
          )}
          <span
            className={`absolute -bottom-0.5 -right-0.5 min-w-4 px-0.5 text-center text-[10px] leading-4 font-bold text-white ${SIDE[side].accent}`}
          >
            {player.level}
          </span>
        </div>
        <div className="min-w-0 flex flex-col">
          <Marquee
            text={player.name}
            className={`arcane-title text-base font-black uppercase leading-tight ${SIDE[side].text}`}
          />
          <span className="text-xs text-[#ffffffd9] truncate">{player.champion}</span>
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
        <Stat label="Gold" value={gold === null ? "—" : formatGold(gold)} />
      </div>

      {/* Spells and runes, a size up from the stats table: spells side by side | the keystone
          and (apart from it) the secondary tree. */}
      <div className="flex justify-center">
        <div className="flex items-center gap-2.5 max-w-full">
          <div className="flex gap-1 shrink-0">
            {player.spells.map((s) => (
              <div key={s.key} className="relative w-7 h-7 rounded-sm arcane-frame overflow-hidden">
                <img src={spellImage(version, s.key)} alt={s.key} className="w-full h-full" />
                <CooldownVeil cooldown={s.cooldown} />
              </div>
            ))}
          </div>
          <div className="arcane-rule-v self-stretch" />
          <div className="flex items-center gap-1.5 shrink-0">
            {player.keystone !== null && runeIcons[player.keystone] && (
              <img
                src={runeIcons[player.keystone]}
                alt={player.keystone_name}
                className="w-9 h-9 rounded-full overlay-bg-solid p-0.5 ring-1 ring-[#d9bd82]/40"
              />
            )}
            {player.secondary_tree !== null && runeIcons[player.secondary_tree] && (
              <img
                src={runeIcons[player.secondary_tree]}
                alt=""
                className="w-[22px] h-[22px] rounded-full overlay-bg-solid p-0.5 ring-1 ring-[#d9bd82]/30"
              />
            )}
          </div>
        </div>
      </div>

      {/* Items */}
      <div className="flex justify-center">
        <Items player={player} side="red" version={version} />
      </div>
    </div>
  );
};

export default ChampionDetail;
