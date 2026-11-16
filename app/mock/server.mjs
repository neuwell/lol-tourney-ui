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
//
// Then run the app against it:
//   DEV_LOL_API_URL=http://localhost:3999/liveclientdata yarn tauri dev
//
// A scenario file is { "gamestats": {...}, "eventdata": { "Events": [...] }, "playerlist": [...] },
// e.g. the output of `yarn mock:record`. Each player's kill count follows the
// ChampionKill events replayed so far (kills, deaths, assists), levels, CS and
// items grow with the game time (items from each player's `build` list, plus
// `trinket` in slot 6), and a ChampionKill victim stays dead for a while.

import { createServer } from "node:http";
import { readFileSync } from "node:fs";

const port = Number(process.env.MOCK_PORT ?? 3999);
const speed = Number(process.env.MOCK_SPEED ?? 1);
const start = Number(process.env.MOCK_START ?? 0);
const scenarioPath = process.env.MOCK_SCENARIO ?? new URL("./db.json", import.meta.url);

const scenario = JSON.parse(readFileSync(scenarioPath, "utf8"));
const allEvents = scenario.eventdata?.Events ?? [];
const players = scenario.playerlist ?? [];
const startedAt = Date.now();

const gameTime = () => start + ((Date.now() - startedAt) / 1000) * speed;
const eventsSoFar = () => {
  const now = gameTime();
  return allEvents.filter((e) => e.EventTime <= now);
};

const routes = {
  // The rift transforms after the 2nd dragon: until then the terrain is Default.
  "/liveclientdata/gamestats": () => ({
    ...scenario.gamestats,
    gameTime: gameTime(),
    mapTerrain:
      eventsSoFar().filter((e) => e.EventName === "DragonKill").length >= 2
        ? scenario.gamestats.mapTerrain
        : "Default",
  }),
  "/liveclientdata/eventdata": () => ({ Events: eventsSoFar() }),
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
      // One finished item about every 5 minutes after 3:00.
      const built = (p.build ?? []).slice(0, Math.max(0, Math.floor((now - 180) / 300) + 1));
      const items = [
        ...built.map((itemID, slot) => ({ itemID, slot })),
        ...(p.trinket ? [{ itemID: p.trinket, slot: 6 }] : []),
      ];
      const { build, trinket, ...player } = p;
      return {
        ...player,
        level,
        isDead: respawnTimer > 0,
        respawnTimer: Math.max(0, respawnTimer),
        items,
        scores: {
          ...p.scores,
          kills: kills.filter((e) => e.KillerName === p.riotIdGameName).length,
          deaths: kills.filter((e) => e.VictimName === p.riotIdGameName).length,
          assists: kills.filter((e) => e.Assisters?.includes(p.riotIdGameName)).length,
          creepScore: Math.floor((now / 60) * csPerMinute),
        },
      };
    });
  },
};

createServer((req, res) => {
  const path = new URL(req.url, "http://localhost").pathname;
  const route = routes[path];
  if (!route) {
    res.writeHead(404, { "content-type": "application/json" });
    res.end(JSON.stringify({ errorCode: "RESOURCE_NOT_FOUND", httpStatus: 404 }));
    return;
  }
  res.writeHead(200, { "content-type": "application/json" });
  res.end(JSON.stringify(route()));
}).listen(port, () => {
  console.log(`mock game client: http://localhost:${port}/liveclientdata`);
  console.log(`scenario: ${scenarioPath}  start: ${start}s  speed: ${speed}x  events: ${allEvents.length}`);
});
