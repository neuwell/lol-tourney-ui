/** Shared overlay colours (Tailwind arbitrary values). */
export const SIDE = {
  blue: { accent: "bg-[#3d8bff]", text: "text-[#7fb2ff]", border: "border-[#3d8bff]" },
  red: { accent: "bg-[#ff4655]", text: "text-[#ff8a94]", border: "border-[#ff4655]" },
} as const;

export type Side = keyof typeof SIDE;

/** Dark translucent panel used by every overlay element. */
export const PANEL = "bg-[#0b1220]/85 backdrop-blur-sm";

// Same element names as gamestats.mapTerrain / NextDrakeStatus.soul / TeamScore.dragons.
export const DRAGON_ICONS: Record<string, string> = {
  Infernal: "DragonInfernal.png",
  Ocean: "DragonOcean.png",
  Mountain: "DragonMountain.png",
  Cloud: "DragonCloud.png",
  Hextech: "DragonHextech.png",
  Chemtech: "DragonChemtech.png",
  Elder: "DragonElder.png",
};
