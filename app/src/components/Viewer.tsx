import React, { useEffect, useState } from 'react'
import type { ViewState } from "../bindings/ViewState";
import Scoreboard from "./overlay/Scoreboard";
import BottomBar from "./overlay/BottomBar";
import ObjectiveTimers from "./overlay/ObjectiveTimers";

// The overlay is laid out on a fixed 1920x1080 stage (the OBS browser source
// size) and scaled to fit the window, so a browser preview of any size shows
// exactly what OBS will.
const STAGE_W = 1920;
const STAGE_H = 1080;

/** "#rrggbb" -> "r g b" for the --overlay-bg-rgb CSS variable. */
const hexToRgbTriplet = (hex: string) => {
  const m = /^#([0-9a-f]{2})([0-9a-f]{2})([0-9a-f]{2})$/i.exec(hex);
  return m ? m.slice(1).map((h) => parseInt(h, 16)).join(" ") : undefined;
};

const useStageScale = () => {
  const fit = () => Math.min(window.innerWidth / STAGE_W, window.innerHeight / STAGE_H);
  const [scale, setScale] = useState(fit);
  useEffect(() => {
    const onResize = () => setScale(fit());
    window.addEventListener("resize", onResize);
    return () => window.removeEventListener("resize", onResize);
  }, []);
  return scale;
};

/** Longest wait for the web fonts before showing the overlay anyway. */
const FONT_WAIT_MS = 3000;

/**
 * True once the overlay's web fonts (css/fonts.css) are in, or after
 * FONT_WAIT_MS. Until then text would be drawn in fallback fonts of other
 * widths (Times for Cinzel, a proportional face for the numbers) and jump
 * when the fonts arrive, which on a first load (nothing cached) is long
 * enough to see.
 */
const useFontsReady = () => {
  const [ready, setReady] = useState(false);
  useEffect(() => {
    const fonts = ['700 16px "Cinzel Variable"', '400 16px "Noto Sans JP Variable"', '700 16px "Roboto Mono Variable"'];
    const loaded = Promise.all(fonts.map((f) => document.fonts.load(f, "0123456789ABCabc")));
    const timeout = new Promise((resolve) => setTimeout(resolve, FONT_WAIT_MS));
    let alive = true;
    Promise.race([loaded, timeout])
      .catch(() => {})
      .then(() => alive && setReady(true));
    return () => {
      alive = false;
    };
  }, []);
  return ready;
};

/**
 * A fixed 1920x1080 stage scaled to the window, hidden until both the first
 * state from the app and the fonts are in, then faded in, so a (re)load never
 * flashes placeholder numbers ("0 - 0", "8:00") or text in the wrong font.
 */
export const Stage: React.FC<{ state?: ViewState; children: React.ReactNode }> = ({ state, children }) => {
  const scale = useStageScale();
  const fontsReady = useFontsReady();
  const ready = fontsReady && state !== undefined;
  return (
    <div className="w-screen h-screen overflow-hidden">
      <div
        className={`relative origin-top-left transition-opacity duration-300 ${ready ? "opacity-100" : "opacity-0"}`}
        style={
          {
            width: STAGE_W,
            height: STAGE_H,
            transform: `scale(${scale})`,
            "--overlay-bg-rgb": state ? hexToRgbTriplet(state.overlay_background) : undefined,
          } as React.CSSProperties
        }
      >
        {children}
      </div>
    </div>
  );
};

/** The broadcast overlay. */
const Viewer: React.FC<{ state?: ViewState }> = ({ state }) => (
  <Stage state={state}>
    <Scoreboard state={state} />
    <ObjectiveTimers state={state} />
    {state?.show_player_stats && state.game && (
      <BottomBar
        game={state.game}
        statsHidden={state.spectator.stats_hidden}
        // The clean screen hides the game's status, so the card is back for it;
        // so it is when the Replay API doesn't answer and there is no such status.
        gameStatus={state.spectator.available && (state.spectator.cycle_status || !!state.spectator.pick) && !state.spectator.clean && !state.spectator.clean_wanted}
      />
    )}
  </Stage>
);

export default Viewer;
