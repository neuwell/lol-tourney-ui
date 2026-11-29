import React, { useEffect } from "react";
import type { GameView } from "../../bindings/GameView";
import { loadingArt, useDataDragonVersion, useItemCosts, useRuneIcons } from "../../hooks/useDataDragonVersion";
import { useRotation } from "../../hooks/useRotation";
import ChampionBanner from "./ChampionBanner";
import ChampionDetail from "./ChampionDetail";
import CrossFade from "./CrossFade";
import MinimapFrame from "./MinimapFrame";
import StatsTable from "./StatsTable";
import { PANEL } from "./theme";

// Each step moves everything to the next lane at once: the banners show the
// lane's two players, the highlighted row follows, and the detail card shows
// blue's player on one pass through the lanes and red's on the next.
const ROTATE_MS = 8000;

// The ends (champion details, minimap) are squares; the middle is shorter.
const END = "w-[286px] h-[286px]";
const MIDDLE_H = "h-[244px]";
const BANNER = `w-[140px] ${MIDDLE_H}`;

/**
 * Full-width bottom bar (replaces the spectator HUD; hide the game's own HUD
 * except the minimap): champion details | blue banner | stats | red banner | minimap.
 * The two ends are squares (286px) standing a little taller than the middle
 * (244px), so the minimap can be bigger; the middle is packed to fit between them.
 * The ends' top corners are rounded like the top bar's bottom ones.
 * The detail card and the stats are opaque; the minimap end is a frame the minimap shows through.
 * `statsHidden` (the Control Panel's clean screen) slides the stats away, leaving the rest.
 */
/** How long the stats panel takes to slide away (clean screen) or back. */
const STATS_FADE_MS = 600;

const BottomBar: React.FC<{ game: GameView; statsHidden?: boolean }> = ({ game, statsHidden = false }) => {
  const version = useDataDragonVersion();
  const runeIcons = useRuneIcons(version);
  const itemCosts = useItemCosts(version);
  const tick = useRotation(ROTATE_MS);

  // Load every player's art up front so a switch never fades onto an empty frame.
  const artKeys = [...game.roster.blue, ...game.roster.red].map((p) => `${p.champion_key}_${p.skin_id}`).join(",");
  useEffect(() => {
    for (const p of [...game.roster.blue, ...game.roster.red]) {
      new Image().src = loadingArt(p.champion_key, p.skin_id);
    }
  }, [artKeys]);
  const { blue, red } = game.roster;
  const lanes = Math.max(blue.length, red.length);
  if (lanes === 0) return null;
  const lane = tick % lanes;
  const detailSide = Math.floor(tick / lanes) % 2 === 0 ? "blue" : "red";
  const detailPlayer = (detailSide === "blue" ? blue : red)[lane];
  const id = (side: string, p?: { name: string; champion_key: string }) => `${side}-${p?.name}-${p?.champion_key}`;

  return (
    <div className="absolute inset-x-0 bottom-0 h-[286px] flex items-end">
      <div className={`${PANEL} relative ${END} shrink-0 overflow-hidden rounded-t-lg bg-transparent`}>
        <CrossFade id={id(detailSide, detailPlayer)} className="h-full">
          <ChampionDetail
            player={detailPlayer}
            side={detailSide}
            teamKills={game.scoreboard[detailSide].kills}
            gameTime={game.game_time}
            version={version}
            runeIcons={runeIcons}
            itemCosts={itemCosts}
          />
        </CrossFade>
      </div>
      <div className={`${BANNER} shrink-0 overlay-bg-soft`}>
        <CrossFade id={id("blue", blue[lane])} className="h-full">
          <ChampionBanner player={blue[lane]} side="blue" />
        </CrossFade>
      </div>
      {/* Opaque, in the overlay's background colour (Control Panel), like the detail card.
          The clean screen slides it down out of the picture (the rest stays). */}
      <div className={`relative flex-1 min-w-0 ${MIDDLE_H} overflow-hidden`}>
        <div
          className={`${PANEL} overlay-bg-full absolute inset-0 ease-in-out`}
          style={{
            transform: statsHidden ? "translateY(105%)" : "translateY(0)",
            opacity: statsHidden ? 0 : 1,
            transition: `transform ${STATS_FADE_MS}ms, opacity ${STATS_FADE_MS}ms`,
          }}
        >
          <StatsTable blue={blue} red={red} highlight={lane} version={version} runeIcons={runeIcons} itemCosts={itemCosts} />
        </div>
      </div>
      <div className={`${BANNER} shrink-0 overlay-bg-soft`}>
        <CrossFade id={id("red", red[lane])} className="h-full">
          <ChampionBanner player={red[lane]} side="red" />
        </CrossFade>
      </div>
      <div className={`${PANEL} relative ${END} shrink-0 overflow-hidden rounded-t-lg bg-transparent`}>
        <MinimapFrame />
      </div>
    </div>
  );
};

export default BottomBar;
