import React from "react";
import type { PlayerView } from "../../bindings/PlayerView";
import { championImage, useDataDragonVersion } from "../../hooks/useDataDragonVersion";
import { PANEL, SIDE, type Side } from "./theme";

const ChampionCard: React.FC<{ player: PlayerView; side: Side; version: string }> = ({ player, side, version }) => {
  const blue = side === "blue";
  const dead = player.is_dead;
  return (
    <div className={`flex items-center gap-2 ${blue ? "" : "flex-row-reverse"}`}>
      <div className={`relative w-16 h-16 border-2 ${SIDE[side].border} ${dead ? "opacity-90" : ""}`}>
        <img
          src={championImage(version, player.champion_key)}
          alt={player.champion}
          className={`w-full h-full object-cover ${dead ? "grayscale brightness-50" : ""}`}
        />
        {dead && (
          <span className="absolute inset-0 flex items-center justify-center text-2xl font-black text-white tabular-nums drop-shadow">
            {Math.ceil(player.respawn_timer)}
          </span>
        )}
        <span
          className={`absolute bottom-0 ${blue ? "right-0" : "left-0"} min-w-5 px-0.5 text-center text-xs font-bold text-white ${SIDE[side].accent}`}
        >
          {player.level}
        </span>
      </div>
      <div className={`${PANEL} px-2 py-0.5 rounded-sm max-w-32 ${blue ? "text-left" : "text-right"}`}>
        <p className={`text-xs font-semibold truncate ${dead ? "text-white/50" : "text-white"}`}>{player.name}</p>
      </div>
    </div>
  );
};

/** One team's five champions down the screen edge, with level and respawn countdown. */
const ChampionColumn: React.FC<{ players: PlayerView[]; side: Side }> = ({ players, side }) => {
  const version = useDataDragonVersion();
  return (
    <div className={`absolute top-1/2 -translate-y-1/2 ${side === "blue" ? "left-2" : "right-2"} flex flex-col gap-3`}>
      {players.map((p) => (
        <ChampionCard key={`${p.name}-${p.champion_key}`} player={p} side={side} version={version} />
      ))}
    </div>
  );
};

export default ChampionColumn;
