import React, { useEffect } from "react";
import type { GameView } from "../../bindings/GameView";
import { loadingArt, useDataDragonVersion, useItemCosts, useRuneIcons } from "../../hooks/useDataDragonVersion";
import { useRotation } from "../../hooks/useRotation";
import ChampionBanner from "./ChampionBanner";
import ChampionDetail from "./ChampionDetail";
import CrossFade from "./CrossFade";
import MinimapFrame from "./MinimapFrame";
import StatusFrame from "./StatusFrame";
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
// With the game's status in the left end: as wide as that (306px on a
// 1920x1080 screen at the standard HUD size) and taken from blue's banner, so
// the stats stay in the centre. Red's banner is as narrow, and the
// background fills what that leaves next to the minimap, so both banners are
// as far from the centre.
const STATUS_END = "w-[308px] h-[286px]";
const STATUS_BANNER = `w-[118px] ${MIDDLE_H}`;
const STATUS_FILL = `w-[22px] ${MIDDLE_H}`;

/**
 * Full-width bottom bar (replaces the spectator HUD; hide the game's own HUD
 * except the minimap): champion details | blue banner | stats | red banner | minimap.
 * The two ends are squares (286px) standing a little taller than the middle
 * (244px), so the minimap can be bigger; the middle is packed to fit between them.
 * The ends' top corners are rounded like the top bar's bottom ones.
 * The detail card and the stats are opaque; the minimap end is a frame the minimap shows through.
 * `statsHidden` (the Control Panel's clean screen) slides the stats and both
 * champion banners down out of the picture, leaving the detail card and the
 * minimap frame.
 * `gameStatus` (the Control Panel's ステータス表示) leaves the detail card out, for
 * the game's own champion status to show there, in a frame (StatusFrame.tsx).
 */
/** How long the middle takes to slide away (clean screen) or back. */
const STATS_FADE_MS = 600;

/** The clean screen's slide: down and out while hidden, back up when not. */
const slide = (hidden: boolean): React.CSSProperties => ({
  transform: hidden ? "translateY(105%)" : "translateY(0)",
  opacity: hidden ? 0 : 1,
  transition: `transform ${STATS_FADE_MS}ms ease-in-out, opacity ${STATS_FADE_MS}ms ease-in-out`,
});

const BottomBar: React.FC<{ game: GameView; statsHidden?: boolean; gameStatus?: boolean }> = ({
  game,
  statsHidden = false,
  gameStatus = false,
}) => {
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
      {gameStatus ? (
        <div className={`relative ${STATUS_END} shrink-0`}>
          <StatusFrame />
        </div>
      ) : (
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
      )}
      {/* The banners and the stats: the clean screen slides them down out of
          the picture (the detail card and the minimap frame stay). */}
      <div className={`${gameStatus ? STATUS_BANNER : BANNER} shrink-0 overflow-hidden`}>
        <div className="h-full overlay-bg-soft" style={slide(statsHidden)}>
          <CrossFade id={id("blue", blue[lane])} className="h-full">
            <ChampionBanner player={blue[lane]} side="blue" />
          </CrossFade>
        </div>
      </div>
      {/* Opaque, in the overlay's background colour (Control Panel), like the detail card. */}
      <div className={`relative flex-1 min-w-0 ${MIDDLE_H} overflow-hidden`}>
        <div className={`${PANEL} overlay-bg-full absolute inset-0`} style={slide(statsHidden)}>
          <StatsTable blue={blue} red={red} highlight={lane} version={version} runeIcons={runeIcons} itemCosts={itemCosts} />
        </div>
      </div>
      <div className={`${gameStatus ? STATUS_BANNER : BANNER} shrink-0 overflow-hidden`}>
        <div className="h-full overlay-bg-soft" style={slide(statsHidden)}>
          <CrossFade id={id("red", red[lane])} className="h-full">
            <ChampionBanner player={red[lane]} side="red" />
          </CrossFade>
        </div>
      </div>
      {gameStatus && <div className={`${PANEL} overlay-bg-full ${STATUS_FILL} shrink-0 border-x-0`} />}
      <div className={`${PANEL} relative ${END} shrink-0 overflow-hidden rounded-t-lg bg-transparent`}>
        <MinimapFrame />
      </div>
    </div>
  );
};

export default BottomBar;
