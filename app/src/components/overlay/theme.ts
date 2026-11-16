/** Side colours: sapphire for blue, ruby for red (see css/overlay.css for the theme). */
export const SIDE = {
  blue: {
    accent: "bg-[#6aaeff]",
    text: "text-[#a9d0ff]",
    border: "border-[#6aaeff]",
    // Buff panels: a team-coloured edge and a light flat tint over the base colour.
    buff: "border-[#6aaeff]/80 shadow-[inset_0_0_0_999px_rgba(106,174,255,0.14)]",
  },
  red: {
    accent: "bg-[#ff6b80]",
    text: "text-[#ffb0bb]",
    border: "border-[#ff6b80]",
    buff: "border-[#ff6b80]/80 shadow-[inset_0_0_0_999px_rgba(255,107,128,0.14)]",
  },
} as const;

export type Side = keyof typeof SIDE;

/** Translucent arcane panel used by every overlay element (css/overlay.css). */
export const PANEL = "arcane-panel";
