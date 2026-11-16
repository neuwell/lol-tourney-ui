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

/** The broadcast overlay. */
const Viewer: React.FC<{ state?: ViewState }> = ({ state }) => {
  const scale = useStageScale();
  return (
    <div className="w-screen h-screen overflow-hidden">
      <div
        className="relative origin-top-left"
        style={
          {
            width: STAGE_W,
            height: STAGE_H,
            transform: `scale(${scale})`,
            "--overlay-bg-rgb": state ? hexToRgbTriplet(state.overlay_background) : undefined,
          } as React.CSSProperties
        }
      >
        <Scoreboard state={state} />
        <ObjectiveTimers state={state} />
        {state?.show_player_stats && state.game && <BottomBar game={state.game} />}
      </div>
    </div>
  );
};

export default Viewer;
