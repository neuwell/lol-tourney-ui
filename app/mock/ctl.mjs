// Change the running mock's game clock.
//
//   yarn mock:time 25:00     jump to 25:00 (or seconds: 1500)
//   yarn mock:reset          back to the start time (MOCK_START)
//   yarn mock:speed 10       10x speed (0 pauses, 1 is real time)
//   yarn mock:status         show the current game time and speed
//
// Target: MOCK_URL, else the origin of DEV_LOL_API_URL (in the devcontainer,
// the compose `mock` service), else http://localhost:3999.

const [command, arg] = process.argv.slice(2);

const base =
  process.env.MOCK_URL ??
  (process.env.DEV_LOL_API_URL ? new URL(process.env.DEV_LOL_API_URL).origin : "http://localhost:3999");

const paths = {
  time: arg === undefined ? null : `/mock/time?t=${encodeURIComponent(arg)}`,
  reset: "/mock/reset",
  speed: arg === undefined ? null : `/mock/speed?x=${encodeURIComponent(arg)}`,
  status: "/mock",
};

const path = paths[command];
if (!path) {
  console.error("usage: node mock/ctl.mjs time <25:00|1500> | reset | speed <x> | status");
  process.exit(1);
}

const fmt = (s) => `${Math.floor(s / 60)}:${String(Math.floor(s % 60)).padStart(2, "0")}`;

try {
  const res = await fetch(base + path);
  const body = await res.json();
  if (res.status === 404) {
    console.error(
      `the mock at ${base} doesn't support clock controls: it's running older code. Restart it ` +
        "(the compose mock: run `docker restart $(docker ps -q --filter label=com.docker.compose.service=mock)` on the host).",
    );
    process.exit(1);
  }
  if (!res.ok) {
    console.error(body.error ?? `HTTP ${res.status}`);
    process.exit(1);
  }
  console.log(
    `${base}: game time ${fmt(body.gameTime)} (${body.gameTime.toFixed(0)}s), speed ${body.speed}x${body.ended ? " (game over)" : ""}`,
  );
} catch (e) {
  console.error(`could not reach the mock at ${base} (${e.message}). Is it running? Set MOCK_URL to point elsewhere.`);
  process.exit(1);
}
