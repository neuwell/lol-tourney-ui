import React, { useLayoutEffect, useRef, useState } from "react";

/** Scrolling speed for text that doesn't fit, in px per second. */
const SPEED = 40;
/** Pause at the start of every round, in ms, so the name can be read from its beginning. */
const PAUSE_MS = 1500;
/** Space between the end of the text and its next round, in em. */
const GAP_EM = 1.5;

/**
 * One line of text that fits its box: shown as is when it fits; otherwise it
 * pauses, then runs off to the left with a second copy following it, until
 * that copy stands where the first one began, and so on, round and round. A
 * 150px overflow reaches its end in about 5 s, within one banner rotation (8 s).
 */
const Marquee: React.FC<{ text: string; className?: string; align?: "left" | "center" | "right" }> = ({
  text,
  className = "",
  align = "left",
}) => {
  const box = useRef<HTMLSpanElement>(null);
  const track = useRef<HTMLSpanElement>(null);
  const copy = useRef<HTMLSpanElement>(null);
  // Width of the text when it doesn't fit; 0 when it does.
  const [width, setWidth] = useState(0);
  const runs = width > 0;

  useLayoutEffect(() => {
    const measure = () => {
      if (!box.current || !copy.current) return;
      const textWidth = copy.current.offsetWidth;
      setWidth(textWidth > box.current.clientWidth ? textWidth : 0);
    };
    measure();
    const observer = new ResizeObserver(measure);
    if (box.current) observer.observe(box.current);
    if (copy.current) observer.observe(copy.current);
    // Web fonts arriving later change the width.
    document.fonts?.ready.then(measure);
    return () => observer.disconnect();
  }, [text]);

  useLayoutEffect(() => {
    const el = track.current;
    if (!el || width <= 0 || window.matchMedia("(prefers-reduced-motion: reduce)").matches) return;
    const gap = GAP_EM * parseFloat(getComputedStyle(el).fontSize);
    const total = PAUSE_MS + ((width + gap) / SPEED) * 1000;
    // The track is two equal halves (text and gap), so -50% lands exactly where it began.
    const animation = el.animate(
      [
        { transform: "translateX(0)", offset: 0 },
        { transform: "translateX(0)", offset: PAUSE_MS / total },
        { transform: "translateX(-50%)", offset: 1 },
      ],
      { duration: total, iterations: Infinity, easing: "linear" },
    );
    return () => animation.cancel();
  }, [width, text]);

  const justify = runs ? "justify-start" : { left: "justify-start", center: "justify-center", right: "justify-end" }[align];
  const spacing = runs ? { paddingRight: `${GAP_EM}em` } : undefined;
  return (
    <span ref={box} className={`flex overflow-hidden whitespace-nowrap ${justify} ${className}`} title={text}>
      <span ref={track} className="shrink-0 flex">
        <span className="shrink-0" style={spacing}>
          <span ref={copy} className="inline-block">
            {text}
          </span>
        </span>
        {runs && (
          <span className="shrink-0" style={spacing} aria-hidden>
            {text}
          </span>
        )}
      </span>
    </span>
  );
};

export default Marquee;
