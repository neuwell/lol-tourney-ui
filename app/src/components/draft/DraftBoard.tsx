import React, { useRef } from "react";
import type { ViewState } from "../../bindings/ViewState";
import type { Draft } from "../../bindings/Draft";
import type { DraftBan } from "../../bindings/DraftBan";
import type { DraftPick } from "../../bindings/DraftPick";
import type { DraftTeam } from "../../bindings/DraftTeam";
import type { TeamSide } from "../../bindings/TeamSide";
import { championImage, fallbackToDefaultSkin, loadingArt, spellImage, useDataDragonVersion } from "../../hooks/useDataDragonVersion";
import { type Champion, positionIcon, useChampions, useSummonerSpells } from "../../hooks/useChampions";
import { useNow } from "../../hooks/useNow";

/*
 * Champion select for broadcast (1920x1080, a scene of its own in OBS):
 * team names and the clock on top, five tall pick cards a side, bans below.
 * Picks fill from the outer edges in draft order (B1 far left, R1 far right)
 * without roles or players; once all ten are in, the cards shuffle into role
 * order and the roles, players and spells appear.
 */

type Lookup = {
  version: string;
  champions: Record<number, Champion>;
  spells: Record<number, string>;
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
  if (!draft || draft.ends_at_ms === null) return { seconds: null, share: 1 };
  const left = Math.max(0, draft.ends_at_ms - now);
  return {
    seconds: Math.ceil(left / 1000),
    share: draft.total_ms > 0 ? Math.min(1, left / draft.total_ms) : 0,
  };
};

const Header: React.FC<{ draft?: Draft | null; teams: ViewState["teams"] }> = ({ draft, teams }) => {
  const { seconds, share } = useClock(draft);
  const turn = draft?.turn;
  const urgent = seconds !== null && seconds <= 5 && draft?.phase === "ban_pick";
  return (
    <div className="draft-header absolute inset-x-0 top-0 h-[150px] flex items-stretch">
      <TeamTitle side="blue" name={teams.blue} active={turn?.side === "blue"} />
      <div className="w-[420px] shrink-0 flex flex-col items-center justify-center relative">
        <div className="arcane-title arcane-gold text-[22px] font-bold tracking-[0.3em]">
          {draft ? phaseTitle(draft) : "CHAMPION SELECT"}
        </div>
        <div className={`arcane-num text-[64px] leading-none font-bold mt-1 ${urgent ? "draft-urgent" : "text-white"}`}>
          {seconds !== null ? String(seconds).padStart(2, "0") : "--"}
        </div>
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
        <div className="absolute bottom-0 inset-x-0 h-[4px] flex justify-center">
          <div
            className={`h-full ${turn?.side === "red" ? "bg-[var(--arcane-ruby)]" : turn?.side === "blue" ? "bg-[var(--arcane-sapphire)]" : "bg-[var(--arcane-gold)]"}`}
            style={{ width: `${share * 100}%`, transition: "width 100ms linear" }}
          />
        </div>
      </div>
      <TeamTitle side="red" name={teams.red} active={turn?.side === "red"} />
    </div>
  );
};

const TeamTitle: React.FC<{ side: TeamSide; name: string; active: boolean }> = ({ side, name, active }) => (
  <div className={`flex-1 flex flex-col justify-center px-12 draft-team-${side} ${active ? "draft-team-active" : ""} ${side === "red" ? "items-end text-right" : ""}`}>
    <div className={`arcane-title text-[15px] font-bold tracking-[0.3em] ${side === "blue" ? "draft-blue-text" : "draft-red-text"}`}>
      {SIDE_NAME[side]}
    </div>
    <div className="arcane-title text-white text-[52px] leading-tight font-bold truncate max-w-full">{name}</div>
  </div>
);

const ROLE_LABEL: Record<string, string> = { top: "TOP", jungle: "JUNGLE", middle: "MID", bottom: "BOT", utility: "SUPPORT" };

/** One pick turn's card. Before the reveal it sits at its turn (from the outer edge); after, at its player's role. */
type CardModel = {
  /** The turn's index (0 = first pick): stays the same while the card moves. */
  turn: number;
  /** Position from the outer edge, 0-4. */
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

const CARD_W = 166;
const CARD_GAP = 10;

const PickCard: React.FC<{ card: CardModel; side: TeamSide; lookup: Lookup; revealed: boolean }> = ({ card, side, lookup, revealed }) => {
  const shownId = card.champion_id ?? card.hover_id;
  const champion = shownId !== null ? lookup.champions[shownId] : undefined;
  const locked = card.champion_id !== null;
  const player = revealed ? card.player : undefined;
  const label = `${side === "blue" ? "B" : "R"}${card.turn + 1}`;
  return (
    <div className={`draft-card draft-card-${side} ${card.active ? "draft-card-active" : ""} ${locked ? "draft-card-locked" : ""} ${revealed ? "draft-card-shuffle" : ""}`}
      style={{ "--turn": card.turn } as React.CSSProperties}
    >
      {champion ? (
        <img
          // A new key restarts the lock-in flash when the champion changes.
          key={`${champion.key}-${locked}-${player?.skin_num ?? 0}`}
          src={loadingArt(champion.key, player?.skin_num ?? 0)}
          onError={fallbackToDefaultSkin}
          className={`absolute inset-0 w-full h-full object-cover ${locked ? "draft-lock-in" : "draft-hover-art"}`}
          alt=""
        />
      ) : (
        <div className="absolute inset-x-0 top-[38%] -translate-y-1/2 text-center arcane-num text-[56px] font-bold text-white/10">{label}</div>
      )}
      <div className="absolute inset-0 draft-card-shade" />
      <div
        className={`absolute top-2 left-2 arcane-num text-[15px] font-bold px-1.5 ${
          locked || card.active ? (side === "blue" ? "draft-blue-chip" : "draft-red-chip") : "draft-chip-pending"
        }`}
      >
        {label}
      </div>
      {player && (
        <div className="absolute top-2 right-2 flex flex-col gap-1 draft-reveal-in">
          {[player.spell1_id, player.spell2_id].map((id, i) =>
            lookup.spells[id] ? (
              <img key={i} src={spellImage(lookup.version, lookup.spells[id])} className="w-[26px] h-[26px] arcane-frame" alt="" />
            ) : null,
          )}
        </div>
      )}
      {card.active && (
        <div className="absolute inset-x-0 top-[44%] text-center arcane-title text-[15px] font-bold tracking-[0.3em] text-white draft-picking">
          PICKING
        </div>
      )}
      <div className="absolute inset-x-0 bottom-0 px-3 pb-3">
        {/* Role and player: only once revealed, so the draft doesn't give the roles away. */}
        <div className="flex items-center gap-1.5 h-[20px]">
          {player && (
            <>
              <img src={positionIcon(player.position)} className="w-[18px] h-[18px] opacity-90 draft-reveal-in" alt="" />
              <span className="arcane-title text-[13px] font-bold arcane-gold draft-reveal-in">{ROLE_LABEL[player.position] ?? ""}</span>
            </>
          )}
        </div>
        <div className={`arcane-title text-[22px] leading-tight font-bold truncate ${locked ? "text-white" : "text-white/60"}`}>
          {champion?.name ?? ""}
        </div>
        <div className="h-[22px] mt-0.5 text-[15px] text-white/85 font-semibold truncate">
          {player && <span className="draft-reveal-in">{player.player_name}</span>}
        </div>
      </div>
    </div>
  );
};

/**
 * A side's five cards, absolutely placed so a card glides to its new slot
 * when the roles are revealed. Red is mirrored: slot 0 is the right edge.
 */
const PickRow: React.FC<{ team: DraftTeam; side: TeamSide; lookup: Lookup; revealed: boolean; animate: boolean }> = ({
  team,
  side,
  lookup,
  revealed,
  animate,
}) => {
  const cards = pickCards(team, revealed);
  const count = Math.max(cards.length, 5);
  const x = (slot: number) => (side === "blue" ? slot : count - 1 - slot) * (CARD_W + CARD_GAP);
  return (
    <div className={`relative h-[660px] ${animate ? "" : "draft-no-anim"}`} style={{ width: count * CARD_W + (count - 1) * CARD_GAP }}>
      {cards.map((card) => (
        <div
          key={card.turn}
          className="absolute top-0 draft-card-slot"
          style={{ transform: `translateX(${x(card.slot)}px)`, "--turn": card.turn } as React.CSSProperties}
        >
          <PickCard card={card} side={side} lookup={lookup} revealed={revealed} />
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
  <div className={`flex flex-col gap-6 ${side === "red" ? "items-end" : ""}`}>
    <PickRow team={team} side={side} lookup={lookup} revealed={revealed} animate={animate} />
    <BanRow team={team} side={side} lookup={lookup} />
  </div>
);

/**
 * Whether the reveal should play: only if this page saw the draft before it
 * was revealed. A page (re)loaded after the reveal shows the result as it is.
 */
const useAnimateReveal = (draft: Draft | null | undefined) => {
  const sawHidden = useRef(false);
  if (draft && !draft.revealed) sawHidden.current = true;
  return sawHidden.current;
};

/** Turns done / in all, as ticks under the clock. */
const Progress: React.FC<{ draft: Draft }> = ({ draft }) => (
  <div className="flex flex-col items-center gap-3">
    <div className="arcane-title arcane-gold text-[13px] tracking-[0.3em]">TURN</div>
    <div className="arcane-num text-white text-[30px] font-bold leading-none">
      {Math.min(draft.steps_done + (draft.turn ? 1 : 0), draft.steps_total)}
      <span className="text-white/40 text-[18px]">/{draft.steps_total}</span>
    </div>
  </div>
);

const DraftBoard: React.FC<{ state?: ViewState }> = ({ state }) => {
  const version = useDataDragonVersion();
  const champions = useChampions(version);
  const spells = useSummonerSpells(version);
  const lookup = { version, champions, spells };
  const draft = state?.draft;
  const teams = state?.teams ?? { blue: "Blue", red: "Red" };
  const animate = useAnimateReveal(draft);
  return (
    <div className="draft-stage absolute inset-0">
      <Header draft={draft} teams={teams} />
      {draft ? (
        <div className="absolute inset-x-[40px] top-[190px] flex justify-between items-start">
          <TeamBoard team={draft.blue} side="blue" lookup={lookup} revealed={draft.revealed} animate={animate} />
          <div className="pt-[260px]">
            <Progress draft={draft} />
          </div>
          <TeamBoard team={draft.red} side="red" lookup={lookup} revealed={draft.revealed} animate={animate} />
        </div>
      ) : (
        <div className="absolute inset-0 flex flex-col items-center justify-center gap-4">
          <div className="arcane-title arcane-gold text-[28px] tracking-[0.4em]">WAITING FOR CHAMPION SELECT</div>
          <div className="text-white/50 text-[16px]">
            {state?.lcu.error ?? (state?.tracking ? "League クライアントに接続しました" : "Control Panel で取得を開始してください")}
          </div>
        </div>
      )}
      <div className="absolute bottom-[18px] inset-x-0 text-center arcane-num text-white/35 text-[14px] tracking-[0.2em]">
        PATCH {version.split(".").slice(0, 2).join(".")}
      </div>
    </div>
  );
};

export default DraftBoard;
