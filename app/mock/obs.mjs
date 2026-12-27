// Stands in for OBS: just enough of obs-websocket (v5) for the app's scene
// switching, with the README's four scenes. No dependencies, so the WebSocket
// framing is done here (small text messages only).
//   yarn mock:obs      (OBS_PORT, default 4455; OBS_PASSWORD, default "mock")
//   curl -X POST localhost:4455 -d インゲーム   switches as if done in OBS
//   curl localhost:4455                         the scene on air
import { createHash, randomBytes } from "node:crypto";
import { createServer } from "node:http";

const PORT = Number(process.env.OBS_PORT ?? 4455);
const PASSWORD = process.env.OBS_PASSWORD ?? "mock";
// OBS sends the bottom of its list first.
const SCENES = ["リザルト", "リプレイ", "インゲーム", "バンピック"];
let current = "バンピック";
const clients = new Set();

const sha256 = (s) => createHash("sha256").update(s).digest("base64");

const frame = (opcode, payload) => {
  const n = payload.length;
  const head = n < 126 ? Buffer.from([0x80 | opcode, n]) : Buffer.from([0x80 | opcode, 126, n >> 8, n & 255]);
  return Buffer.concat([head, payload]);
};
const send = (socket, op, d) => socket.write(frame(1, Buffer.from(JSON.stringify({ op, d }))));

const show = (scene) => {
  if (scene === current) return;
  console.log(`${new Date().toLocaleTimeString()} ${current} → ${scene}`);
  current = scene;
  const event = { eventType: "CurrentProgramSceneChanged", eventIntent: 4, eventData: { sceneName: scene } };
  for (const c of clients) send(c, 5, event);
};

const handle = (socket, auth, { op, d }) => {
  if (op === 1) {
    if (d.authentication !== auth) {
      console.log("wrong password");
      const code = Buffer.from([4009 >> 8, 4009 & 255]);
      return socket.end(frame(8, code));
    }
    clients.add(socket);
    console.log("connected");
    return send(socket, 2, { negotiatedRpcVersion: 1 });
  }
  if (op !== 6) return;
  const reply = (requestStatus, responseData) =>
    send(socket, 7, { requestType: d.requestType, requestId: d.requestId, requestStatus, responseData });
  const ok = { result: true, code: 100 };
  if (d.requestType === "GetSceneList") {
    reply(ok, { currentProgramSceneName: current, scenes: SCENES.map((sceneName, sceneIndex) => ({ sceneIndex, sceneName })) });
  } else if (d.requestType === "SetCurrentProgramScene") {
    const { sceneName } = d.requestData;
    if (!SCENES.includes(sceneName)) return reply({ result: false, code: 600, comment: "No source was found" });
    reply(ok);
    show(sceneName);
  } else {
    reply({ result: false, code: 204, comment: "Unknown request type" });
  }
};

const server = createServer((req, res) => {
  let body = "";
  req.on("data", (c) => (body += c));
  req.on("end", () => {
    const scene = body.trim();
    if (req.method === "POST" && SCENES.includes(scene)) show(scene);
    res.end(`${current}\n`);
  });
});

server.on("upgrade", (req, socket) => {
  const accept = createHash("sha1")
    .update(`${req.headers["sec-websocket-key"]}258EAFA5-E914-47DA-95CA-C5AB0DC85B11`)
    .digest("base64");
  socket.write(`HTTP/1.1 101 Switching Protocols\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Accept: ${accept}\r\n\r\n`);
  const [salt, challenge] = [randomBytes(16).toString("base64"), randomBytes(16).toString("base64")];
  const auth = sha256(sha256(PASSWORD + salt) + challenge);
  send(socket, 0, { obsWebSocketVersion: "5.5.0", rpcVersion: 1, authentication: { challenge, salt } });
  socket.on("error", () => {});
  socket.on("close", () => clients.delete(socket));

  let buffer = Buffer.alloc(0);
  socket.on("data", (data) => {
    buffer = Buffer.concat([buffer, data]);
    while (buffer.length >= 6) {
      const long = (buffer[1] & 127) === 126;
      if (long && buffer.length < 8) return;
      const length = long ? buffer.readUInt16BE(2) : buffer[1] & 127;
      const start = long ? 8 : 6;
      if (buffer.length < start + length) return;
      const opcode = buffer[0] & 15;
      const mask = buffer.subarray(start - 4, start);
      const payload = Buffer.from(buffer.subarray(start, start + length).map((b, i) => b ^ mask[i % 4]));
      buffer = buffer.subarray(start + length);
      if (opcode === 8) return socket.end(frame(8, payload));
      if (opcode === 9) socket.write(frame(10, payload));
      if (opcode === 1) handle(socket, auth, JSON.parse(payload.toString()));
    }
  });
});

server.listen(PORT, () => console.log(`mock OBS on :${PORT} (password: ${PASSWORD})`));
