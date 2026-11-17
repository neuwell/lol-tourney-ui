import React from "react";

/**
 * Right of the bottom bar, over the game's minimap: the panel's outer line
 * stays, with a thin (2px) ring of the base colour just inside it, and the
 * rest is see-through so the spectator minimap shows. Fit the minimap to the
 * opening with the game's minimap scale setting.
 */
const MinimapFrame: React.FC = () => (
  <div className="h-full border-2" style={{ borderColor: "rgb(var(--overlay-bg-rgb))" }} />
);

export default MinimapFrame;
