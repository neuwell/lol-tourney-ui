/** Side colours: sapphire for blue, ruby for red (see css/overlay.css for the theme). */
export const SIDE = {
  blue: {
    accent: "bg-[#4f97f0]",
    text: "text-[#8fbcf5]",
    // Buff panels: a light flat tint over the base colour.
    buff: "shadow-[inset_0_0_0_999px_rgba(79,151,240,0.14)]",
  },
  red: {
    accent: "bg-[#ec5068]",
    text: "text-[#f5949f]",
    buff: "shadow-[inset_0_0_0_999px_rgba(236,80,104,0.14)]",
  },
} as const;

export type Side = keyof typeof SIDE;

/** Translucent arcane panel used by every overlay element (css/overlay.css). */
export const PANEL = "arcane-panel";
