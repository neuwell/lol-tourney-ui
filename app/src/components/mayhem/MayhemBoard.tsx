import React, { useEffect, useState } from "react";
import type { ViewState } from "../../bindings/ViewState";
import type { Draft } from "../../bindings/Draft";
import type { DraftPhase } from "../../bindings/DraftPhase";
import type { DraftPick } from "../../bindings/DraftPick";
import type { DraftTeam } from "../../bindings/DraftTeam";
import type { TeamSide } from "../../bindings/TeamSide";
import { centeredArt, championImage, loadingArt, spellImage, useDataDragonVersion } from "../../hooks/useDataDragonVersion";
import { useChampions, useSummonerSpells } from "../../hooks/useChampions";
import { type Lookup, LoadingDots, useClock, WaitingScreen } from "../draft/DraftBoard";
import Marquee from "../overlay/Marquee";

/*
 * Champion select of ARAM: Mayhem for broadcast (1920x1080, a scene of its
 * own in OBS). The mode has no bans, no positions and no pick order: every
 * player takes one of the champions offered at the same time, then swaps
 * with the bench until the game starts. So, unlike the draft scene
 * (DraftBoard.tsx), the players stand in lobby order from the start with
 * their names, five tall cards a team, and the bench is below them.
 */

type MayhemLookup = Lookup & {
  /** Summoner spell id -> Data Dragon image key. */
  spells: Record<number, string>;
};

const PHASE_LABEL: Record<DraftPhase, string> = {
  planning: "CHAMPION SELECT",
  ban_pick: "PICK PHASE",
  finalization: "FINALIZATION",
  game_starting: "GAME STARTING",
  unknown: "CHAMPION SELECT",
};

const Header: React.FC<{ draft?: Draft | null; teams: ViewState["teams"] }> = ({ draft, teams }) => {
  const { seconds, left, share } = useClock(draft);
  // A count while the players choose or swap. Once the clock has run out
  // (the last state stays on screen into the game) only the phase shows.
  const counting = (draft?.phase === "ban_pick" || draft?.phase === "finalization") && left > 0;
  const urgent = counting && seconds !== null && seconds <= 5;
  return (
    <div className="draft-header absolute inset-x-0 top-0 h-[150px] flex items-stretch">
      <TeamTitle side="blue" name={teams.blue} />
      <div className="w-[420px] shrink-0 flex flex-col items-center justify-center relative">
        <div className="arcane-title text-[15px] font-bold tracking-[0.3em] text-white/60">ARAM: MAYHEM</div>
        <div className="arcane-title arcane-gold text-[22px] font-bold tracking-[0.3em] mt-1 whitespace-nowrap">
          {draft ? PHASE_LABEL[draft.phase] : "CHAMPION SELECT"}
          {draft?.phase === "game_starting" && <LoadingDots />}
        </div>
        {counting && (
          <div className={`arcane-num text-[64px] leading-none font-bold mt-1 ${urgent ? "draft-urgent" : "text-white"}`}>
            {String(seconds).padStart(2, "0")}
          </div>
        )}
        {/* Drains from both ends toward the middle. */}
        <div className={`absolute bottom-0 inset-x-0 h-[4px] flex justify-center ${counting ? "" : "invisible"}`}>
          <div className="h-full bg-[var(--arcane-gold)]" style={{ width: `${share * 100}%`, transition: "width 100ms linear" }} />
        </div>
      </div>
      <TeamTitle side="red" name={teams.red} />
    </div>
  );
};

/** The team's name alone: the mode has no side to choose, so none is named. */
const TeamTitle: React.FC<{ side: TeamSide; name: string }> = ({ side, name }) => (
  <div className={`flex-1 min-w-0 flex items-center px-12 draft-team-${side} ${side === "red" ? "justify-end text-right" : ""}`}>
    <div className="arcane-title text-white text-[52px] leading-tight font-bold truncate">{name}</div>
  </div>
);

type Art = {
  src: string;
  /** Which part of the art the card shows, across its width (CSS object-position). */
  position: string;
};

/**
 * Skins whose face is off the middle of the "centered" splash, by
 * "{champion key}_{skin number}": the place across the art to show instead.
 * A skin found to be cut on the card is added here.
 */
const CENTERED_ART_FOCUS: Record<string, string> = {
  Jinx_29: "56%",
};

const centered = (champion: string, skin: number): Art => ({
  src: centeredArt(champion, skin),
  position: CENTERED_ART_FOCUS[`${champion}_${skin}`] ?? "50%",
});
const loading = (champion: string, skin: number): Art => ({ src: loadingArt(champion, skin), position: "50%" });

/** Where a skin's art may be, best first: the face-centred splash, then the loading screen's portrait, then the default skin's. */
const artSources = (champion: string, skin: number): Art[] => {
  const base = [centered(champion, 0), loading(champion, 0)];
  return skin === 0 ? base : [centered(champion, skin), loading(champion, skin), ...base];
};

/**
 * The art of a champion's skin, filling the card. Data Dragon's "centered"
 * splash has the face in the middle (within the middle 200 px of 1280 for
 * nearly every art looked at; the others are in CENTERED_ART_FOCUS), so the
 * card shows its middle strip. A few skins have no such art, and chromas
 * none at all: then the next source is tried.
 * When the champion or the skin changes (a swap with the bench, a skin
 * chosen), the new art fades in over the old one once it has loaded.
 */
const CardArt: React.FC<{ champion: string; skin: number }> = ({ champion, skin }) => {
  const [arts, setArts] = useState<{ current: Art | null; previous: Art | null }>({ current: null, previous: null });
  useEffect(() => {
    let live = true;
    const sources = artSources(champion, skin);
    const show = (art: Art) => setArts((shown) => (shown.current?.src === art.src ? shown : { current: art, previous: shown.current }));
    const load = (index: number) => {
      if (index >= sources.length) return;
      const img = new Image();
      img.onload = () => live && show(sources[index]);
      img.onerror = () => live && load(index + 1);
      img.src = sources[index].src;
    };
    load(0);
    return () => {
      live = false;
    };
  }, [champion, skin]);
  const { current, previous } = arts;
  return (
    <>
      {previous && (
        <img src={previous.src} className="absolute inset-0 w-full h-full object-cover" style={{ objectPosition: previous.position }} alt="" />
      )}
      {current && (
        <img
          key={current.src}
          src={current.src}
          className="absolute inset-0 w-full h-full object-cover mayhem-art-in"
          style={{ objectPosition: current.position }}
          alt=""
        />
      )}
    </>
  );
};

const PlayerCard: React.FC<{ pick: DraftPick; side: TeamSide; lookup: MayhemLookup }> = ({ pick, side, lookup }) => {
  const shownId = pick.champion_id ?? pick.hover_id;
  const champion = shownId !== null ? lookup.champions[shownId] : undefined;
  const locked = pick.champion_id !== null;
  const spells = [pick.spell1_id, pick.spell2_id].map((id) => lookup.spells[id]);
  return (
    <div className={`mayhem-card mayhem-card-${side} ${locked ? "mayhem-card-locked" : ""}`}>
      <div className="mayhem-art">
        {champion && (
          // A champion looked at but not taken yet: dim, like a hovered pick of the draft scene.
          <div className={`absolute inset-0 ${locked ? "" : "draft-hover-art"}`}>
            <CardArt champion={champion.key} skin={locked ? pick.skin_num : 0} />
          </div>
        )}
        <div className="absolute inset-0 mayhem-art-shade" />
        {pick.active && (
          <div className="absolute inset-x-0 top-[42%] text-center arcane-title text-[16px] font-bold tracking-[0.3em] text-white draft-picking">
            PICKING
          </div>
        )}
        <div className="absolute inset-x-0 bottom-0 px-3 pb-2 arcane-title text-[15px] font-bold tracking-[0.1em] text-white/85 truncate">
          {champion?.name ?? ""}
        </div>
      </div>
      <div className="mayhem-plate">
        {/* A name too long for the card slides slowly back and forth. */}
        <Marquee text={pick.player_name} className="text-[24px] leading-tight text-white font-bold" />
        <div className="flex gap-1.5 mt-2 h-[30px]">
          {spells.map((key, i) => key && <img key={i} src={spellImage(lookup.version, key)} className="w-[30px] h-[30px] mayhem-spell" alt="" />)}
        </div>
      </div>
    </div>
  );
};

/** A team's players in lobby order (the order the draft gives them when the mode assigns no position). */
const TeamRow: React.FC<{ team: DraftTeam; side: TeamSide; lookup: MayhemLookup }> = ({ team, side, lookup }) => (
  <div className="flex gap-[10px]">
    {team.picks.map((pick) => (
      <PlayerCard key={pick.cell_id} pick={pick} side={side} lookup={lookup} />
    ))}
  </div>
);

/** The champions no one holds, which the players may swap for. */
const Bench: React.FC<{ bench: number[]; lookup: MayhemLookup }> = ({ bench, lookup }) => {
  if (bench.length === 0) return null;
  return (
    <div className="absolute inset-x-0 top-[868px] flex flex-col items-center gap-3">
      <div className="arcane-title arcane-gold text-[15px] font-bold tracking-[0.3em]">BENCH</div>
      <div className="flex gap-2">
        {bench.map((id) => {
          const champion = lookup.champions[id];
          // Keyed by champion: one put on the bench by a swap fades in.
          return champion && <img key={id} src={championImage(lookup.version, champion.key)} className="mayhem-bench" alt="" />;
        })}
      </div>
    </div>
  );
};

const MayhemBoard: React.FC<{ state?: ViewState }> = ({ state }) => {
  const version = useDataDragonVersion();
  const champions = useChampions(version);
  const spells = useSummonerSpells(version);
  const lookup = { version, champions, spells };
  const draft = state?.draft;
  const teams = state?.teams ?? { blue: "Blue", red: "Red" };
  return (
    <div className="draft-stage absolute inset-0">
      <Header draft={draft} teams={teams} />
      {draft ? (
        <>
          <div className="absolute inset-x-[40px] top-[186px] flex justify-between">
            <TeamRow team={draft.blue} side="blue" lookup={lookup} />
            <TeamRow team={draft.red} side="red" lookup={lookup} />
          </div>
          <Bench bench={draft.bench} lookup={lookup} />
        </>
      ) : (
        <WaitingScreen lookup={lookup} />
      )}
      <div className="absolute bottom-[18px] inset-x-0 text-center arcane-num text-white/35 text-[14px] tracking-[0.2em]">
        PATCH {version.split(".").slice(0, 2).join(".")}
      </div>
    </div>
  );
};

export default MayhemBoard;
