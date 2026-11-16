import React from "react";
import type { PlayerView } from "../../bindings/PlayerView";
import { fallbackToDefaultSkin, loadingArt } from "../../hooks/useDataDragonVersion";
import Marquee from "./Marquee";
import { SIDE, type Side } from "./theme";

const ROLE_LABEL: Record<string, string> = {
  TOP: "Top",
  JUNGLE: "Jungle",
  MIDDLE: "Mid",
  BOTTOM: "Bot",
  UTILITY: "Support",
};

/** A team's banner beside the stats table: the skin's portrait art, rotating through the team (in place of player cams). */
const ChampionBanner: React.FC<{ player?: PlayerView; side: Side }> = ({ player, side }) => (
  <div className={`relative h-full overflow-hidden border-x ${SIDE[side].border}/40`}>
    {player && (
      <div className="absolute inset-0">
        <img
          src={loadingArt(player.champion_key, player.skin_id)}
          alt={player.champion}
          onError={fallbackToDefaultSkin}
          className={`w-full h-full object-cover object-top ${player.is_dead ? "grayscale brightness-50" : ""}`}
        />
        <div className="absolute inset-x-0 bottom-0 px-2 py-1.5 flex flex-col items-center overlay-bg-plate border-t border-[#d9bd82]/30">
          <span className="arcane-title arcane-gold text-[10px] font-bold uppercase">{ROLE_LABEL[player.position] ?? ""}</span>
          <Marquee
            text={player.name}
            align="center"
            className={`w-full arcane-title text-base font-black uppercase leading-tight ${SIDE[side].text}`}
          />
        </div>
      </div>
    )}
  </div>
);

export default ChampionBanner;
