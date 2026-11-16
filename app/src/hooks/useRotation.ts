import { useEffect, useState } from "react";

/** A counter that goes up by one every `intervalMs`; drives the overlay's rotating panels. */
export const useRotation = (intervalMs: number) => {
  const [tick, setTick] = useState(0);
  useEffect(() => {
    const id = setInterval(() => setTick((t) => t + 1), intervalMs);
    return () => clearInterval(id);
  }, [intervalMs]);
  return tick;
};
