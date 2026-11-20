import React, { useEffect, useRef, useState } from "react";
import ReactDOM from "react-dom/client";

/*
 * The replay scene (OBS browser source, 1920x1080). Runs in a plain browser:
 * talks to the app's local server over HTTP.
 *
 * On load it asks what to play: the clips queued in the Control Panel, in
 * order, or the newest saved clip when nothing is queued. While playing it
 * reports the clip and its position, so the Control Panel can show the
 * seconds left; a queued clip that played to the end leaves the queue. After
 * the last clip the final frame stays on screen. To play something else,
 * reload the page (OBS: refresh the source, or turn on "Refresh browser when
 * scene becomes active").
 */

type Item = { file: string; url: string };
type Playlist = { items: Item[]; from_queue: boolean };

/** How often the position is reported while playing. */
const REPORT_MS = 250;

const post = (path: string, body?: unknown) =>
  fetch(path, {
    method: "POST",
    headers: body === undefined ? undefined : { "Content-Type": "application/json" },
    body: body === undefined ? undefined : JSON.stringify(body),
  }).catch(() => undefined);

const ReplayPage: React.FC = () => {
  const video = useRef<HTMLVideoElement>(null);
  const [playlist, setPlaylist] = useState<Playlist>();
  const [index, setIndex] = useState(0);

  useEffect(() => {
    fetch("/api/replay/playlist")
      .then((r) => r.json() as Promise<Playlist>)
      .then(setPlaylist)
      .catch(console.error);
  }, []);

  const item = playlist?.items[index];

  // Start each clip; with sound if the browser allows it (OBS does), muted otherwise.
  useEffect(() => {
    const v = video.current;
    if (!v || !item) return;
    v.muted = false;
    v.play().catch(() => {
      v.muted = true;
      v.play().catch(console.error);
    });
  }, [item]);

  // Report what is playing while it plays.
  useEffect(() => {
    if (!item || !playlist) return;
    const report = () => {
      const v = video.current;
      if (!v || v.paused || v.ended || !Number.isFinite(v.duration)) return;
      post("/api/replay/playing", { file: item.file, position: v.currentTime, duration: v.duration, from_queue: playlist.from_queue });
    };
    const timer = setInterval(report, REPORT_MS);
    return () => clearInterval(timer);
  }, [item, playlist]);

  const next = () => {
    if (!item || !playlist) return;
    post("/api/replay/finished", { file: item.file, from_queue: playlist.from_queue });
    if (index + 1 < playlist.items.length) setIndex(index + 1);
    else post("/api/replay/stopped");
  };

  return item ? (
    <video
      ref={video}
      key={`${index}:${item.file}`}
      src={item.url}
      playsInline
      onEnded={next}
      // A clip that can't be played (deleted meanwhile) is skipped.
      onError={next}
      style={{ position: "fixed", inset: 0, width: "100vw", height: "100vh", objectFit: "contain", background: "#000" }}
    />
  ) : null;
};

ReactDOM.createRoot(document.getElementById("root") as HTMLElement).render(
  <React.StrictMode>
    <ReplayPage />
  </React.StrictMode>
);
