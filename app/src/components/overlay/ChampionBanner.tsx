import React from "react";
import type { PlayerView } from "../../bindings/PlayerView";
import { fallbackToDefaultSkin, loadingArt } from "../../hooks/useDataDragonVersion";
import Marquee from "./Marquee";
import { SIDE, type Side } from "./theme";

/** A team's banner beside the stats table: the skin's portrait art, rotating through the team (in place of player cams). */
const ChampionBanner: React.FC<{ player?: PlayerView; side: Side }> = ({ player, side }) => {
  const frame = "relative h-full overflow-hidden";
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
    <div className="px-2 pb-1.5 flex flex-col items-center">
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
      <div className="absolute inset-0 banner-edges" />
      <div className="absolute inset-x-0 bottom-0 pt-5 banner-plate">
        {bounty !== null && <Wanted gold={bounty} />}
        {plate}
      </div>
    </div>
  );
};

/**
 * A player with shutdown gold on them is marked as wanted: "WANTED" across
 * the top of the art and the bounty just above the name, in the overlay's own
 * lettering, flat gold with no glow, over a light shade of the base colour.
 */
const Wanted: React.FC<{ top?: boolean; gold?: number }> = ({ top, gold }) =>
  top ? (
    <div className="absolute inset-x-0 top-0 pt-2 pb-7 text-center banner-top">
      <span className="block arcane-title arcane-gold text-[13px] leading-none font-bold tracking-[0.2em] pl-[0.2em]">WANTED</span>
    </div>
  ) : (
    <div className="pb-1 text-center">
      <span className="arcane-num arcane-gold text-xl leading-none font-bold">
        {gold?.toLocaleString("en-US")}
        <span className="text-[0.75em]">G</span>
      </span>
    </div>
  );

export default ChampionBanner;
