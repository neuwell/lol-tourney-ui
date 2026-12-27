import React, { useEffect, useRef, useState } from "react";
import type { ViewState } from "../../bindings/ViewState";
import type { Draft } from "../../bindings/Draft";
import type { DraftBan } from "../../bindings/DraftBan";
import type { DraftPick } from "../../bindings/DraftPick";
import type { DraftTeam } from "../../bindings/DraftTeam";
import type { TeamSide } from "../../bindings/TeamSide";
import { centeredArt, championImage, useDataDragonVersion } from "../../hooks/useDataDragonVersion";
import { type Champion, positionIcon, useChampions } from "../../hooks/useChampions";
import { useNow } from "../../hooks/useNow";
import Marquee from "../overlay/Marquee";
import SeriesWins from "../overlay/SeriesWins";

/*
 * Champion select for broadcast (1920x1080, a scene of its own in OBS):
 * team names and the clock on top, five wide pick rows a side, bans below.
 * Picks fill in draft order, from the top down, without roles or players; once
 * all ten are in, the rows shuffle into role order (top to support, downwards)
 * and the roles and players appear.
 */

type Lookup = {
  version: string;
  champions: Record<number, Champion>;
};

const SIDE_NAME: Record<TeamSide, string> = { blue: "BLUE SIDE", red: "RED SIDE" };

/** Which of the two ban (or pick) rounds of tournament draft the turn is in. */
const phaseTitle = (draft: Draft): string => {
  switch (draft.phase) {
    case "planning":
      return "PLANNING";
    case "finalization":
      return "FINALIZATION";
    case "game_starting":
      return "GAME STARTING";
    default:
      break;
  }
  const turn = draft.turn;
  if (!turn) return "DRAFT";
  // Bans after a pick are the second round; picks after every ban are the second round.
  if (turn.kind === "ban") {
    const picked = [...draft.blue.picks, ...draft.red.picks].some((p) => p.champion_id !== null);
    return picked ? "BAN PHASE 2" : "BAN PHASE 1";
  }
  const bansLeft = [...draft.blue.bans, ...draft.red.bans].some((b) => !b.done);
  return bansLeft ? "PICK PHASE 1" : "PICK PHASE 2";
};

/** Seconds left on the clock, and the share of the turn left (0-1). */
const useClock = (draft: Draft | null | undefined) => {
  const now = useNow(100);
  if (!draft || draft.ends_at_ms === null) return { seconds: null, left: 0, share: 1 };
  const left = Math.max(0, draft.ends_at_ms - now);
  return {
    seconds: Math.ceil(left / 1000),
    left,
    share: draft.total_ms > 0 ? Math.min(1, left / draft.total_ms) : 0,
  };
};

const Header: React.FC<{ draft?: Draft | null; teams: ViewState["teams"]; series?: ViewState["series"] }> = ({ draft, teams, series }) => {
  const { seconds, share } = useClock(draft);
  const turn = draft?.turn;
  // A count only while a player is choosing (a ban or a pick turn): between
  // turns, in finalization and around the draft the client's clock isn't the
  // time anyone has, so it shows what is going on instead.
  const choosing = draft?.phase === "ban_pick" && !!turn;
  const waiting = draft?.phase === "planning" ? "BAN PICK STARTING" : draft?.phase === "game_starting" ? "GAME STARTING" : null;
  const label = waiting ?? (draft ? phaseTitle(draft) : "CHAMPION SELECT");
  const clock = seconds === null ? "--" : String(seconds).padStart(2, "0");
  const urgent = choosing && seconds !== null && seconds <= 5;
  return (
    <div className="draft-header absolute inset-x-0 top-0 h-[150px] flex items-stretch">
      <TeamTitle side="blue" name={teams.blue} series={series} active={turn?.side === "blue"} />
      <div className="w-[420px] shrink-0 flex flex-col items-center justify-center relative">
        {!choosing ? (
          <div className="arcane-title arcane-gold text-[26px] font-bold tracking-[0.2em] whitespace-nowrap">
            {label}
            {waiting && <LoadingDots />}
          </div>
        ) : (
          <>
            <div className="arcane-title arcane-gold text-[22px] font-bold tracking-[0.3em]">{label}</div>
            <div className={`arcane-num text-[64px] leading-none font-bold mt-1 ${urgent ? "draft-urgent" : "text-white"}`}>
              {clock}
            </div>
          </>
        )}
        {turn && (
          <div className="flex items-center gap-3 mt-2 arcane-title text-[15px] font-bold tracking-[0.2em]">
            <span className={`draft-arrow ${turn.side === "blue" ? "draft-blue-text" : "invisible"}`}>◀</span>
            <span className={turn.side === "blue" ? "draft-blue-text" : "draft-red-text"}>
              {turn.side.toUpperCase()} {turn.kind.toUpperCase()} {turn.number}
            </span>
            <span className={`draft-arrow ${turn.side === "red" ? "draft-red-text" : "invisible"}`}>▶</span>
          </div>
        )}
        {/* Drains from both ends toward the middle. */}
        <div className={`absolute bottom-0 inset-x-0 h-[4px] flex justify-center ${choosing ? "" : "invisible"}`}>
          <div
            className={`h-full ${turn?.side === "red" ? "bg-[var(--arcane-ruby)]" : turn?.side === "blue" ? "bg-[var(--arcane-sapphire)]" : "bg-[var(--arcane-gold)]"}`}
            style={{ width: `${share * 100}%`, transition: "width 100ms linear" }}
          />
        </div>
      </div>
      <TeamTitle side="red" name={teams.red} series={series} active={turn?.side === "red"} />
    </div>
  );
};

/** "..." that fills in one dot at a time; as wide throughout, so the text before it stays put. */
const LoadingDots: React.FC = () => (
  <span className="draft-dots inline-block w-[1.6em] text-left" aria-hidden>
    <span>.</span>
    <span>.</span>
    <span>.</span>
  </span>
);

const TeamTitle: React.FC<{ side: TeamSide; name: string; series?: ViewState["series"]; active: boolean }> = ({ side, name, series, active }) => (
  <div className={`flex-1 flex flex-col justify-center px-12 draft-team-${side} ${active ? "draft-team-active" : ""} ${side === "red" ? "items-end text-right" : ""}`}>
    <div className={`flex items-center gap-4 ${side === "red" ? "flex-row-reverse" : ""}`}>
      <div className={`arcane-title text-[15px] font-bold tracking-[0.3em] ${side === "blue" ? "draft-blue-text" : "draft-red-text"}`}>
        {SIDE_NAME[side]}
      </div>
      <SeriesWins series={series} side={side} className="w-[34px] h-[10px]" />
    </div>
    <div className="arcane-title text-white text-[52px] leading-tight font-bold truncate max-w-full">{name}</div>
  </div>
);

const ROLE_LABEL: Record<string, string> = { top: "TOP", jungle: "JUNGLE", middle: "MID", bottom: "BOT", utility: "SUPPORT" };

/** One pick turn's card. Before the reveal it sits at its turn (from the top); after, at its player's role. */
type CardModel = {
  /** The turn's index (0 = first pick): stays the same while the card moves. */
  turn: number;
  /** Position from the top, 0-4. */
  slot: number;
  champion_id: number | null;
  hover_id: number | null;
  active: boolean;
  /** The player who plays it, once revealed. */
  player?: DraftPick;
};

/**
 * Cards for a side. Until every pick is in, they are the pick turns in
 * draft order, so the roles stay hidden. Then each turn goes to the player
 * who ended up with its champion (after trades), in role order.
 */
const pickCards = (team: DraftTeam, revealed: boolean): CardModel[] => {
  const turns = team.pick_turns;
  if (turns.length === 0) {
    // No pick turns (blind modes): just the players.
    return team.picks.map((p, i) => ({ turn: i, slot: i, champion_id: p.champion_id, hover_id: p.hover_id, active: p.active, player: p }));
  }
  if (!revealed) return turns.map((t, i) => ({ turn: i, slot: i, ...t }));
  const free = new Set(team.picks.map((_, i) => i));
  const take = (match: (p: DraftPick) => boolean) => {
    const j = [...free].find((j) => match(team.picks[j]));
    if (j !== undefined) free.delete(j);
    return j;
  };
  const slots = turns.map((t) => (t.champion_id !== null ? take((p) => p.champion_id === t.champion_id) : undefined));
  // Champions that match no one (shouldn't happen): the player who had the turn, else anyone left.
  turns.forEach((_, i) => {
    slots[i] ??= take((p) => p.pick_order === i + 1) ?? take(() => true);
  });
  return turns.map((t, i) => {
    const player = slots[i] !== undefined ? team.picks[slots[i]!] : undefined;
    return { turn: i, slot: slots[i] ?? i, ...t, champion_id: player?.champion_id ?? t.champion_id, player };
  });
};

/*
 * Card layout of a side: five wide rows, one under the other, filled from the
 * top. Revealed, they read top, jungle, mid, bot, support downwards. The two
 * sides stop 16 px short of the middle of the screen.
 */
const SIDE_W = 904;
const GAP = 8;
const ROW_H = 148;
const SLOTS = 5;

/** Fits the centred splash into the art part of a row, on the face. */
const ART_FIT = "absolute inset-0 w-full h-full object-cover object-[50%_18%]";

/** How long a chosen skin takes to rise from the bottom to the top, however long finalization is. */
const RISE_MS = 10_000;

/** How long after the reveal the cards have finished moving into their roles (the lift and glide in draft.css). */
const settleMs = (turn: number) => 2300 + turn * 90;

/**
 * The skin a player has chosen, over the champion's default art. It is
 * uncovered slowly from the bottom up, once, over [`RISE_MS`]: `waitMs` after
 * the reveal (when the cards have moved into their roles), or as soon as its
 * art has loaded.
 * Choosing another skin meanwhile only swaps the art inside, so the rise
 * carries on where it was; each new art shows once it has loaded. A skin
 * Data Dragon has no art for (a chroma) shows as the default.
 */
const SkinArt: React.FC<{ champion: string; skin: number; waitMs: number }> = ({ champion, skin, waitMs }) => {
  const mountedAt = useRef(Date.now());
  const [src, setSrc] = useState<string | null>(null);
  // When the rise starts, from when the first art loaded, and how long it
  // takes (ms), fixed then; null until then.
  const [rise, setRise] = useState<{ delay: number; duration: number } | null>(null);
  useEffect(() => {
    let live = true;
    const show = (url: string) => {
      if (!live) return;
      setSrc(url);
      setRise((r) => r ?? { delay: Math.max(0, mountedAt.current + waitMs - Date.now()), duration: RISE_MS });
    };
    const want = centeredArt(champion, skin);
    const img = new Image();
    img.onload = () => show(want);
    img.onerror = () => show(centeredArt(champion, 0));
    img.src = want;
    return () => {
      live = false;
    };
  }, [champion, skin, waitMs]);
  if (src === null || rise === null) return null;
  const timing = { animationDelay: `${rise.delay}ms`, animationDuration: `${rise.duration}ms` };
  return (
    <>
      <div className="absolute inset-0 draft-skin-rise" style={timing}>
        <img src={src} className={ART_FIT} alt="" />
      </div>
      {/* A line of light along the edge as it rises (two animations: where it is, and fading in and out). */}
      <div
        className="draft-skin-edge"
        style={{
          animationDelay: `${timing.animationDelay}, ${timing.animationDelay}`,
          animationDuration: `${timing.animationDuration}, ${timing.animationDuration}`,
        }}
      />
    </>
  );
};

const PickCard: React.FC<{ card: CardModel; side: TeamSide; lookup: Lookup; revealed: boolean; animate: boolean }> = ({
  card,
  side,
  lookup,
  revealed,
  animate,
}) => {
  const shownId = card.champion_id ?? card.hover_id;
  const champion = shownId !== null ? lookup.champions[shownId] : undefined;
  const locked = card.champion_id !== null;
  const player = revealed ? card.player : undefined;
  const right = side === "red";
  return (
    <div
      className={`draft-card draft-card-${side} ${card.active ? "draft-card-active" : ""} ${locked ? "draft-card-locked" : ""} ${revealed ? "draft-card-shuffle" : ""}`}
    >
      {/* The art takes the inner part of the row and fades out under the text. */}
      <div className="draft-card-art">
        {champion && (
          <img
            // A new key restarts the lock-in flash when the champion changes.
            key={`${champion.key}-${locked}`}
            src={centeredArt(champion.key, 0)}
            className={`${ART_FIT} ${locked ? "draft-lock-in" : "draft-hover-art"}`}
            alt=""
          />
        )}
        {/* The skin chosen in finalization: mounted at the reveal. */}
        {champion && locked && player && (
          <SkinArt
            key={champion.key}
            champion={champion.key}
            skin={player.skin_num}
            waitMs={animate ? settleMs(card.turn) : 0}
          />
        )}
      </div>
      {/* A card no champion is on yet: its pick number, faint. */}
      {!champion && !card.active && (
        <div className={`draft-card-text ${right ? "items-end" : ""}`}>
          <div className="arcane-num font-black text-[84px] leading-none text-white/[0.09] select-none">{card.turn + 1}</div>
        </div>
      )}
      {/* While drafting: the champion alone, large. Gives way to the player at the reveal. */}
      {(champion || card.active) && (
        <div className={`draft-card-text ${right ? "items-end text-right" : ""} ${player ? "draft-reveal-out" : ""}`}>
          {card.active && (
            <div className={`arcane-title text-[16px] font-bold tracking-[0.3em] draft-picking ${right ? "draft-red-text" : "draft-blue-text"}`}>
              PICKING
            </div>
          )}
          {champion && (
            <div className={`arcane-title text-[38px] leading-tight font-bold truncate max-w-full ${locked ? "text-white" : "text-white/60"}`}>
              {champion.name}
            </div>
          )}
        </div>
      )}
      {/* Role and player: only once revealed, so the draft doesn't give the roles away. */}
      {player && (
        <div className={`draft-card-text draft-card-player draft-reveal-in ${right ? "text-right" : ""}`}>
          {/* The role: its icon alone, large, at the outer edge. */}
          <img src={positionIcon(player.position)} className="w-[72px] h-[72px] shrink-0" alt={ROLE_LABEL[player.position] ?? ""} />
          <div className="flex-1 min-w-0">
            {/* A name too long for its space runs round to the left. */}
            <Marquee text={player.player_name} align={right ? "right" : "left"} className="w-full text-[38px] leading-tight text-white font-bold" />
            <div className="arcane-title text-[18px] font-bold tracking-[0.12em] truncate text-white/75">{champion?.name ?? ""}</div>
          </div>
        </div>
      )}
    </div>
  );
};

/**
 * A side's five cards, absolutely placed so a card glides to its new slot
 * when the roles are revealed.
 */
const PickList: React.FC<{ team: DraftTeam; side: TeamSide; lookup: Lookup; revealed: boolean; animate: boolean }> = ({
  team,
  side,
  lookup,
  revealed,
  animate,
}) => {
  const cards = pickCards(team, revealed);
  return (
    <div className={`relative ${animate ? "" : "draft-no-anim"}`} style={{ width: SIDE_W, height: SLOTS * ROW_H + (SLOTS - 1) * GAP }}>
      {cards.map((card) => (
        <div
          key={card.turn}
          className="absolute top-0 left-0 w-full draft-card-slot"
          style={{ transform: `translateY(${card.slot * (ROW_H + GAP)}px)`, height: ROW_H, "--turn": card.turn } as React.CSSProperties}
        >
          <PickCard card={card} side={side} lookup={lookup} revealed={revealed} animate={animate} />
        </div>
      ))}
    </div>
  );
};

const BanSlot: React.FC<{ ban: DraftBan; side: TeamSide; lookup: Lookup }> = ({ ban, side, lookup }) => {
  const shownId = ban.champion_id ?? ban.hover_id;
  const champion = shownId !== null ? lookup.champions[shownId] : undefined;
  return (
    <div className={`draft-ban draft-ban-${side} ${ban.active ? "draft-ban-active" : ""} ${ban.champion_id !== null ? "draft-ban-locked" : ""}`}>
      {champion ? (
        <img
          key={`${champion.key}-${ban.champion_id !== null}`}
          src={championImage(lookup.version, champion.key)}
          className={`w-full h-full object-cover ${ban.champion_id !== null ? "draft-ban-art" : "draft-hover-art"}`}
          alt=""
        />
      ) : (
        <BanMark className={ban.done ? "opacity-40" : "opacity-15"} />
      )}
      {ban.champion_id !== null && <div className="draft-ban-slash" />}
    </div>
  );
};

const BanMark: React.FC<{ className?: string }> = ({ className }) => (
  <svg viewBox="0 0 24 24" className={`absolute inset-0 m-auto w-[44%] h-[44%] text-white ${className ?? ""}`} fill="none" stroke="currentColor" strokeWidth="2">
    <circle cx="12" cy="12" r="9" />
    <path d="M5.6 18.4 18.4 5.6" />
  </svg>
);

/** Bans in rounds: tournament draft bans 3 then 2 a side, with a gap between. */
const BanRow: React.FC<{ team: DraftTeam; side: TeamSide; lookup: Lookup }> = ({ team, side, lookup }) => {
  const firstRound = Math.min(3, team.bans.length);
  const rounds = [team.bans.slice(0, firstRound), team.bans.slice(firstRound)].filter((r) => r.length > 0);
  return (
    <div className={`flex gap-8 ${side === "red" ? "flex-row-reverse" : ""}`}>
      {rounds.map((round, r) => (
        <div key={r} className={`flex gap-2.5 ${side === "red" ? "flex-row-reverse" : ""}`}>
          {round.map((ban, i) => (
            <BanSlot key={i} ban={ban} side={side} lookup={lookup} />
          ))}
        </div>
      ))}
    </div>
  );
};

const TeamBoard: React.FC<{ team: DraftTeam; side: TeamSide; lookup: Lookup; revealed: boolean; animate: boolean }> = ({
  team,
  side,
  lookup,
  revealed,
  animate,
}) => (
  <div className={`flex flex-col gap-3.5 ${side === "red" ? "items-end" : ""}`}>
    <PickList team={team} side={side} lookup={lookup} revealed={revealed} animate={animate} />
    <BanRow team={team} side={side} lookup={lookup} />
  </div>
);

/** Rows of the waiting screen's champion parade, and how long each takes to go round (s). */
const PARADE_ROWS = [150, 170, 160];

/**
 * Before champion select, a screen meant to be watched (viewers see it while
 * the lobby gets ready): every champion's portrait, in English name order,
 * gliding slowly across in rows (A at the top, Z at the bottom), dimmed
 * behind the title. Nothing about the app or the client shows here; the
 * Control Panel says whether the client is connected.
 */
const WaitingScreen: React.FC<{ lookup: Lookup }> = ({ lookup }) => {
  const champions = Object.values(lookup.champions).sort((a, b) => a.name.localeCompare(b.name, "en"));
  const per = Math.ceil(champions.length / PARADE_ROWS.length);
  return (
    <div className="absolute inset-x-0 top-[150px] bottom-0 overflow-hidden">
      <div className="absolute inset-0 flex flex-col justify-center gap-5 draft-parade">
        {PARADE_ROWS.map((seconds, r) => {
          const row = champions.slice(r * per, (r + 1) * per);
          return (
            <div key={r} className="flex w-max gap-4 draft-parade-row" style={{ animationDuration: `${seconds}s` }}>
              {/* Twice over, so the row runs on without a seam. */}
              {[...row, ...row].map((c, i) => (
                <img
                  key={i}
                  src={championImage(lookup.version, c.key)}
                  className="w-[150px] h-[150px] shrink-0 rounded-md border border-[var(--arcane-gold-faint)]"
                  alt=""
                />
              ))}
            </div>
          );
        })}
      </div>
      <div className="absolute inset-0 flex flex-col items-center justify-center gap-3 draft-parade-veil">
        <div className="arcane-title arcane-gold text-[40px] font-bold tracking-[0.35em] whitespace-nowrap">
          WAITING FOR CHAMPION SELECT
          <LoadingDots />
        </div>
      </div>
    </div>
  );
};

/**
 * Whether the reveal should play: only if this page saw the draft before it
 * was revealed. A page (re)loaded after the reveal shows the result as it is.
 */
const useAnimateReveal = (draft: Draft | null | undefined) => {
  const sawHidden = useRef(false);
  if (draft && !draft.revealed) sawHidden.current = true;
  return sawHidden.current;
};

const DraftBoard: React.FC<{ state?: ViewState }> = ({ state }) => {
  const version = useDataDragonVersion();
  const champions = useChampions(version);
  const lookup = { version, champions };
  const draft = state?.draft;
  const teams = state?.teams ?? { blue: "Blue", red: "Red" };
  const animate = useAnimateReveal(draft);
  return (
    <div className="draft-stage absolute inset-0">
      <Header draft={draft} teams={teams} series={state?.series} />
      {draft ? (
        <div className="absolute inset-x-[40px] top-[166px] flex justify-between items-start">
          <TeamBoard team={draft.blue} side="blue" lookup={lookup} revealed={draft.revealed} animate={animate} />
          <TeamBoard team={draft.red} side="red" lookup={lookup} revealed={draft.revealed} animate={animate} />
        </div>
      ) : (
        <WaitingScreen lookup={lookup} />
      )}
      <div className="absolute bottom-[10px] inset-x-0 text-center arcane-num text-white/35 text-[14px] tracking-[0.2em]">
        PATCH {version.split(".").slice(0, 2).join(".")}
      </div>
    </div>
  );
};

export default DraftBoard;
