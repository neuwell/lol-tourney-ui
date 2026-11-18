import React from "react";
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
 * Red side is mirrored, so both teams' first picks sit at the outer edges.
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

const PickCard: React.FC<{ pick: DraftPick; side: TeamSide; lookup: Lookup }> = ({ pick, side, lookup }) => {
  const shownId = pick.champion_id ?? pick.hover_id;
  const champion = shownId !== null ? lookup.champions[shownId] : undefined;
  const locked = pick.champion_id !== null;
  const prefix = side === "blue" ? "B" : "R";
  return (
    <div className={`draft-card draft-card-${side} ${pick.active ? "draft-card-active" : ""} ${locked ? "draft-card-locked" : ""}`}>
      {champion ? (
        <img
          // A new key restarts the lock-in flash when the champion changes.
          key={`${champion.key}-${locked}`}
          src={loadingArt(champion.key, locked ? pick.skin_num : 0)}
          onError={fallbackToDefaultSkin}
          className={`absolute inset-0 w-full h-full object-cover ${locked ? "draft-lock-in" : "draft-hover-art"}`}
          alt=""
        />
      ) : (
        pick.position && (
          <img src={positionIcon(pick.position)} className="absolute left-1/2 top-[38%] -translate-x-1/2 -translate-y-1/2 w-[72px] opacity-25" alt="" />
        )
      )}
      <div className="absolute inset-0 draft-card-shade" />
      {pick.pick_order !== null && (
        <div
          className={`absolute top-2 left-2 arcane-num text-[15px] font-bold px-1.5 ${
            locked || pick.active ? (side === "blue" ? "draft-blue-chip" : "draft-red-chip") : "draft-chip-pending"
          }`}
        >
          {prefix}
          {pick.pick_order}
        </div>
      )}
      {locked && (
        <div className="absolute top-2 right-2 flex flex-col gap-1">
          {[pick.spell1_id, pick.spell2_id].map((id, i) =>
            lookup.spells[id] ? (
              <img key={i} src={spellImage(lookup.version, lookup.spells[id])} className="w-[26px] h-[26px] arcane-frame" alt="" />
            ) : null,
          )}
        </div>
      )}
      {pick.active && (
        <div className="absolute inset-x-0 top-[44%] text-center arcane-title text-[15px] font-bold tracking-[0.3em] text-white draft-picking">
          PICKING
        </div>
      )}
      <div className="absolute inset-x-0 bottom-0 px-3 pb-3">
        <div className={`arcane-title text-[22px] leading-tight font-bold truncate ${locked ? "text-white" : "text-white/60"}`}>
          {champion?.name ?? ""}
        </div>
        <div className="flex items-center gap-1.5 mt-1">
          {pick.position && <img src={positionIcon(pick.position)} className="w-[18px] h-[18px] opacity-80" alt="" />}
          <span className="text-[15px] text-white/85 font-semibold truncate">{pick.player_name || ROLE_LABEL[pick.position] || ""}</span>
        </div>
      </div>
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

const TeamBoard: React.FC<{ team: DraftTeam; side: TeamSide; lookup: Lookup }> = ({ team, side, lookup }) => (
  <div className={`flex flex-col gap-6 ${side === "red" ? "items-end" : ""}`}>
    <div className={`flex gap-2.5 ${side === "red" ? "flex-row-reverse" : ""}`}>
      {team.picks.map((pick) => (
        <PickCard key={pick.cell_id} pick={pick} side={side} lookup={lookup} />
      ))}
    </div>
    <BanRow team={team} side={side} lookup={lookup} />
  </div>
);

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
  return (
    <div className="draft-stage absolute inset-0">
      <Header draft={draft} teams={teams} />
      {draft ? (
        <div className="absolute inset-x-[40px] top-[190px] flex justify-between items-start">
          <TeamBoard team={draft.blue} side="blue" lookup={lookup} />
          <div className="pt-[260px]">
            <Progress draft={draft} />
          </div>
          <TeamBoard team={draft.red} side="red" lookup={lookup} />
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
