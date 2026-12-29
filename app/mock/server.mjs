// Scenario-replay mock of the Game Client API (Live Client Data).
//
// The game clock advances in real time (times MOCK_SPEED), and `eventdata`
// only returns events whose EventTime has already been reached, so spawn
// timers can be checked end to end without running the game.
//
// Usage:
//   yarn mock                                   # mock/db.json from 0:00 at 1x
//   MOCK_START=1450 MOCK_SPEED=10 yarn mock     # start at 24:10, 10x speed
//   MOCK_SCENARIO=mock/scenarios/foo.json yarn mock
//   MOCK_HIDE_EPIC_EVENTS=1 yarn mock           # like the real client: no Dragon/Baron/Herald kills
//
// The clock can be changed while it runs (see mock/ctl.mjs, `yarn mock:time`):
//   GET /mock                 status: { gameTime, speed, start, ended }
//   GET /mock/time?t=25:00    jump to a game time (seconds or m:ss)
//   GET /mock/reset           back to the start time
//   GET /mock/speed?x=10      speed multiplier (0 pauses)
//
// A `GameEnd` event (community-documented: { EventName: "GameEnd", Result:
// "Win" | "Lose" }, from the local player's point of view) ends the game and
// stops the clock at its time.
//
// Then run the app against it:
//   DEV_LOL_API_URL=http://localhost:3999/liveclientdata yarn tauri dev
//
// It also mocks the League client's champion select (LCU), replaying a
// tournament draft as a spectator sees it (mock/lcu/draft.mjs). The draft has
// its own clock, started with the server; MOCK_DRAFT_STEP sets the seconds a
// turn (default 6). Point the app at it with DEV_LCU_URL:
//   DEV_LCU_URL=http://localhost:3999/lcu yarn tauri dev
//   GET /lcu/lol-champ-select/v1/session   the session (404 once the draft is over)
//   GET /lcu/lol-gameflow/v1/gameflow-phase ChampSelect, then InProgress, EndOfGame once the
//                                          game has ended; Lobby after draft/lobby
//   GET /lcu/lol-end-of-game/v1/eog-stats-block  end-of-game stats once the game has ended
//   GET /lcu/lol-gameflow/v1/session              the game's id (4242)
//   GET/POST /replay/render                       the game's Replay API: what the spectator screen shows
//   GET/POST /replay/sequence                     camera keyframes it plays ({} takes them off)
//   GET /replay/playback                          the game time shown
//   GET /lcu/lol-match-history/v1/games/4242      its match history, 15 s after it ended
//   GET /lcu/lol-match-history/v1/game-timelines/4242  and its timeline
//   GET /mock/draft/lobby                  back to the lobby (no draft) until draft/reset or step
//   GET /mock/draft/reset                  start the draft again
//   GET /mock/draft/step?n=7               jump to the start of turn n (0-19; 20 = finalization)
//
// A scenario file is { "gamestats": {...}, "eventdata": { "Events": [...] }, "playerlist": [...] },
// e.g. the output of `yarn mock:record`. Each player's kill count follows the
// ChampionKill events replayed so far (kills, deaths, assists), levels and CS
// grow with the game time, and a ChampionKill victim stays dead for a while.
// Each player's `items` (official playeritems shape) is the final build: the
// inventory items (slots 0-5) appear one by one (every `mockItemEverySec`
// seconds, default 300; a mock-only field that isn't served), consumables and the trinket
// (slot 6) are there from the start, and the Role Quest slot (7: Bot's boots,
// Support's Control Wards) fills once the role quest is done (~15:00 here).
// An item with `upgradeDemo: { at, from: { itemID, displayName, price } }` is
// held from the start, served as `from` until game time `at` and as itself
// after: the support item, World Atlas at first, upgraded at ~15:00.
//
// Cooldowns aren't in the real API. For testing the display, a spell (or
// item) may carry `cooldownDemo: { total, period, offset }`: it is "used"
// every `period` seconds and served as `cooldown: { remaining, total }`.
//
// Shutdown gold (the bounty on a player) isn't in the real API either. A player
// may carry `shutdownGold: <gold>`, served as it is (db.json: Red's top laner
// always has 200).
//
// Total gold isn't in the real API (the app reads it from the spectator
// scoreboard on Windows). As demo data every player gets `totalGold`: 500 to
// start, then `mockGoldPerMin` (default by role) plus 300 a kill and 150 an
// assist. The teams' income rises and falls in turn (see `passiveGold`), so the
// gold lead swings back and forth like a real game's.

import { createServer } from "node:http";
import { readFileSync, statSync } from "node:fs";
import { PLANNING_SEC, sessionAt } from "./lcu/draft.mjs";

const port = Number(process.env.MOCK_PORT ?? 3999);
const start = Number(process.env.MOCK_START ?? 0);
const scenarioPath = process.env.MOCK_SCENARIO ?? new URL("./db.json", import.meta.url);

// The scenario is re-read whenever the file changes, so edits to the demo data
// show up without restarting (the game clock keeps running).
let scenario, allEvents, players, loadedMtime;
const load = () => {
  const mtime = statSync(scenarioPath).mtimeMs;
  if (mtime === loadedMtime) return;
  try {
    scenario = JSON.parse(readFileSync(scenarioPath, "utf8"));
  } catch (e) {
    // Keep serving the previous data while the file is half-written or invalid.
    if (scenario) return console.warn(`scenario not reloaded: ${e.message}`);
    throw e;
  }
  allEvents = scenario.eventdata?.Events ?? [];
  players = scenario.playerlist ?? [];
  if (loadedMtime !== undefined) console.log(`scenario reloaded: ${allEvents.length} events`);
  loadedMtime = mtime;
};
load();
// The clock: game time `base` at wall time `anchor`, running at `speed`.
const clock = { base: start, anchor: Date.now(), speed: Number(process.env.MOCK_SPEED ?? 1) };
const setClock = (time, speed = clock.speed) => Object.assign(clock, { base: Math.max(0, time), anchor: Date.now(), speed });

// The real game client didn't send these when tested; hide them to try the
// Control Panel's manual dragon entry. (The rift still transforms on the
// second DragonKill, as mapTerrain does in a real game.)
const hideEpicEvents = Boolean(process.env.MOCK_HIDE_EPIC_EVENTS);
const EPIC_EVENTS = ["DragonKill", "BaronKill", "HeraldKill"];

const withDemoCooldown = (obj, now) => {
  if (!obj?.cooldownDemo) return obj;
  const { cooldownDemo, ...rest } = obj;
  const { total, period, offset = 0 } = cooldownDemo;
  const sinceUse = (((now + offset) % period) + period) % period;
  return sinceUse < total ? { ...rest, cooldown: { remaining: total - sinceUse, total } } : rest;
};

// Role Quest slot as the app assumes it (src-tauri/src/usecase/roster.rs), and
// a rough time for the quest to be completed.
const QUEST_SLOT = 7;
const QUEST_DONE_AT = 900;

// Demo total gold per minute by role (before kills and assists).
const GOLD_PER_MINUTE = { TOP: 400, JUNGLE: 380, MIDDLE: 420, BOTTOM: 440, UTILITY: 280 };
/** Waves in a team's income: how far each swings above and below the rate, and over how long (s). */
const GOLD_SWINGS = [
  { amount: 0.3, period: 480 },
  { amount: 0.25, period: 1500 },
];

/**
 * Gold earned over time by `p` by `t` seconds, apart from kills: the rate
 * (`mockGoldPerMin`, else by role) times 1 plus the waves above, red's
 * opposite blue's, so one team pulls ahead and then the other, unevenly.
 * Never falls: the rate stays above 0.
 */
const passiveGold = (p, t) => {
  const perSec = (p.mockGoldPerMin ?? GOLD_PER_MINUTE[p.position] ?? 400) / 60;
  const phase = p.team === "CHAOS" ? Math.PI : 0;
  // The integral of perSec * (1 + Σ amount * cos(w t + phase)) from 0 to t.
  const waves = GOLD_SWINGS.reduce((sum, { amount, period }) => {
    const w = (2 * Math.PI) / period;
    return sum + (amount / w) * (Math.sin(w * t + phase) - Math.sin(phase));
  }, 0);
  return perSec * (t + waves);
};
/** `p`'s total gold at `t`, with `kills` and `assists` by then. */
const totalGoldAt = (p, t, kills, assists) => Math.floor(500 + passiveGold(p, t) + kills * 300 + assists * 150);

/** An `upgradeDemo` item as it is at `now` (see the header); the field itself isn't served. */
const withUpgrade = (item, now) => {
  if (!item?.upgradeDemo) return item;
  const { upgradeDemo, ...rest } = item;
  if (now >= upgradeDemo.at) return rest;
  const { itemID, displayName, price } = upgradeDemo.from;
  return {
    ...rest,
    itemID,
    displayName,
    price,
    rawDescription: `game_item_description_${itemID}`,
    rawDisplayName: `game_item_displayname_${itemID}`,
  };
};

// A GameEnd event in the scenario ends the game: the clock stops there.
const endTime = () => allEvents.find((e) => e.EventName === "GameEnd")?.EventTime ?? Infinity;
const gameTime = () => Math.min(clock.base + ((Date.now() - clock.anchor) / 1000) * clock.speed, endTime());

/** "1500", "25:00" or "1:02:03" -> seconds; NaN if malformed. */
const parseTime = (s) => {
  if (s == null || s === "") return NaN;
  const parts = String(s).split(":").map(Number);
  return parts.some((n) => !Number.isFinite(n) || n < 0) ? NaN : parts.reduce((acc, n) => acc * 60 + n, 0);
};

// The draft clock: draft time 0 at wall time `draftStart`.
const draftStepSec = Number(process.env.MOCK_DRAFT_STEP ?? 6);
let draftStart = Date.now();
// Set by /mock/draft/lobby: the client is back in the lobby (no draft) until reset.
let inLobby = false;
const draftTime = () => (Date.now() - draftStart) / 1000;
const draftStatus = () => ({ draftTime: draftTime(), stepSec: draftStepSec });

const status = () => ({ gameTime: gameTime(), speed: clock.speed, start, ended: gameTime() >= endTime() });

// Clock controls; each returns the new status, or an error message.
const controls = {
  "/mock": () => status(),
  "/mock/time": (q) => {
    const t = parseTime(q.get("t"));
    if (Number.isNaN(t)) return { error: "t must be seconds or m:ss, e.g. ?t=1500 or ?t=25:00" };
    setClock(t);
    return status();
  },
  "/mock/reset": () => {
    setClock(start);
    return status();
  },
  "/mock/draft/reset": () => {
    draftStart = Date.now();
    inLobby = false;
    return draftStatus();
  },
  "/mock/draft/lobby": () => {
    inLobby = true;
    return { ...draftStatus(), lobby: true };
  },
  "/mock/draft/step": (q) => {
    const n = Number(q.get("n"));
    if (!Number.isInteger(n) || n < 0) return { error: "n must be a turn number, e.g. ?n=7" };
    draftStart = Date.now() - (PLANNING_SEC + n * draftStepSec) * 1000;
    inLobby = false;
    return draftStatus();
  },
  "/mock/speed": (q) => {
    const x = Number(q.get("x"));
    if (!Number.isFinite(x) || x < 0) return { error: "x must be a number >= 0, e.g. ?x=10 (0 pauses)" };
    setClock(gameTime(), x);
    return status();
  },
};
const eventsSoFar = () => {
  const now = gameTime();
  return allEvents.filter((e) => e.EventTime <= now);
};

// Champion ids of db.json's champions, for the end-of-game stats.
const CHAMPION_IDS = { Ornn: 516, Vi: 254, Ahri: 103, Jinx: 222, Lulu: 117, Darius: 122, LeeSin: 64, Zed: 238, Caitlyn: 51, Thresh: 412 };
// Made-up damage to champions per role, for the end-of-game stats.
const DAMAGE_PER_MIN = { TOP: 520, JUNGLE: 380, MIDDLE: 760, BOTTOM: 820, UTILITY: 230 };

// The game's id in the League client (gameflow session, match history).
const GAME_ID = 4242;
/** Seconds after the game ends before its match history can be fetched (as in the real client). */
const MATCH_DELAY_SEC = 15;
/** Wall time (ms) the game ended at, or Infinity while it runs (or the clock is paused). */
const endedAtWall = () =>
  clock.speed > 0 && Number.isFinite(endTime()) ? clock.anchor + ((endTime() - clock.base) / clock.speed) * 1000 : Infinity;
const matchReady = () => status().ended && Date.now() >= endedAtWall() + MATCH_DELAY_SEC * 1000;
const champId = (p) => CHAMPION_IDS[p.rawChampionName.replace("game_character_displayname_", "")] ?? 0;
const DRAGON_SUBTYPES = { Fire: "FIRE_DRAGON", Water: "WATER_DRAGON", Earth: "EARTH_DRAGON", Air: "AIR_DRAGON", Hextech: "HEXTECH_DRAGON", Chemtech: "CHEMTECH_DRAGON", Elder: "ELDER_DRAGON" };

const routes = {
  // The gameflow session: the game's id while (and after) it runs.
  "/lcu/lol-gameflow/v1/session": () => ({ phase: status().ended ? "EndOfGame" : "InProgress", gameData: { gameId: GAME_ID } }),
  // The client's match history of the game (/lol-match-history/v1/games/<id>),
  // MATCH_DELAY_SEC after it ended; blue wins. Shaped like the real one (a
  // tournament-code game seen by a spectator), only the fields the app reads.
  [`/lcu/lol-match-history/v1/games/${GAME_ID}`]: () => {
    if (!matchReady()) return undefined;
    const list = routes["/liveclientdata/playerlist"]();
    const eog = routes["/lcu/lol-end-of-game/v1/eog-stats-block"]();
    const stats = eog.teams.flatMap((t) => t.players);
    const kills = (name) => allEvents.filter((e) => e.KillerName === name);
    const teamOf = (side) => list.filter((p) => p.team === side).map((p) => p.riotIdGameName);
    const count = (side, name) => allEvents.filter((e) => e.EventName === name && teamOf(side).includes(e.KillerName)).length;
    return {
      gameId: GAME_ID,
      gameDuration: Math.round(gameTime()),
      gameType: "CUSTOM_GAME",
      participantIdentities: list.map((p, i) => ({ participantId: i + 1, player: { gameName: p.riotIdGameName, tagLine: "JP1" } })),
      participants: list.map((p, i) => {
        const s = stats[i].stats;
        return {
          participantId: i + 1,
          teamId: p.team === "ORDER" ? 100 : 200,
          championId: champId(p),
          stats: {
            kills: s.CHAMPIONS_KILLED,
            deaths: s.NUM_DEATHS,
            assists: s.ASSISTS,
            goldEarned: s.GOLD_EARNED,
            totalMinionsKilled: s.MINIONS_KILLED,
            neutralMinionsKilled: 0,
            totalDamageDealtToChampions: s.TOTAL_DAMAGE_DEALT_TO_CHAMPIONS,
            visionScore: s.VISION_SCORE,
            ...Object.fromEntries(stats[i].items.map((id, slot) => [`item${slot}`, id])),
          },
        };
      }),
      teams: [
        ["ORDER", 100, [268, 113, 526, 58, 68]],
        ["CHAOS", 200, [429, 110, 897, 111, 57]],
      ].map(([side, teamId, bans]) => ({
        teamId,
        win: teamId === 100 ? "Win" : "Fail",
        bans: bans.map((championId, i) => ({ championId, pickTurn: i * 2 + (teamId === 100 ? 1 : 2) })),
        towerKills: count(side, "TurretKilled"),
        inhibitorKills: count(side, "InhibKilled"),
        dragonKills: count(side, "DragonKill"),
        baronKills: count(side, "BaronKill"),
        riftHeraldKills: count(side, "HeraldKill"),
        hordeKills: 0,
      })),
    };
  },
  // Its timeline (/lol-match-history/v1/game-timelines/<id>): a frame a
  // minute (gold and CS as the playerlist grows them) and the epic monsters
  // and inhibitors as events.
  [`/lcu/lol-match-history/v1/game-timelines/${GAME_ID}`]: () => {
    if (!matchReady()) return undefined;
    const list = scenario.playerlist ?? [];
    const idOf = (name) => list.findIndex((p) => p.riotIdGameName === name) + 1;
    const end = gameTime();
    const minutes = Math.floor(end / 60);
    const killsBy = (name, t) => allEvents.filter((e) => e.EventName === "ChampionKill" && e.EventTime <= t && e.KillerName === name).length;
    const assistsBy = (name, t) => allEvents.filter((e) => e.EventName === "ChampionKill" && e.EventTime <= t && e.Assisters?.includes(name)).length;
    const event = (e) => {
      const base = { timestamp: Math.round(e.EventTime * 1000), killerId: idOf(e.KillerName) };
      if (e.EventName === "DragonKill") return { ...base, type: "ELITE_MONSTER_KILL", monsterType: "DRAGON", monsterSubType: DRAGON_SUBTYPES[e.DragonType] ?? "" };
      if (e.EventName === "BaronKill") return { ...base, type: "ELITE_MONSTER_KILL", monsterType: "BARON_NASHOR" };
      if (e.EventName === "HeraldKill") return { ...base, type: "ELITE_MONSTER_KILL", monsterType: "RIFTHERALD" };
      if (e.EventName === "InhibKilled")
        return { ...base, type: "BUILDING_KILL", buildingType: "INHIBITOR_BUILDING", teamId: e.InhibKilled.includes("TChaos") ? 200 : 100 };
      return null;
    };
    const frames = [];
    for (let m = 0; m <= minutes + 1; m++) {
      const t = Math.min(m * 60, end);
      frames.push({
        timestamp: Math.round(t * 1000),
        participantFrames: Object.fromEntries(
          list.map((p, i) => {
            const cspm = { JUNGLE: 6, UTILITY: 1.2 }[p.position] ?? 8.5;
            const totalGold = totalGoldAt(p, t, killsBy(p.riotIdGameName, t), assistsBy(p.riotIdGameName, t));
            const cs = Math.floor((t / 60) * cspm);
            return [String(i + 1), { participantId: i + 1, totalGold, minionsKilled: cs, jungleMinionsKilled: 0 }];
          }),
        ),
        events: allEvents.filter((e) => e.EventTime > t - 60 && e.EventTime <= t).map(event).filter(Boolean),
      });
      if (t >= end) break;
    }
    return { frames };
  },
  // The League client's end-of-game stats (LCU /lol-end-of-game/v1/eog-stats-block),
  // from the players as they are now; blue wins. Only once the game has ended.
  "/lcu/lol-end-of-game/v1/eog-stats-block": () => {
    if (!status().ended) return undefined;
    const now = gameTime();
    const list = routes["/liveclientdata/playerlist"]();
    const team = (side, id) => ({
      teamId: id,
      isWinningTeam: id === 100,
      players: list
        .filter((p) => p.team === side)
        .map((p) => ({
          championId: CHAMPION_IDS[p.rawChampionName.replace("game_character_displayname_", "")] ?? 0,
          riotIdGameName: p.riotIdGameName,
          items: [...[0, 1, 2, 3, 4, 5].map((slot) => p.items.find((i) => i.slot === slot)?.itemID ?? 0), p.items.find((i) => i.slot === 6)?.itemID ?? 0],
          stats: {
            CHAMPIONS_KILLED: p.scores.kills,
            NUM_DEATHS: p.scores.deaths,
            ASSISTS: p.scores.assists,
            MINIONS_KILLED: p.scores.creepScore,
            NEUTRAL_MINIONS_KILLED: 0,
            GOLD_EARNED: p.totalGold,
            TOTAL_DAMAGE_DEALT_TO_CHAMPIONS: Math.round((now / 60) * (DAMAGE_PER_MIN[p.position] ?? 400) * (0.8 + (p.scores.kills % 5) * 0.1)),
            VISION_SCORE: Math.round((now / 60) * (p.position === "UTILITY" ? 2.6 : 0.9)),
          },
        })),
    });
    return { gameId: 4242, gameLength: Math.round(now), teams: [team("ORDER", 100), team("CHAOS", 200)] };
  },
  // The rift transforms after the 2nd dragon: until then the terrain is Default.
  "/liveclientdata/gamestats": () => ({
    ...scenario.gamestats,
    gameTime: gameTime(),
    mapTerrain:
      eventsSoFar().filter((e) => e.EventName === "DragonKill").length >= 2
        ? scenario.gamestats.mapTerrain
        : "Default",
  }),
  "/liveclientdata/eventdata": () => ({
    Events: hideEpicEvents ? eventsSoFar().filter((e) => !EPIC_EVENTS.includes(e.EventName)) : eventsSoFar(),
  }),
  "/liveclientdata/playerlist": () => {
    const now = gameTime();
    const kills = eventsSoFar().filter((e) => e.EventName === "ChampionKill");
    return players.map((p) => {
      const level = Math.min(18, 1 + Math.floor(now / 90));
      // Roughly the real curve: longer deaths later in the game.
      const deathLength = 6 + level * 2.5;
      const lastDeath = kills.filter((e) => e.VictimName === p.riotIdGameName).at(-1);
      const respawnTimer = lastDeath ? lastDeath.EventTime + deathLength - now : 0;
      const csPerMinute = { JUNGLE: 6, UTILITY: 1.2 }[p.position] ?? 8.5;
      const kills_ = kills.filter((e) => e.KillerName === p.riotIdGameName).length;
      const assists_ = kills.filter((e) => e.Assisters?.includes(p.riotIdGameName)).length;
      // One finished item every `mockItemEverySec` (default 5 minutes) after 3:00.
      const finished = Math.max(0, Math.floor((now - 180) / (p.mockItemEverySec ?? 300)) + 1);
      const items = (p.items ?? [])
        .filter((item) =>
          item.slot === QUEST_SLOT
            ? now >= QUEST_DONE_AT
            : item.upgradeDemo || item.slot === 6 || item.consumable || item.slot < finished,
        )
        .map((item) => withUpgrade(withDemoCooldown(item, now), now));
      const { mockItemEverySec, mockGoldPerMin, ...player } = p;
      return {
        ...player,
        summonerSpells: p.summonerSpells && {
          summonerSpellOne: withDemoCooldown(p.summonerSpells.summonerSpellOne, now),
          summonerSpellTwo: withDemoCooldown(p.summonerSpells.summonerSpellTwo, now),
        },
        level,
        isDead: respawnTimer > 0,
        respawnTimer: Math.max(0, respawnTimer),
        items,
        totalGold: totalGoldAt(p, now, kills_, assists_),
        scores: {
          ...p.scores,
          kills: kills_,
          deaths: kills.filter((e) => e.VictimName === p.riotIdGameName).length,
          assists: assists_,
          creepScore: Math.floor((now / 60) * csPerMinute),
          wardScore: Math.round((now / 60) * (p.position === "UTILITY" ? 2.4 : 0.8) * 10) / 10,
        },
      };
    });
  },
};

// The game's Replay API (/replay/render), as spectating with EnableReplayApi=1:
// what the spectator screen shows, changed by POSTing some of its fields.
const render = {
  interfaceAll: true, interfaceAnnounce: true, interfaceChat: true, interfaceFrames: true,
  interfaceKillCallouts: true, interfaceMinimap: true, interfaceNeutralTimers: true, interfaceReplay: true,
  interfaceScore: true, interfaceScoreboard: true, interfaceTarget: true, interfaceTimeline: true,
  fogOfWar: true, cameraMode: "top", cameraAttached: false, selectionName: "", fieldOfView: 40.0, depthOfFieldEnabled: false,
  cameraPosition: { x: 0, y: 1911, z: 0 }, cameraRotation: { x: 0, y: 56, z: 0 },
};

// Camera keyframes (/replay/sequence), kept but not played.
let sequence = {};

createServer((req, res) => {
  const url = new URL(req.url, "http://localhost");
  const path = url.pathname.replace(/\/$/, "") || "/";
  if (path === "/replay/playback") {
    res.writeHead(200, { "content-type": "application/json" });
    return res.end(JSON.stringify({ paused: false, seeking: false, speed: clock.speed, time: gameTime(), length: endTime() }));
  }
  if (path === "/replay/sequence") {
    if (req.method !== "POST") {
      res.writeHead(200, { "content-type": "application/json" });
      return res.end(JSON.stringify(sequence));
    }
    let body = "";
    req.on("data", (c) => (body += c));
    req.on("end", () => {
      try {
        sequence = JSON.parse(body || "{}");
        const tracks = Object.entries(sequence).map(([k, v]) => `${k} ×${v.length} (${v[0]?.time}–${v.at(-1)?.time}s)`);
        console.log(`sequence: ${tracks.join(", ") || "off"}`);
      } catch (e) {
        res.writeHead(400);
        return res.end(String(e));
      }
      res.writeHead(200, { "content-type": "application/json" });
      res.end(JSON.stringify(sequence));
    });
    return;
  }
  if (path === "/replay/render") {
    const reply = () => {
      res.writeHead(200, { "content-type": "application/json" });
      res.end(JSON.stringify(render));
    };
    if (req.method !== "POST") return reply();
    let body = "";
    req.on("data", (c) => (body += c));
    req.on("end", () => {
      try {
        const change = JSON.parse(body || "{}");
        Object.assign(render, change);
        console.log(`render: ${JSON.stringify(change)}`);
      } catch (e) {
        res.writeHead(400);
        return res.end(String(e));
      }
      reply();
    });
    return;
  }
  const control = controls[path];
  if (control) {
    const result = control(url.searchParams);
    if (path.startsWith("/mock/draft")) console.log(`draft: ${JSON.stringify(result)}`);
    else if (!result.error && path !== "/mock") console.log(`clock: ${result.gameTime.toFixed(0)}s at ${result.speed}x`);
    res.writeHead(result.error ? 400 : 200, { "content-type": "application/json" });
    res.end(JSON.stringify(result));
    return;
  }
  if (path === "/lcu/lol-gameflow/v1/gameflow-phase") {
    // In champion select while the draft runs, then in the game; or in the lobby.
    // Once the game has ended (its GameEnd event): the end-of-game screen.
    const phase = inLobby
      ? "Lobby"
      : sessionAt(draftTime(), { stepSec: draftStepSec })
        ? "ChampSelect"
        : status().ended
          ? "EndOfGame"
          : "InProgress";
    res.writeHead(200, { "content-type": "application/json" });
    res.end(JSON.stringify(phase));
    return;
  }
  if (path === "/lcu/lol-champ-select/v1/session") {
    const session = inLobby ? null : sessionAt(draftTime(), { stepSec: draftStepSec });
    res.writeHead(session ? 200 : 404, { "content-type": "application/json" });
    res.end(JSON.stringify(session ?? { errorCode: "RPC_ERROR", httpStatus: 404, message: "No active delegate" }));
    return;
  }
  load();
  const route = routes[path];
  if (!route) {
    res.writeHead(404, { "content-type": "application/json" });
    res.end(JSON.stringify({ errorCode: "RESOURCE_NOT_FOUND", httpStatus: 404 }));
    return;
  }
  const body = route();
  if (body === undefined) {
    res.writeHead(404, { "content-type": "application/json" });
    res.end(JSON.stringify({ errorCode: "RESOURCE_NOT_FOUND", httpStatus: 404 }));
    return;
  }
  res.writeHead(200, { "content-type": "application/json" });
  res.end(JSON.stringify(body));
}).listen(port, () => {
  console.log(`mock game client: http://localhost:${port}/liveclientdata`);
  console.log(`scenario: ${scenarioPath}  start: ${start}s  speed: ${clock.speed}x  events: ${allEvents.length}`);
  console.log(`clock controls: http://localhost:${port}/mock (time?t=25:00, reset, speed?x=10)`);
  console.log(`mock champion select: http://localhost:${port}/lcu (draft/reset, draft/step?n=7; ${draftStepSec}s a turn)`);
  if (hideEpicEvents) console.log("Dragon/Baron/Herald kill events hidden (MOCK_HIDE_EPIC_EVENTS)");
});
