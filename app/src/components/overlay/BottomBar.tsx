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

/**
 * Full-width bottom bar (replaces the spectator HUD; hide the game's own HUD
 * except the minimap): champion details | blue banner | stats | red banner | minimap.
 */
const BottomBar: React.FC<{ game: GameView }> = ({ game }) => {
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
    <div className="absolute inset-x-0 bottom-0 h-[244px] flex">
      <div className={`${PANEL} relative w-[260px] shrink-0 overflow-hidden bg-transparent`}>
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
      <div className="w-[160px] shrink-0 overlay-bg-soft">
        <CrossFade id={id("blue", blue[lane])} className="h-full">
          <ChampionBanner player={blue[lane]} side="blue" />
        </CrossFade>
      </div>
      <div className={`${PANEL} relative flex-1 min-w-0`}>
        <StatsTable blue={blue} red={red} highlight={lane} version={version} runeIcons={runeIcons} itemCosts={itemCosts} />
      </div>
      <div className="w-[160px] shrink-0 overlay-bg-soft">
        <CrossFade id={id("red", red[lane])} className="h-full">
          <ChampionBanner player={red[lane]} side="red" />
        </CrossFade>
      </div>
      <div className="w-[260px] shrink-0">
        <MinimapFrame />
      </div>
    </div>
  );
};

export default BottomBar;
