import React, { useLayoutEffect, useRef, useState } from "react";

/** Scrolling speed for text that doesn't fit, in px per second. */
const SPEED = 40;
/** Pause at each end, in ms. */
const PAUSE_MS = 1500;

/**
 * One line of text that fits its box: shown as is when it fits; otherwise it
 * pauses, slides slowly to its end, pauses, and slides back, inside the box.
 * A 150px overflow reaches its end in about 5 s, within one banner rotation
 * (8 s).
 */
const Marquee: React.FC<{ text: string; className?: string; align?: "left" | "center" | "right" }> = ({
  text,
  className = "",
  align = "left",
}) => {
  const box = useRef<HTMLSpanElement>(null);
  const track = useRef<HTMLSpanElement>(null);
  const [overflow, setOverflow] = useState(0);

  useLayoutEffect(() => {
    const measure = () => {
      if (box.current && track.current) {
        setOverflow(Math.max(0, Math.ceil(track.current.scrollWidth - box.current.clientWidth)));
      }
    };
    measure();
    const observer = new ResizeObserver(measure);
    if (box.current) observer.observe(box.current);
    if (track.current) observer.observe(track.current);
    // Web fonts arriving later change the width.
    document.fonts?.ready.then(measure);
    return () => observer.disconnect();
  }, [text]);

  useLayoutEffect(() => {
    const el = track.current;
    if (!el || overflow <= 0 || window.matchMedia("(prefers-reduced-motion: reduce)").matches) return;
    const slide = (overflow / SPEED) * 1000;
    const total = 2 * (PAUSE_MS + slide);
    const at = (ms: number) => ms / total;
    const start = "translateX(0)";
    const end = `translateX(-${overflow}px)`;
    const animation = el.animate(
      [
        { transform: start, offset: 0 },
        { transform: start, offset: at(PAUSE_MS) },
        { transform: end, offset: at(PAUSE_MS + slide) },
        { transform: end, offset: at(2 * PAUSE_MS + slide) },
        { transform: start, offset: 1 },
      ],
      { duration: total, iterations: Infinity, easing: "linear" },
    );
    return () => animation.cancel();
  }, [overflow, text]);

  const justify =
    overflow > 0 ? "justify-start" : { left: "justify-start", center: "justify-center", right: "justify-end" }[align];
  return (
    <span ref={box} className={`flex overflow-hidden whitespace-nowrap ${justify} ${className}`} title={text}>
      <span ref={track} className="shrink-0">
        {text}
      </span>
    </span>
  );
};

export default Marquee;
