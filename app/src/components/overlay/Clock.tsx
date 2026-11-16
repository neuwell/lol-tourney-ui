import React from "react";

/**
 * A time readout whose digits each take the same width, so a ticking clock
 * doesn't jitter (Cinzel has no tabular figures). Separators are narrower.
 */
const Clock: React.FC<{ text: string; className?: string }> = ({ text, className = "" }) => (
  <span className={`inline-flex justify-center ${className}`}>
    {[...text].map((c, i) => (
      <span
        key={i}
        className="inline-block text-center"
        style={{ width: /\d/.test(c) ? "0.64em" : c === ":" || c === "." ? "0.3em" : undefined }}
      >
        {c}
      </span>
    ))}
  </span>
);

export default Clock;
