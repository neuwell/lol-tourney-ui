// Record a real game into a scenario file for `yarn mock`.
//
// Run while a game (or replay/spectate) is in progress on this PC:
//   yarn mock:record                        # -> mock/scenarios/<timestamp>.json
//   yarn mock:record mock/scenarios/x.json  # explicit output path
//
// It polls gamestats/eventdata/playerlist every second and rewrites the file each time,
// so stopping with Ctrl+C at any point keeps everything recorded so far.
// LIVE_CLIENT_URL overrides the default https://127.0.0.1:2999/liveclientdata.

import { request } from "node:https";
import { mkdirSync, writeFileSync } from "node:fs";
import { dirname } from "node:path";

const base = process.env.LIVE_CLIENT_URL ?? "https://127.0.0.1:2999/liveclientdata";
const stamp = new Date().toISOString().replace(/[:.]/g, "-");
const out = process.argv[2] ?? `mock/scenarios/${stamp}.json`;

// The game uses a Riot self-signed certificate.
const get = (path) =>
  new Promise((resolve, reject) => {
    const req = request(`${base}/${path}`, { rejectUnauthorized: false, timeout: 3000 }, (res) => {
      let body = "";
      res.on("data", (chunk) => (body += chunk));
      res.on("end", () =>
        res.statusCode === 200 ? resolve(JSON.parse(body)) : reject(new Error(`${path}: HTTP ${res.statusCode}`)),
      );
    });
    req.on("timeout", () => req.destroy(new Error(`${path}: timeout`)));
    req.on("error", reject);
    req.end();
  });

mkdirSync(dirname(out), { recursive: true });
console.log(`recording ${base} -> ${out} (Ctrl+C to stop)`);

let lastCount = -1;
setInterval(async () => {
  try {
    const [gamestats, eventdata, playerlist] = await Promise.all([
      get("gamestats"),
      get("eventdata"),
      get("playerlist"),
    ]);
    writeFileSync(out, JSON.stringify({ gamestats, eventdata, playerlist }, null, 2));
    const count = eventdata.Events?.length ?? 0;
    if (count !== lastCount) {
      const latest = eventdata.Events?.at(-1);
      console.log(`${gamestats.gameTime.toFixed(0)}s  events: ${count}  latest: ${latest?.EventName ?? "-"}`);
      lastCount = count;
    }
  } catch (e) {
    console.warn(`waiting for game: ${e.message}`);
  }
}, 1000);
