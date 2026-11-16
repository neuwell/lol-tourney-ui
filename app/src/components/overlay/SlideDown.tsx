import React, { useEffect, useRef, useState } from "react";

const SLIDE_MS = 500;

/**
 * Drops its content in from above the screen when `show` turns on, and slides
 * it back up when it turns off. While leaving it keeps showing what was last
 * on screen, so the panel doesn't change or vanish mid-slide.
 */
const SlideDown: React.FC<{ show: boolean; children: React.ReactNode }> = ({ show, children }) => {
  // mounted: in the DOM; down: at its resting position (vs. tucked up above).
  const [mounted, setMounted] = useState(show);
  const [down, setDown] = useState(show);
  const lastShown = useRef<React.ReactNode>(children);
  if (show) lastShown.current = children;

  useEffect(() => {
    if (show) {
      setMounted(true);
      // Let the tucked-up position render first, then transition down.
      const frame = requestAnimationFrame(() => requestAnimationFrame(() => setDown(true)));
      return () => cancelAnimationFrame(frame);
    }
    setDown(false);
    const timer = setTimeout(() => setMounted(false), SLIDE_MS);
    return () => clearTimeout(timer);
  }, [show]);

  if (!mounted) return null;
  return (
    <div
      className="ease-in-out"
      style={{
        transform: down ? "translateY(0)" : "translateY(-110%)",
        transition: `transform ${SLIDE_MS}ms`,
      }}
    >
      {show ? children : lastShown.current}
    </div>
  );
};

export default SlideDown;
