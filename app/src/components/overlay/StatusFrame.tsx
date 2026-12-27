import React from "react";
import { PANEL } from "./theme";

/**
 * Around the game's own champion status in the bottom left corner, so that it
 * blinks inside a frame that stays when the auto camera cuts. The base colour
 * covers the status' gold edge and nothing else: its contents start a few
 * pixels further in, and the buffs' icons sit right above.
 *
 * Measured on a 1920x1080 screen at the standard HUD size, from the bottom
 * left: the gold runs at 246-249px (top), 115-118px (bottom) and 302-306px
 * (right); the buffs start at 253px, the contents end at 227px, 122px and
 * 293px. The bottom is also the lid over the game's spectator controls (auto
 * camera, fog of war).
 */
const StatusFrame: React.FC = () => (
  <div className={`${PANEL} absolute inset-x-0 bottom-0 h-[251px] overflow-hidden rounded-t-lg bg-transparent`}>
    <div
      className="h-full"
      style={{ borderStyle: "solid", borderWidth: "7px 8px 119px 4px", borderColor: "rgb(var(--overlay-bg-rgb))" }}
    />
    {/* The gold ornament in the status' top right corner. */}
    <div className="overlay-bg-full absolute right-0 top-0 w-[32px] h-[32px] rounded-bl-full" />
  </div>
);

export default StatusFrame;
