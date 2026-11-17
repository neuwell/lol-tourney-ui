import React from "react";

/**
 * Right of the bottom bar, over the game's minimap: the panel's outer line
 * stays, with the base colour inside it as a frame (4px at the top, 12px at
 * the sides, 18px at the bottom, as the game's minimap sits high in this
 * square), and the rest is see-through so the spectator minimap shows. Fit
 * the minimap to the opening with the game's minimap scale setting.
 */
const MinimapFrame: React.FC = () => (
  <div
    className="h-full"
    style={{ borderStyle: "solid", borderWidth: "4px 12px 18px", borderColor: "rgb(var(--overlay-bg-rgb))" }}
  />
);

export default MinimapFrame;
