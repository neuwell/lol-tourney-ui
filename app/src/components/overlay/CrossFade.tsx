import React, { useEffect, useRef, useState } from "react";

const FADE_MS = 1200;

/** One layer of content: the current one, or one fading out, frozen at what it last showed. */
type Layer = { key: number; leaving: false } | { key: number; leaving: true; frozen: React.ReactNode };

/**
 * Switches content without a visible cut: the new content is placed
 * underneath at full opacity right away, and the previous content fades out
 * on top of it. The current content keeps re-rendering with live data; only
 * `id` changes trigger a transition.
 *
 * The outgoing layer is the very one that was on screen, kept mounted and
 * frozen at what it last showed, not a copy mounted afresh: a fresh copy
 * would have to load and paint its images again (the wanted poster's paper,
 * an SVG with heavy filters, takes a few frames), so it could flash empty
 * just as the fade starts.
 */
const CrossFade: React.FC<{ id: string; children: React.ReactNode; className?: string }> = ({ id, children, className = "" }) => {
  const [shown, setShown] = useState<{ id: string; layers: Layer[] }>({ id, layers: [{ key: 0, leaving: false }] });
  // What was on screen at the last commit: what an outgoing layer freezes at.
  const lastCommitted = useRef<React.ReactNode>(children);

  // React's "adjust state when a prop changes" pattern: compare during render.
  if (shown.id !== id) {
    const current = shown.layers[shown.layers.length - 1];
    setShown({
      id,
      layers: [
        ...shown.layers.slice(0, -1),
        { key: current.key, leaving: true, frozen: lastCommitted.current },
        { key: current.key + 1, leaving: false },
      ],
    });
  }

  useEffect(() => {
    lastCommitted.current = children;
  });

  const fading = shown.layers.length > 1;
  useEffect(() => {
    if (!fading) return;
    const timer = setTimeout(() => setShown((s) => ({ ...s, layers: s.layers.slice(-1) })), FADE_MS);
    return () => clearTimeout(timer);
  }, [shown.layers, fading]);

  // Layers stay in the order they came, so none is ever moved or remounted;
  // the outgoing ones are lifted above the current one instead (within this
  // box only: `isolate`).
  return (
    <div className={`relative isolate ${className}`}>
      {shown.layers.map((l) =>
        l.leaving ? (
          <div key={l.key} className="absolute inset-0 z-10 arcane-fade-out" style={{ animationDuration: `${FADE_MS}ms` }}>
            {l.frozen}
          </div>
        ) : (
          <div key={l.key} className="absolute inset-0">
            {children}
          </div>
        ),
      )}
    </div>
  );
};

export default CrossFade;
