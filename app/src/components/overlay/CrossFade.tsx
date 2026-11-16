import React, { useEffect, useRef, useState } from "react";

const FADE_MS = 1200;

type Leaving = { key: number; node: React.ReactNode };

/**
 * Switches content without a visible cut: the new content is placed
 * underneath at full opacity right away, and the previous content (a frozen
 * snapshot of what was last on screen) fades out on top of it. The current
 * content keeps re-rendering with live data; only `id` changes trigger a
 * transition.
 */
const CrossFade: React.FC<{ id: string; children: React.ReactNode; className?: string }> = ({ id, children, className = "" }) => {
  const [shown, setShown] = useState<{ id: string; leaving: Leaving[]; seq: number }>({ id, leaving: [], seq: 0 });
  // What was on screen at the last commit, used as the outgoing snapshot.
  const lastCommitted = useRef<React.ReactNode>(children);

  // React's "adjust state when a prop changes" pattern: compare during render.
  if (shown.id !== id) {
    const seq = shown.seq + 1;
    setShown({ id, seq, leaving: [...shown.leaving, { key: seq, node: lastCommitted.current }] });
  }

  useEffect(() => {
    lastCommitted.current = children;
  });

  useEffect(() => {
    if (shown.leaving.length === 0) return;
    const timer = setTimeout(() => setShown((s) => ({ ...s, leaving: [] })), FADE_MS);
    return () => clearTimeout(timer);
  }, [shown.leaving]);

  return (
    <div className={`relative ${className}`}>
      <div className="absolute inset-0">{children}</div>
      {shown.leaving.map((l) => (
        <div key={l.key} className="absolute inset-0 arcane-fade-out" style={{ animationDuration: `${FADE_MS}ms` }}>
          {l.node}
        </div>
      ))}
    </div>
  );
};

export default CrossFade;
