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
const ChampionBanner: React.FC<{ player?: PlayerView; side: Side }> = ({ player, side }) => {
  const frame = `relative h-full overflow-hidden border-x ${SIDE[side].border}/40`;
  if (!player) return <div className={frame} />;
  const bounty = player.shutdown_gold;
  const art = (className: string) => (
    <img
      src={loadingArt(player.champion_key, player.skin_id)}
      alt={player.champion}
      onError={fallbackToDefaultSkin}
      className={`w-full h-full object-cover object-top ${player.is_dead ? "grayscale brightness-50" : ""} ${className}`}
    />
  );
  const plate = (
    <div className="px-2 py-1.5 flex flex-col items-center overlay-bg-plate border-t border-[#d9bd82]/30">
      <span className="arcane-title arcane-gold text-[10px] font-bold uppercase">{ROLE_LABEL[player.position] ?? ""}</span>
      <Marquee
        text={player.name}
        align="center"
        className={`w-full arcane-title text-base font-black uppercase leading-tight ${SIDE[side].text}`}
      />
    </div>
  );
  // The art always fills the banner; a bounty only adds lettering over it.
  return (
    <div className={frame}>
      {art("absolute inset-0")}
      {bounty !== null && <Wanted top />}
      <div className="absolute inset-x-0 bottom-0">
        {bounty !== null && <Wanted gold={bounty} />}
        {plate}
      </div>
    </div>
  );
};

// Dark rims under the lettering keep it legible on bright art too.
const LETTER_SHADOW = {
  textShadow: "0 0 4px rgba(0,0,0,0.95), 0 1px 2px rgba(0,0,0,0.95), 0 0 10px rgba(0,0,0,0.7)",
};

/**
 * A player with shutdown gold on them is marked as wanted: "WANTED" across
 * the top of the art and the bounty just above the name plate, in a paper
 * tone over a light shade that darkens the art behind the lettering. The
 * bounty is the larger, sized to fit four digits ("3,000G") across the
 * banner. The art itself stays as it is without a bounty.
 */
const Wanted: React.FC<{ top?: boolean; gold?: number }> = ({ top, gold }) =>
  top ? (
    <div
      className="absolute inset-x-0 top-0 pt-1 pb-5 text-center bg-gradient-to-b from-black/70 to-transparent"
      style={LETTER_SHADOW}
    >
      <span className="wanted-type text-[15px] leading-none tracking-[0.06em] text-[#e8cf9a]">WANTED</span>
    </div>
  ) : (
    <div
      className="pt-5 pb-1 text-center bg-gradient-to-t from-black/70 to-transparent"
      style={LETTER_SHADOW}
    >
      <span className="wanted-type text-[23px] leading-none text-[#e8cf9a]">{gold?.toLocaleString("en-US")}G</span>
    </div>
  );

export default ChampionBanner;
