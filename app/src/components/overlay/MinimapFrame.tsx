import React from "react";

/**
 * Right of the bottom bar: an ornamental frame around the game's own minimap.
 * The centre stays fully transparent so the spectator minimap shows through;
 * align the minimap with the frame using the game's minimap scale setting.
 */
const MinimapFrame: React.FC = () => (
  <div className="relative h-full p-1.5">
    <div className="relative h-full rounded-sm border border-[#d9bd82]/50">
      <div className="absolute inset-[3px] rounded-sm border border-[#d9bd82]/15" />
      {["-top-1.5 -left-1.5", "-top-1.5 -right-1.5", "-bottom-1.5 -left-1.5", "-bottom-1.5 -right-1.5"].map((pos) => (
        <span key={pos} className={`absolute ${pos} arcane-star text-sm`}>✦</span>
      ))}
    </div>
  </div>
);

export default MinimapFrame;
