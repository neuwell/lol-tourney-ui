/** Side colours: sapphire for blue, ruby for red (see css/overlay.css for the theme). */
export const SIDE = {
  blue: { accent: "bg-[#6aaeff]", text: "text-[#a9d0ff]", border: "border-[#6aaeff]" },
  red: { accent: "bg-[#ff6b80]", text: "text-[#ffb0bb]", border: "border-[#ff6b80]" },
} as const;

export type Side = keyof typeof SIDE;

/** Translucent arcane panel used by every overlay element (css/overlay.css). */
export const PANEL = "arcane-panel";
