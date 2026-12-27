import React from "react";

/**
 * Right of the bottom bar, over the game's minimap: the base colour
 * as a frame (5px at the top, 11px at the sides, 15px at the bottom, as the game's minimap sits high in this
 * square), and the rest is see-through so the spectator minimap shows. Fit
 * the minimap to the opening with the game's minimap scale setting.
 */
const MinimapFrame: React.FC = () => (
  <div
    className="h-full"
    style={{ borderStyle: "solid", borderWidth: "5px 11px 15px", borderColor: "rgb(var(--overlay-bg-rgb))" }}
  />
);

export default MinimapFrame;
