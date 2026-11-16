import { useEffect, useRef, useState } from "react";

// The app polls the game once a second; between updates, count on locally,
// but not more than this far past the last update (paused / disconnected game).
const MAX_EXTRAPOLATION_SECS = 1.5;

/**
 * The game time, advanced smoothly between the once-a-second updates, so
 * sub-second readouts (e.g. "9.4") count down continuously. `active` turns the
 * 10 Hz refresh on only while something needs it.
 */
export const useLiveGameTime = (gameTime: number, active: boolean) => {
  const received = useRef({ gameTime, at: performance.now() });
  if (received.current.gameTime !== gameTime) received.current = { gameTime, at: performance.now() };
  const [, setTick] = useState(0);

  useEffect(() => {
    if (!active) return;
    const id = setInterval(() => setTick((t) => t + 1), 100);
    return () => clearInterval(id);
  }, [active]);

  const elapsed = Math.min((performance.now() - received.current.at) / 1000, MAX_EXTRAPOLATION_SECS);
  return received.current.gameTime + elapsed;
};
