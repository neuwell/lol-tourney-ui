import React, { useEffect, useMemo, useState } from "react";
import type { ViewState } from "../../bindings/ViewState";
import type { GameResult } from "../../bindings/GameResult";
import type { ResultPlayer } from "../../bindings/ResultPlayer";
import type { ResultEvent } from "../../bindings/ResultEvent";
import type { EogPlayer } from "../../bindings/EogPlayer";
import type { Series } from "../../bindings/Series";
import type { TeamSide } from "../../bindings/TeamSide";
import { championImage, itemImage, loadingArt, useDataDragonVersion, useItemCosts } from "../../hooks/useDataDragonVersion";
import { type Champion, positionIcon, useChampions } from "../../hooks/useChampions";
import { formatTime } from "../../lib/time";
import Marquee from "../overlay/Marquee";
import SeriesWins from "../overlay/SeriesWins";
import { BaronIcon, ElementIcon, GoldIcon, GrubIcon, HeraldIcon, InhibitorIcon, KillsIcon, TowerIcon } from "../overlay/icons";

/*
 * The result scene (1920x1080), for after the game. Each time it loads it
 * first plays the result movie for a few seconds (the winning team's name
 * and side over its champions and players), then shows the result:
 * - header: both teams' kills, WIN / LOSS and the game time;
 * - the players side by side by role: items (at the outer edge), champion,
 *   name, K/D/A, damage dealt to champions (large, with a bar), gold, and
 *   CS at 15:00 (in gold when ahead of the lane opponent);
 * - the teams' objectives and bans;
 * - the gold difference over time, with the barons, elders, souls and
 *   inhibitors on it, and the biggest swings labelled with what happened then.
 * The final numbers come from the League client's end-of-game stats when it
 * gave them; the rest from what the app recorded during the game.
 */

/** How long the result movie (the winner) plays before the result (ms). */
const MOVIE_MS = 5000;
const SIDES: TeamSide[] = ["blue", "red"];
/** Lane order: rows without a position from the game (custom games) take theirs from here. */
const ROLES = ["top", "jungle", "middle", "bottom", "utility"];
const ROLE_LABEL: Record<string, string> = { top: "TOP", jungle: "JUNGLE", middle: "MID", bottom: "BOT", utility: "SUPPORT" };
const SIDE_TEXT = { blue: "text-[#8fbcf5]", red: "text-[#f5949f]" } as const;
const SIDE_HEX = { blue: "#4f97f0", red: "#ec5068" } as const;

const ordinal = (n: number) => `${n}${n % 10 === 1 && n !== 11 ? "ST" : n % 10 === 2 && n !== 12 ? "ND" : n % 10 === 3 && n !== 13 ? "RD" : "TH"}`;
const k = (n: number) => (n >= 1000 ? `${(n / 1000).toFixed(1)}K` : String(Math.round(n)));

/** "2ND BARON", "ELDER", "INFERNAL SOUL", "1ST INHIBITOR". */
const eventLabel = (e: ResultEvent) => {
  switch (e.kind) {
    case "baron":
      return `${ordinal(e.nth)} BARON`;
    case "elder":
      return e.nth > 1 ? `${ordinal(e.nth)} ELDER` : "ELDER DRAGON";
    case "soul":
      return `${(e.element ?? "").toUpperCase()} SOUL`;
    case "inhibitor":
      return `${ordinal(e.nth)} INHIBITOR`;
    default:
      return `${ordinal(e.nth)} DRAGON`;
  }
};

const EventIcon: React.FC<{ e: ResultEvent; className: string }> = ({ e, className }) =>
  e.kind === "baron" ? (
    <span className="text-[#b07cf0] inline-flex">
      <BaronIcon className={className} />
    </span>
  ) : e.kind === "inhibitor" ? (
    <span className="arcane-gold inline-flex">
      <InhibitorIcon className={className} />
    </span>
  ) : (
    <ElementIcon element={e.kind === "elder" ? "Elder" : e.element} className={className} />
  );

/** A player with the end-of-game numbers when the client gave them. */
type Row = ResultPlayer & { damage: number | null; vision: number; gold: number | null; cs15: number | null };

/** The end-of-game player for each of `players` (by champion), or undefined. */
const matchEog = (players: ResultPlayer[], eog: EogPlayer[], champions: Record<number, Champion>) =>
  players.map((p) => eog.find((e) => champions[e.champion_id]?.key === p.champion_key));

/** The client's match history, when it came (the end-of-game stats have no frames, events, bans or objectives). */
const matchOf = (result: GameResult) => (result.eog?.source === "match" ? result.eog : null);

const useRows = (result: GameResult, champions: Record<number, Champion>, costs: Record<number, number>) =>
  useMemo(() => {
    const match = matchOf(result);
    const at15 = result.frames.find((f) => f.minute === 15);
    const matchAt15 = match?.frames.find((f) => f.minute === 15);
    const rows = {} as Record<TeamSide, Row[]>;
    for (const side of SIDES) {
      const eogPlayers = (result.eog?.players ?? []).filter((e) => e.side === side);
      // Not recorded during the game (the app wasn't on): the client's
      // players, in its order (roles unknown).
      const players: ResultPlayer[] =
        result[side].players.length > 0
          ? result[side].players
          : eogPlayers.map((e, i) => ({
              name: e.name,
              champion: champions[e.champion_id]?.name ?? "",
              champion_key: champions[e.champion_id]?.key ?? "",
              position: ROLES[i] ?? "",
              level: 0,
              kills: e.kills,
              deaths: e.deaths,
              assists: e.assists,
              creep_score: e.creep_score,
              ward_score: e.vision_score,
              items: e.items,
              total_gold: e.gold,
            }));
      const eog = matchEog(players, eogPlayers, champions);
      rows[side] = players.map((p, i) => {
        const e = eog[i];
        const itemValue = p.items.reduce((sum, id) => sum + (costs[id] ?? 0), 0);
        return {
          ...p,
          kills: e?.kills ?? p.kills,
          deaths: e?.deaths ?? p.deaths,
          assists: e?.assists ?? p.assists,
          creep_score: e?.creep_score ?? p.creep_score,
          items: e && e.items.length > 0 ? e.items : p.items,
          damage: e ? e.damage_to_champions : null,
          vision: e?.vision_score ?? p.ward_score,
          gold: e?.gold ?? p.total_gold ?? (Object.keys(costs).length ? itemValue : null),
          // The client's timeline when it came, else the app's record.
          cs15: matchAt15
            ? (matchAt15.players.find((f) => f.side === side && f.champion_id === e?.champion_id)?.creep_score ?? null)
            : (at15?.[side][i]?.creep_score ?? null),
        };
      });
    }
    return rows;
  }, [result, champions, costs]);

/** Blue minus red gold at each recorded minute (totals, else the items held). */
const useGoldDiff = (result: GameResult, costs: Record<number, number>) =>
  useMemo(() => {
    const match = matchOf(result);
    if (match && match.frames.length > 0) {
      const team = (f: (typeof match.frames)[number], side: TeamSide) =>
        f.players.filter((p) => p.side === side).reduce((sum, p) => sum + p.total_gold, 0);
      return match.frames.map((f) => ({ minute: f.minute, diff: team(f, "blue") - team(f, "red") }));
    }
    if (Object.keys(costs).length === 0) return [];
    const team = (ps: { total_gold: number | null; items: number[] }[]) =>
      ps.reduce((sum, p) => sum + (p.total_gold ?? p.items.reduce((s, id) => s + (costs[id] ?? 0), 0)), 0);
    return result.frames.map((f) => ({ minute: f.minute, diff: team(f.blue) - team(f.red) }));
  }, [result, costs]);

// ---- The result movie: the winner, first ------------------------------------

/** The winning team for MOVIE_MS each time the page loads: its name and side over its champions and players. */
const ResultMovie: React.FC<{ result: GameResult; teams: { blue: string; red: string }; leaving: boolean; waiting: boolean }> = ({
  result,
  teams,
  leaving,
  waiting,
}) => {
  // Waiting for the client's record: the winner isn't known yet.
  if (waiting) {
    return (
      <div className="absolute inset-0 result-movie flex flex-col items-center justify-center gap-6">
        <div className="arcane-title arcane-gold text-[40px] tracking-[0.6em] pl-[0.6em]">MATCH END</div>
        <div className="flex items-center gap-10 arcane-title font-black text-[96px] leading-none uppercase">
          <span className={SIDE_TEXT.blue}>{teams.blue}</span>
          <span className="text-white/40 text-[48px]">VS</span>
          <span className={SIDE_TEXT.red}>{teams.red}</span>
        </div>
        <div className="arcane-title text-white/60 text-[24px] tracking-[0.4em] pl-[0.4em] result-waiting">TALLYING THE RESULT</div>
      </div>
    );
  }
  const winner = result.winner;
  const players = winner ? result[winner].players : [];
  return (
    <div className={`absolute inset-0 result-movie ${leaving ? "result-movie-leave" : ""}`}>
      {/* The winners' champions, rising one by one, each with its player's name. */}
      <div className="absolute inset-0 flex justify-center items-end gap-3">
        {players.map((p, i) => (
          <div key={p.champion_key} className="result-movie-card" style={{ animationDelay: `${150 + i * 110}ms` }}>
            <img src={loadingArt(p.champion_key, 0)} className="absolute inset-0 w-full h-full object-cover object-[50%_15%] opacity-60" alt="" />
            <div className="absolute inset-x-0 bottom-0 h-[220px] result-movie-card-shade" />
            <div className="absolute inset-x-0 bottom-[44px] px-4 flex flex-col items-center">
              <div className="arcane-title text-[16px] tracking-[0.25em] arcane-gold">{ROLE_LABEL[(p.position || ROLES[i] || "").toLowerCase()] ?? ""}</div>
              {/* A name too long for the card runs round to the left. */}
              <Marquee text={p.name} align="center" className="w-full text-white font-bold text-[30px] leading-tight mt-1" />
              <div className="arcane-title text-[15px] tracking-[0.15em] text-white/60 mt-1 truncate max-w-full">{p.champion}</div>
            </div>
          </div>
        ))}
      </div>
      <div className="absolute inset-0 result-movie-shade" />
      <div className="absolute inset-x-0 top-[110px] flex flex-col items-center gap-5 result-movie-title">
        <div className="arcane-title arcane-gold text-[40px] tracking-[0.6em] pl-[0.6em]">VICTORY</div>
        <div
          className={`arcane-title font-black text-[150px] leading-none uppercase ${winner ? SIDE_TEXT[winner] : "text-white"}`}
          style={winner ? { textShadow: `0 0 60px ${SIDE_HEX[winner]}80` } : undefined}
        >
          {winner ? teams[winner] : "MATCH END"}
        </div>
        {winner && (
          <div className="arcane-title text-white/70 text-[28px] tracking-[0.4em] pl-[0.4em]">{winner === "blue" ? "BLUE SIDE" : "RED SIDE"}</div>
        )}
      </div>
    </div>
  );
};

// ---- The result -----------------------------------------------------------

const Header: React.FC<{ result: GameResult; teams: { blue: string; red: string }; series?: Series }> = ({ result, teams, series }) => {
  const length = result.eog?.game_length || result.game_time;
  const team = (side: TeamSide) => {
    const won = result.winner === side;
    const lost = result.winner !== null && !won;
    return (
      <div className={`flex-1 flex items-center gap-10 ${side === "red" ? "flex-row-reverse" : ""}`}>
        <div className={`flex flex-col ${side === "red" ? "items-end" : ""}`}>
          <div className={`flex items-center gap-4 ${side === "red" ? "flex-row-reverse" : ""}`}>
            <div className={`arcane-title text-[18px] tracking-[0.3em] ${SIDE_TEXT[side]}`}>{side === "blue" ? "BLUE SIDE" : "RED SIDE"}</div>
            <SeriesWins series={series} side={side} className="w-[34px] h-[10px]" />
          </div>
          <div className="arcane-title font-black text-[64px] leading-none uppercase text-white">{teams[side]}</div>
        </div>
        <div className={`arcane-title text-[30px] font-bold tracking-[0.2em] ${won ? "arcane-gold" : "text-white/40"}`}>
          {won ? "WIN" : lost ? "LOSS" : ""}
        </div>
        <div className="flex-1" />
        <div className={`arcane-num font-bold text-[84px] leading-none ${won ? "text-white" : "text-white/70"}`}>{result[side].score.kills}</div>
      </div>
    );
  };
  return (
    <div className="absolute inset-x-0 top-0 h-[150px] result-header flex items-center px-[60px] gap-12">
      {team("blue")}
      <div className="flex flex-col items-center w-[260px]">
        <div className="arcane-num font-bold text-[64px] leading-none text-white">{formatTime(length)}</div>
        <div className="arcane-title text-[16px] tracking-[0.3em] text-white/60 mt-2">GAME TIME</div>
      </div>
      {team("red")}
    </div>
  );
};

const Items: React.FC<{ items: number[]; version: string; side: TeamSide }> = ({ items, version, side }) => {
  // Six inventory slots and the trinket last (kept on the outer edge's far side).
  const slots = [...items.slice(0, 6), ...Array(Math.max(0, 6 - items.length)).fill(0)].slice(0, 6);
  const trinket = items[6] ?? 0;
  const cell = (id: number, key: string, trinketSlot = false) => (
    <div key={key} className={`w-[34px] h-[34px] shrink-0 bg-black/40 border border-white/10 ${trinketSlot ? "rounded-full overflow-hidden" : "rounded-[4px] overflow-hidden"}`}>
      {id > 0 && <img src={itemImage(version, id)} className="w-full h-full" alt="" />}
    </div>
  );
  return (
    <div className={`flex gap-[3px] ${side === "red" ? "flex-row-reverse" : ""}`}>
      {slots.map((id, i) => cell(id, String(i)))}
      <div className="w-[4px]" />
      {cell(trinket, "t", true)}
    </div>
  );
};

/**
 * One player, from the screen's outer edge inwards: items, champion, name
 * and K/D/A, damage dealt to champions (the most stands out), gold, and CS
 * at 15:00 (in gold when ahead of the lane opponent).
 */
const PlayerCell: React.FC<{ row: Row; opp?: Row; side: TeamSide; version: string; maxDamage: number }> = ({ row, opp, side, version, maxDamage }) => {
  const red = side === "red";
  // Ahead of the lane opponent at 15:00: in gold.
  const ahead15 = row.cs15 !== null && opp?.cs15 != null && row.cs15 > opp.cs15;
  const top = row.damage !== null && row.damage === maxDamage && maxDamage > 0;
  const align = red ? "items-start" : "items-end";
  return (
    <div className={`flex-1 min-w-0 flex items-center gap-3 h-full ${red ? "flex-row-reverse" : ""}`}>
      <Items items={row.items} version={version} side={side} />
      <img src={championImage(version, row.champion_key)} className="w-[68px] h-[68px] shrink-0 rounded-[6px] border border-white/15" alt="" />
      <div className={`flex flex-col w-[160px] shrink-0 min-w-0 ${red ? "items-end" : ""}`}>
        <div className="text-white font-bold text-[20px] leading-tight truncate max-w-full">{row.name}</div>
        <div className={`arcane-num text-[22px] font-bold text-white/85 ${red ? "text-right" : ""}`}>
          {row.kills} / <span className="text-[#ff7d8e]">{row.deaths}</span> / {row.assists}
        </div>
      </div>
      {/* Damage to champions: the number large, the bar against the most in the game. */}
      <div className={`flex-1 min-w-[130px] flex flex-col ${align}`}>
        <div className={`arcane-num font-bold text-[30px] leading-none ${top ? "arcane-gold" : "text-white"}`}>
          {row.damage !== null ? k(row.damage) : "—"}
        </div>
        <div className={`w-full h-[12px] mt-1.5 bg-white/10 rounded-full overflow-hidden flex ${red ? "" : "justify-end"}`}>
          {row.damage !== null && (
            <div
              className="h-full rounded-full result-damage-bar"
              style={{ width: `${(row.damage / Math.max(1, maxDamage)) * 100}%`, background: top ? "#d9bd82" : SIDE_HEX[side] }}
            />
          )}
        </div>
        <div className="arcane-title text-[11px] tracking-[0.15em] text-white/45 mt-1">DAMAGE</div>
      </div>
      <div className={`flex flex-col ${align} w-[76px] shrink-0`}>
        <div className="arcane-num font-bold text-[22px] leading-none text-white">{row.gold !== null ? k(row.gold) : "—"}</div>
        <div className="arcane-title text-[11px] tracking-[0.15em] text-white/45 mt-1">GOLD</div>
      </div>
      <div className={`flex flex-col ${align} w-[72px] shrink-0`} title="15:00 時点の CS（対面より多ければ金色）">
        <div className={`arcane-num font-bold text-[22px] leading-none ${ahead15 ? "arcane-gold" : "text-white"}`}>
          {row.cs15 ?? "—"}
        </div>
        <div className="arcane-title text-[11px] tracking-[0.15em] text-white/45 mt-1 whitespace-nowrap">CS 15MIN</div>
      </div>
    </div>
  );
};

const Players: React.FC<{ rows: Record<TeamSide, Row[]>; version: string }> = ({ rows, version }) => {
  const maxDamage = Math.max(0, ...[...rows.blue, ...rows.red].map((r) => r.damage ?? 0));
  const count = Math.max(rows.blue.length, rows.red.length);
  return (
    <div className="absolute inset-x-[40px] top-[170px] flex flex-col gap-[8px]">
      {Array.from({ length: count }, (_, i) => {
        const b = rows.blue[i];
        const r = rows.red[i];
        const role = (b?.position || r?.position || "").toLowerCase() || ROLES[i] || "";
        return (
          <div key={i} className="h-[90px] flex items-center gap-3 result-row px-3">
            {b ? <PlayerCell row={b} opp={r} side="blue" version={version} maxDamage={maxDamage} /> : <div className="flex-1" />}
            <div className="shrink-0 flex flex-col items-center" style={{ width: 110 }}>
              {role && <img src={positionIcon(role)} className="w-[32px] h-[32px] opacity-80" alt="" />}
              <div className="arcane-title text-[11px] tracking-[0.15em] text-white/50 mt-1">{ROLE_LABEL[role] ?? ""}</div>
            </div>
            {r ? <PlayerCell row={r} opp={b} side="red" version={version} maxDamage={maxDamage} /> : <div className="flex-1" />}
          </div>
        );
      })}
    </div>
  );
};

const Objectives: React.FC<{ result: GameResult; rows: Record<TeamSide, Row[]>; version: string; champions: Record<number, Champion> }> = ({
  result,
  rows,
  version,
  champions,
}) => {
  const gold = (side: TeamSide) => {
    const gs = rows[side].map((r) => r.gold);
    return gs.some((g) => g === null) ? null : gs.reduce<number>((s, g) => s + (g ?? 0), 0);
  };
  const match = matchOf(result);
  const events = match && match.events.length > 0 ? match.events : result.events;
  const count = (side: TeamSide, kinds: string[]) => events.filter((e) => e.side === side && kinds.includes(e.kind)).length;
  const objectives = (side: TeamSide) => (side === "blue" ? match?.blue_objectives : match?.red_objectives) ?? null;
  const lines: { label: string; icon: React.ReactNode; value: (side: TeamSide) => React.ReactNode }[] = [
    { label: "GOLD", icon: <GoldIcon className="w-5 h-5" />, value: (s) => (gold(s) !== null ? k(gold(s)!) : "—") },
    { label: "KILLS", icon: <KillsIcon className="w-5 h-5" />, value: (s) => result[s].score.kills },
    { label: "TOWERS", icon: <TowerIcon className="w-5 h-5" />, value: (s) => objectives(s)?.towers ?? result[s].score.towers },
    { label: "DRAGONS", icon: <ElementIcon className="w-5 h-5" />, value: (s) => count(s, ["dragon", "soul"]) },
    { label: "ELDERS", icon: <ElementIcon element="Elder" className="w-5 h-5" />, value: (s) => count(s, ["elder"]) },
    { label: "BARONS", icon: <BaronIcon className="w-5 h-5" />, value: (s) => objectives(s)?.barons ?? result[s].score.barons ?? count(s, ["baron"]) },
    { label: "HERALDS", icon: <HeraldIcon className="w-5 h-5" />, value: (s) => objectives(s)?.heralds ?? result[s].score.heralds ?? 0 },
    { label: "VOIDGRUBS", icon: <GrubIcon className="w-5 h-5" />, value: (s) => objectives(s)?.grubs ?? result[s].score.grubs ?? 0 },
  ];
  const bans = (side: TeamSide) => (
    <div className={`flex gap-1.5 ${side === "red" ? "flex-row-reverse" : ""}`}>
      {(() => {
        const fromMatch = side === "blue" ? match?.blue_bans : match?.red_bans;
        return fromMatch && fromMatch.length > 0 ? fromMatch : result[side].bans;
      })().map((id, i) => {
        const c = champions[id];
        return (
          <div key={i} className="relative w-[40px] h-[40px] rounded-[4px] overflow-hidden border border-white/10 bg-black/40">
            {c && <img src={championImage(version, c.key)} className="w-full h-full grayscale opacity-70" alt="" />}
          </div>
        );
      })}
    </div>
  );
  return (
    <div className="absolute left-[40px] top-[668px] w-[700px] h-[372px] result-panel px-6 py-3 flex flex-col">
      {lines.map((l) => (
        <div key={l.label} className="flex items-center h-[34px] border-b border-white/[0.07]">
          <div className="w-[200px] arcane-num font-bold text-[24px] text-white text-center">{l.value("blue")}</div>
          <div className="flex-1 flex items-center justify-center gap-2 arcane-title text-[15px] tracking-[0.2em] text-white/70">
            <span className="arcane-gold inline-flex">{l.icon}</span>
            {l.label}
          </div>
          <div className="w-[200px] arcane-num font-bold text-[24px] text-white text-center">{l.value("red")}</div>
        </div>
      ))}
      <div className="flex items-center flex-1">
        <div className="w-[200px] flex justify-center">{bans("blue")}</div>
        <div className="flex-1 text-center arcane-title text-[15px] tracking-[0.2em] text-white/70">BANS</div>
        <div className="w-[200px] flex justify-center">{bans("red")}</div>
      </div>
    </div>
  );
};

/** Gold difference (blue minus red) over the game, with what happened when it swung most. */
const GoldGraph: React.FC<{ diff: { minute: number; diff: number }[]; events: ResultEvent[]; length: number }> = ({ diff, events, length }) => {
  const W = 1080;
  const H = 280;
  const PAD_L = 70;
  const PAD_R = 20;
  const PAD_T = 30;
  const PAD_B = 34;
  const minutes = Math.max(1, length / 60, diff[diff.length - 1]?.minute ?? 1);
  const peak = Math.max(1000, ...diff.map((d) => Math.abs(d.diff)));
  const x = (m: number) => PAD_L + (m / minutes) * (W - PAD_L - PAD_R);
  const mid = PAD_T + (H - PAD_T - PAD_B) / 2;
  const y = (v: number) => mid - (v / peak) * ((H - PAD_T - PAD_B) / 2);
  const line = diff.map((d) => `${x(d.minute).toFixed(1)},${y(d.diff).toFixed(1)}`).join(" ");
  const area = diff.length ? `${x(diff[0].minute)},${mid} ${line} ${x(diff[diff.length - 1].minute)},${mid}` : "";
  // The three biggest one-minute swings (at least 1,500 gold), each with the
  // objective taken just before it, if any.
  const swings = diff
    .slice(1)
    .map((d, i) => ({ minute: d.minute, diff: d.diff, change: d.diff - diff[i].diff }))
    .filter((s) => Math.abs(s.change) >= 1500)
    .sort((a, b) => Math.abs(b.change) - Math.abs(a.change))
    .slice(0, 3)
    .map((s) => ({
      ...s,
      event: [...events].reverse().find((e) => e.time / 60 <= s.minute + 0.2 && e.time / 60 >= s.minute - 1.5),
    }));
  const ticks = Array.from({ length: Math.floor(minutes / 5) + 1 }, (_, i) => i * 5);
  return (
    <div className="absolute right-[40px] top-[668px] w-[1100px] h-[372px] result-panel px-2 py-2">
      <div className="arcane-title text-[15px] tracking-[0.25em] text-white/70 text-center">GOLD DIFFERENCE OVER TIME</div>
      <svg width={W} height={H + 40} className="block">
        <defs>
          <clipPath id="above">
            <rect x="0" y="0" width={W} height={mid} />
          </clipPath>
          <clipPath id="below">
            <rect x="0" y={mid} width={W} height={H} />
          </clipPath>
        </defs>
        {ticks.map((t) => (
          <g key={t}>
            <line x1={x(t)} x2={x(t)} y1={PAD_T} y2={H - PAD_B} stroke="rgb(255 255 255 / 0.08)" />
            <text x={x(t)} y={H - PAD_B + 22} textAnchor="middle" className="arcane-num" fill="rgb(255 255 255 / 0.5)" fontSize="15">
              {t}
            </text>
          </g>
        ))}
        <line x1={PAD_L} x2={W - PAD_R} y1={mid} y2={mid} stroke="rgb(255 255 255 / 0.3)" />
        <text x={PAD_L - 10} y={PAD_T + 6} textAnchor="end" fill={SIDE_HEX.blue} fontSize="15" className="arcane-num">
          +{k(peak)}
        </text>
        <text x={PAD_L - 10} y={H - PAD_B} textAnchor="end" fill={SIDE_HEX.red} fontSize="15" className="arcane-num">
          +{k(peak)}
        </text>
        {area && (
          <>
            <polygon points={area} fill={`${SIDE_HEX.blue}55`} clipPath="url(#above)" />
            <polygon points={area} fill={`${SIDE_HEX.red}55`} clipPath="url(#below)" />
            <polyline points={line} fill="none" stroke="#d9bd82" strokeWidth="2.5" strokeLinejoin="round" className="result-graph-line" />
          </>
        )}
        {/* Objectives along the bottom, in their team's colour. */}
        {events.map((e, i) => (
          <circle key={i} cx={x(e.time / 60)} cy={H - PAD_B - 4} r={4} fill={SIDE_HEX[e.side]} opacity={0.9} />
        ))}
        {swings.map((s) => (
          <g key={s.minute}>
            <circle cx={x(s.minute)} cy={y(s.diff)} r={6} fill="#d9bd82" stroke="#15161b" strokeWidth="2" />
          </g>
        ))}
      </svg>
      {/* The swings' labels, over the graph (HTML for the icons). */}
      {swings.map((s) => {
        const above = s.diff >= 0;
        const left = x(s.minute) + 8;
        return (
          <div
            key={s.minute}
            className="absolute flex items-center gap-1.5 px-2 py-0.5 rounded bg-black/70 border border-white/15 whitespace-nowrap result-swing"
            style={{ left: Math.min(left, W - 200), top: 30 + y(s.diff) + (above ? 10 : -34) }}
          >
            {s.event && <EventIcon e={s.event} className="w-4 h-4" />}
            <span className="arcane-title text-[12px] tracking-[0.1em] text-white">
              {s.event ? `${eventLabel(s.event)} ` : ""}
              <span className={s.change > 0 ? SIDE_TEXT.blue : SIDE_TEXT.red}>
                {s.change > 0 ? "+" : "−"}
                {k(Math.abs(s.change))}
              </span>
            </span>
          </div>
        );
      })}
    </div>
  );
};

const Result: React.FC<{ result: GameResult; teams: { blue: string; red: string }; series?: Series }> = ({ result, teams, series }) => {
  const version = useDataDragonVersion();
  const champions = useChampions(version);
  const costs = useItemCosts(version);
  const rows = useRows(result, champions, costs);
  const diff = useGoldDiff(result, costs);
  return (
    <div className="absolute inset-0 result-show">
      <Header result={result} teams={teams} series={series} />
      <Players rows={rows} version={version} />
      <Objectives result={result} rows={rows} version={version} champions={champions} />
      <GoldGraph
        diff={diff}
        events={matchOf(result)?.events.length ? matchOf(result)!.events : result.events}
        length={result.eog?.game_length || result.game_time}
      />
    </div>
  );
};

/**
 * The result movie for MOVIE_MS after the page loads, then the result. While
 * the client's match history is still being fetched (and no winner was set
 * by hand), the movie holds at "MATCH END" and plays the winner once it has
 * come.
 */
const ResultBoard: React.FC<{ state?: ViewState }> = ({ state }) => {
  const result = state?.result ?? null;
  // As they were in this game: the teams may have changed sides since.
  const swap = <T extends { blue: unknown; red: unknown }>(v: T): T => (result?.sides_swapped ? { ...v, blue: v.red, red: v.blue } : v);
  const teams = swap(state?.teams ?? { blue: "Blue", red: "Red" });
  const series = state && swap(state.series);
  const [phase, setPhase] = useState<"movie" | "leaving" | "result">("movie");
  const hasResult = result !== null;
  const waiting = result !== null && result.match_status === "waiting" && result.winner_manual === null;
  useEffect(() => {
    if (!hasResult || waiting) return;
    const leave = setTimeout(() => setPhase("leaving"), MOVIE_MS - 600);
    const done = setTimeout(() => setPhase("result"), MOVIE_MS);
    return () => {
      clearTimeout(leave);
      clearTimeout(done);
    };
  }, [hasResult, waiting]);
  return (
    <div className="result-stage absolute inset-0 overflow-hidden">
      {result === null ? (
        <div className="absolute inset-0 flex items-center justify-center arcane-title arcane-gold text-[28px] tracking-[0.4em]">NO GAME RECORDED</div>
      ) : phase === "result" ? (
        <Result result={result} teams={teams} series={series} />
      ) : (
        <ResultMovie result={result} teams={teams} leaving={phase === "leaving"} waiting={waiting} />
      )}
    </div>
  );
};

export default ResultBoard;
