import React from "react";
import type { PlayerView } from "../../bindings/PlayerView";
import { fallbackToDefaultSkin, loadingArt } from "../../hooks/useDataDragonVersion";
import Marquee from "./Marquee";
import { SIDE, type Side } from "./theme";
import wantedPaper from "./wanted-paper.svg";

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
  // With a bounty the poster stands above the name plate; otherwise the art fills the banner behind it.
  return bounty === null ? (
    <div className={frame}>
      {art("absolute inset-0")}
      <div className="absolute inset-x-0 bottom-0">{plate}</div>
    </div>
  ) : (
    <div className={`${frame} flex flex-col`}>
      <WantedPoster gold={bounty}>{art(player.is_dead ? "" : "sepia-[.3]")}</WantedPoster>
      {plate}
    </div>
  );
};

/**
 * A player with shutdown gold on them gets a wanted poster: flat paper
 * (wanted-paper.svg: just the grain) as a band above the portrait with
 * "WANTED", and one below with the bounty. The portrait spans the full width,
 * so it stays as wide as without a bounty, and fades into the bands through
 * a dark shadow along its top and bottom edges.
 */
const WantedPoster: React.FC<{ gold: number; children: React.ReactNode }> = ({ gold, children }) => (
  <div
    className="relative flex-1 min-h-0 flex flex-col items-center pt-1 pb-1 text-[#3a2210] bg-[length:100%_100%]"
    // Quoted: Vite inlines the small SVG as a data: URL, which isn't valid unquoted.
    style={{ backgroundImage: `url("${wantedPaper}")` }}
  >
    <span className="wanted-type text-[15px] leading-none tracking-[0.06em]">WANTED</span>
    <div className="relative w-full flex-1 min-h-0 mt-1 overflow-hidden">
      {children}
      {/* The portrait's top and bottom edges darken into the paper bands, like an old print. */}
      <div className="absolute inset-0 shadow-[inset_0_10px_10px_-4px_rgba(58,34,16,0.85),inset_0_-10px_10px_-4px_rgba(58,34,16,0.85)] pointer-events-none" />
    </div>
    <span className="wanted-type text-lg leading-none mt-1">{gold.toLocaleString("en-US")}G</span>
  </div>
);

export default ChampionBanner;
