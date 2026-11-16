import React from "react";

/*
 * Flat line icons for the overlay, drawn for this project (Data Dragon has no
 * objective/stat icons). 24x24, 1.75px strokes with round ends, in the
 * current text colour so they follow the theme.
 */

type IconProps = { className?: string; title?: string };

const Svg: React.FC<IconProps & { children: React.ReactNode }> = ({ className = "w-5 h-5", title, children }) => (
  <svg
    viewBox="0 0 24 24"
    fill="none"
    stroke="currentColor"
    strokeWidth={1.75}
    strokeLinecap="round"
    strokeLinejoin="round"
    className={className}
    role={title ? "img" : undefined}
    aria-hidden={title ? undefined : true}
  >
    {title && <title>{title}</title>}
    {children}
  </svg>
);

/** Turret: crenellated top, tapering body, wide base. */
export const TowerIcon: React.FC<IconProps> = (p) => (
  <Svg {...p}>
    <path d="M7 4v4h10V4M7 4h2v2h2V4h2v2h2V4h2" />
    <path d="M8.5 8 9.5 18h5l1-10" />
    <path d="M6.5 20.5h11M8 18h8l.8 2.5H7.2z" />
    <path d="M12 11v3" />
  </Svg>
);

/** Gold: a coin with an inner rim. */
export const GoldIcon: React.FC<IconProps> = (p) => (
  <Svg {...p}>
    <circle cx="12" cy="12" r="8" />
    <circle cx="12" cy="12" r="4.5" />
    <path d="M12 9.5v5" />
  </Svg>
);

/** Voidgrub: a segmented larva with a single eye. */
export const GrubIcon: React.FC<IconProps> = (p) => (
  <Svg {...p}>
    <path d="M4.5 15.5c0-4.4 3.4-8 7.5-8s7.5 3.6 7.5 8c0 1.4-1.1 2.5-2.5 2.5h-10c-1.4 0-2.5-1.1-2.5-2.5z" />
    <path d="M9 8.5c.6 2.5.6 6.5 0 9.5M15 8.5c-.6 2.5-.6 6.5 0 9.5" />
    <circle cx="12" cy="12.5" r="1.2" fill="currentColor" stroke="none" />
    <path d="M10 7.8 8.5 4.5M14 7.8l1.5-3.3" />
  </Svg>
);

/** Baron: a horned serpent's head. */
export const BaronIcon: React.FC<IconProps> = (p) => (
  <Svg {...p}>
    <path d="M6 9c0-3 2.7-5 6-5s6 2 6 5v3.5c0 3.6-2.7 6.5-6 7.5-3.3-1-6-3.9-6-7.5z" />
    <path d="M6.5 7 3.5 3.5 4 9M17.5 7l3-3.5L20 9" />
    <path d="M9 12.5l2 1M15 12.5l-2 1" />
    <path d="M10.5 17h3" />
  </Svg>
);

/** Kills: two crossed blades. */
export const KillsIcon: React.FC<IconProps> = (p) => (
  <Svg {...p}>
    <path d="M14.5 17.5 4 7V4h3l10.5 10.5" />
    <path d="M13 19l6-6M16 16l3 3M19 21l2-2" />
    <path d="M9.5 17.5 20 7V4h-3L6.5 14.5" />
    <path d="M11 19l-6-6M8 16l-3 3M5 21l-2-2" />
  </Svg>
);

/** Dragon (element unknown): a wing over a claw-like crest. */
export const DragonIcon: React.FC<IconProps> = (p) => (
  <Svg {...p}>
    <path d="M12 20c-4-2-7-5.5-7-10 2.5 1.2 4.3 1.2 5.5 0C11.2 7.5 11.6 5.6 12 4c.4 1.6.8 3.5 1.5 6 1.2 1.2 3 1.2 5.5 0 0 4.5-3 8-7 10z" />
    <path d="M12 9v7" />
  </Svg>
);

/** Rift Herald: a shelled head with one large eye. */
export const HeraldIcon: React.FC<IconProps> = (p) => (
  <Svg {...p}>
    <path d="M4 14c0-5 3.6-9 8-9s8 4 8 9c0 2.2-1.8 4-4 4H8c-2.2 0-4-1.8-4-4z" />
    <path d="M7 6.5 5 3.5M17 6.5l2-3" />
    <circle cx="12" cy="12" r="2.6" />
    <circle cx="12" cy="12" r="0.9" fill="currentColor" stroke="none" />
    <path d="M8 18v2.5M12 18v2.5M16 18v2.5" />
  </Svg>
);

/* Dragon elements: one shape per element, each in its own flat colour. */

const InfernalIcon: React.FC<IconProps> = (p) => (
  <Svg {...p}>
    <path d="M12 21c-3.6 0-6-2.5-6-5.8 0-3.2 2.3-5 3.3-7.7.5 1.6 1.4 2.6 2.4 3C11.4 7.7 12.6 5 15 3c-.2 3 2.4 5 3 8.3.6 3.6-1.9 9.7-6 9.7z" />
    <path d="M12 21c-1.7 0-2.8-1.2-2.8-2.8 0-1.8 1.4-2.6 2-4.2 1.4 1.4 3.6 2.6 3.6 4.4 0 1.5-1.2 2.6-2.8 2.6z" />
  </Svg>
);

const OceanIcon: React.FC<IconProps> = (p) => (
  <Svg {...p}>
    <path d="M3 9c1.5-1.5 3-1.5 4.5 0s3 1.5 4.5 0 3-1.5 4.5 0 3 1.5 4.5 0" />
    <path d="M3 14c1.5-1.5 3-1.5 4.5 0s3 1.5 4.5 0 3-1.5 4.5 0 3 1.5 4.5 0" />
    <path d="M3 19c1.5-1.5 3-1.5 4.5 0s3 1.5 4.5 0 3-1.5 4.5 0 3 1.5 4.5 0" />
  </Svg>
);

const MountainIcon: React.FC<IconProps> = (p) => (
  <Svg {...p}>
    <path d="M2.5 19.5 9 8l4 7 2.5-4 6 8.5z" />
    <path d="M7.3 11 9 12.5l1.7-1.5" />
  </Svg>
);

const CloudIcon: React.FC<IconProps> = (p) => (
  <Svg {...p}>
    <path d="M7 15.5h10a3.5 3.5 0 0 0 .4-7A5 5 0 0 0 8 8.2a3.7 3.7 0 0 0-1 7.3z" />
    <path d="M4 19h9M15 19h2M7 22h7" />
  </Svg>
);

const HextechIcon: React.FC<IconProps> = (p) => (
  <Svg {...p}>
    <path d="M12 2.5 20.2 7.25v9.5L12 21.5 3.8 16.75v-9.5z" />
    <path d="M13 6.5 9.5 12.5h5L11 17.5" />
  </Svg>
);

const ChemtechIcon: React.FC<IconProps> = (p) => (
  <Svg {...p}>
    <path d="M9.5 3h5M10.5 3v5.5L5 18.5c-.7 1.3.2 2.5 1.6 2.5h10.8c1.4 0 2.3-1.2 1.6-2.5L13.5 8.5V3" />
    <path d="M7.5 15h9" />
    <circle cx="10.5" cy="18" r="0.9" fill="currentColor" stroke="none" />
    <circle cx="14" cy="17.5" r="0.7" fill="currentColor" stroke="none" />
  </Svg>
);

const ElderIcon: React.FC<IconProps> = (p) => (
  <Svg {...p}>
    <path d="M12 21c-4-2-7-5.5-7-10 2.5 1.2 4.3 1.2 5.5 0C11.2 8.5 11.6 7.6 12 6c.4 1.6.8 2.5 1.5 5 1.2 1.2 3 1.2 5.5 0 0 4.5-3 8-7 10z" />
    <path d="M12 1.5l.9 1.9 2 .3-1.5 1.4.4 2-1.8-1-1.8 1 .4-2-1.5-1.4 2-.3z" fill="currentColor" stroke="none" />
    <path d="M12 12v5" />
  </Svg>
);

const ELEMENTS: Record<string, { Icon: React.FC<IconProps>; colour: string }> = {
  Infernal: { Icon: InfernalIcon, colour: "text-[#f07a45]" },
  Ocean: { Icon: OceanIcon, colour: "text-[#55b4ea]" },
  Mountain: { Icon: MountainIcon, colour: "text-[#cfa76c]" },
  Cloud: { Icon: CloudIcon, colour: "text-[#b3dff0]" },
  Hextech: { Icon: HextechIcon, colour: "text-[#5fd6e8]" },
  Chemtech: { Icon: ChemtechIcon, colour: "text-[#95d455]" },
  Elder: { Icon: ElderIcon, colour: "text-[#b896f2]" },
};

/**
 * A dragon by element name (`Infernal`, `Ocean`, `Mountain`, `Cloud`,
 * `Hextech`, `Chemtech`, `Elder`, as in mapTerrain); anything else, e.g. an
 * unknown element, is the plain dragon in gold.
 */
export const ElementIcon: React.FC<IconProps & { element?: string | null; colourClass?: string }> = ({
  element,
  className,
  title,
  colourClass,
}) => {
  const known = element ? ELEMENTS[element] : undefined;
  if (!known) {
    return (
      <span className="arcane-gold inline-flex">
        <DragonIcon className={className} title={title ?? "Dragon"} />
      </span>
    );
  }
  const { Icon, colour } = known;
  return (
    <span className={`${colourClass ?? colour} inline-flex`}>
      <Icon className={className} title={title ?? element ?? undefined} />
    </span>
  );
};

/** Inhibitor: a crystal on a pedestal. */
export const InhibitorIcon: React.FC<IconProps> = (p) => (
  <Svg {...p}>
    <path d="M12 3 16 9 12 15 8 9z" />
    <path d="M12 3v12M8 9h8" />
    <path d="M6.5 18.5h11M8 21h8M9 15.5l-1 3M15 15.5l1 3" />
  </Svg>
);
