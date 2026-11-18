import { useEffect, useState } from "react";

/** `Date.now()`, refreshed every `intervalMs` (for countdowns). */
export const useNow = (intervalMs = 100) => {
  const [now, setNow] = useState(Date.now);
  useEffect(() => {
    const id = setInterval(() => setNow(Date.now()), intervalMs);
    return () => clearInterval(id);
  }, [intervalMs]);
  return now;
};
