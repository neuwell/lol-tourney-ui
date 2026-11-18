import React from "react";

/*
 * Flat icons for the overlay, drawn for this project (Data Dragon has no
 * objective/stat icons). 24x24 in the current text colour so they follow the
 * theme: line icons with 1.75px round strokes, except the epic monsters,
 * which are filled silhouettes like the in-game ones.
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

/*
 * Epic monsters (drakes, voidgrubs, Rift Herald, Baron): filled silhouettes
 * after the 2026 in-game minimap/scoreboard icons. The dark lines and marks
 * of the originals are cut out of the silhouette with a mask, so they show
 * whatever is behind the icon.
 */

/** A filled silhouette (`shape`) with `cut` strokes (or black-filled shapes) punched out of it. */
const Cutout: React.FC<IconProps & { name: string; shape: string; cut: React.ReactNode }> = ({ name, shape, cut, ...p }) => {
  // The name keeps ids apart even across separate React roots.
  const id = `${name}-cut${React.useId().replace(/:/g, "")}`;
  return (
    <Svg {...p}>
      <mask id={id} maskUnits="userSpaceOnUse" x="0" y="0" width="24" height="24">
        <rect width="24" height="24" fill="white" />
        <g stroke="black" strokeWidth={1.5} fill="none">
          {cut}
        </g>
      </mask>
      <path d={shape} fill="currentColor" stroke="none" mask={`url(#${id})`} />
    </Svg>
  );
};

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

/** Voidgrub: a lumpy round shell with a diamond-and-legs mark. */
export const GrubIcon: React.FC<IconProps> = (p) => (
  <Cutout
    {...p}
    name="grub"
    shape="M12 3.6c1.5 1 3 1.4 4.8 1.6 2.2.4 3.6 2.2 3.6 4.4 0 1.2-.4 2-1 2.6l1.2.8-1.6.6c-.4 3.8-3.4 6.4-7 6.4s-6.6-2.6-7-6.4l-1.6-.6 1.2-.8c-.6-.6-1-1.4-1-2.6 0-2.2 1.4-4 3.6-4.4 1.8-.2 3.3-.6 4.8-1.6z"
    cut={<path d="M12 6.8l2 2.2-1.2 1 3 3.4-1.8 2-2-2.2-2 2.2-1.8-2 3-3.4-1.2-1z" fill="black" stroke="none" />}
  />
);

/** Baron: a head with horns curling outwards, two legs and four dots. */
export const BaronIcon: React.FC<IconProps> = (p) => (
  <Cutout
    {...p}
    name="baron"
    shape="M12 7.4C10.4 7.4 9.4 6.4 8.8 5.2 8.2 4 7 3.2 5 3.4c1.2.8 1.6 2 1.2 3.4-1.4.6-2 2.4-1.8 4.2.2 2 1.6 3.6 1.6 5.8 0 1.2-.2 2.4-.6 3.6l4-1.2 2.6-2.8 2.6 2.8 4 1.2c-.4-1.2-.6-2.4-.6-3.6 0-2.2 1.4-3.8 1.6-5.8.2-1.8-.4-3.6-1.8-4.2-.4-1.4 0-2.6 1.2-3.4-2-.2-3.2.6-3.8 1.8-.6 1.2-1.6 2.2-3.2 2.2z"
    cut={
      <g fill="black" stroke="none">
        <circle cx="12" cy="11" r="1.5" />
        <circle cx="9" cy="12.8" r="1" />
        <circle cx="15" cy="12.8" r="1" />
        <circle cx="12" cy="14.4" r="1.1" />
      </g>
    }
  />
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

/** Dragon (element unknown): a spiky head with horns to the sides and slanted eyes. */
export const DragonIcon: React.FC<IconProps> = (p) => (
  <Cutout
    {...p}
    name="dragon"
    shape="M12 21.4 9.4 18 7.8 14 3.4 11.4l4-1-1.2-3.6 3 1.2.6-3.4 1.4 2L12 2.6l.8 4 1.4-2 .6 3.4 3-1.2-1.2 3.6 4 1-4.4 2.6-1.6 4z"
    cut={
      <>
        <path d="M9.2 11.6 11.3 12.8 10.7 14.2z" fill="black" stroke="none" />
        <path d="M14.8 11.6 12.7 12.8 13.3 14.2z" fill="black" stroke="none" />
      </>
    }
  />
);

/** Rift Herald: a round body with two horns, one big eye and a claw on each side. */
export const HeraldIcon: React.FC<IconProps> = (p) => (
  <Cutout
    {...p}
    name="herald"
    shape="M12 7.4c-1.6 0-3-.8-4-2.8L7 3.4c-.6 1.6-.8 3.2-.2 5.4a6.1 6.1 0 1 0 10.4 0c.6-2.2.4-3.8-.2-5.4l-1 1.2c-1 2-2.4 2.8-4 2.8zM4.8 14.6 3 18.6l3.6-1.4zm14.4 0 1.8 4-3.6-1.4z"
    cut={
      <>
        <circle cx="12" cy="13" r="2.6" strokeWidth={1.4} />
        <path d="M12 10.8l.9 2.2-.9 2.2-.9-2.2z" fill="black" stroke="none" />
      </>
    }
  />
);

/* Dragon elements: the in-game crest of each element, each in its own flat colour. */

/** Infernal: a flame with a spiral in it. */
const InfernalIcon: React.FC<IconProps> = (p) => (
  <Cutout
    {...p}
    name="infernal"
    shape="M12 21.6c-4.1 0-7-2.9-7-6.8 0-3 1.5-5.2 2.6-7.4.4 1.4 1 2.2 1.8 2.6.2-3.2 2.2-5.8 5.2-7.6-.6 2.4 0 4.2 1.4 6 .3.8.6 1.6.8 2.4.8-.6 1.4-1.4 1.8-2.4.8 2 1 4.2.6 6.4-.6 4-3.4 6.8-7.2 6.8z"
    cut={<path d="M12.8 15.3a.9.9 0 1 1-1.1-1.3 2.2 2.2 0 0 1 3.1 1.7 3.1 3.1 0 0 1-3.1 3.3 3.4 3.4 0 0 1-3.4-3.4c0-1.4.6-2.4 1.4-3.2" />}
  />
);

/** Ocean: a round wave curling in on itself, with a tail at the lower right. */
const OceanIcon: React.FC<IconProps> = (p) => (
  <Cutout
    {...p}
    name="ocean"
    shape="M12 3.8a8.2 8.2 0 1 1 0 16.4 8.2 8.2 0 0 1 0-16.4z"
    cut={
      <>
        <path d="M14.4 5.2c-3 1.2-4.6 4.2-3.6 6.8.8 2 3.2 2.4 4.4 1 .8-1 .5-2.4-.6-2.8" />
        <path d="M20.6 13.4c-1 1.8-2.8 2.9-4.8 3" />
      </>
    }
  />
);

/** Mountain: a rock split into three by a V. */
const MountainIcon: React.FC<IconProps> = (p) => (
  <Cutout
    {...p}
    name="mountain"
    shape="M12 2.4l2.6 2 1 3.1 3.4 1.5 1.5 3.6-3.4 6.8-5.1 2.2-5.1-2.2-3.4-6.8L5 9l3.4-1.5 1-3.1z"
    cut={<path d="M8.4 7.4 12 21.6l3.6-14.2" />}
  />
);

/** Cloud: wind streaks sweeping up to the right, like layered flames. */
const CloudIcon: React.FC<IconProps> = (p) => (
  <Cutout
    {...p}
    name="cloud"
    shape="M4.8 20.4c-1.2-4.8.6-9.4 4.4-12.4-.8-2-.6-3.8.8-5.6.6 2.4 2 3.8 4 4.4 1-1 2-1.4 3.4-1.4-.8 1.4-.8 3-.2 4.6 1 1.6 1.4 3.4 1 5.2-1 3.4-3.8 5.2-7.2 5.2z"
    cut={
      <>
        <path d="M6.8 18.6c1.6-4 5.2-6.2 10.4-6.4" />
        <path d="M9.2 13.6c1.4-3 3.8-5.2 7.2-6" />
      </>
    }
  />
);

/** Hextech: a diamond holding a small diamond over a chevron. */
const HextechIcon: React.FC<IconProps> = (p) => (
  <Cutout
    {...p}
    name="hextech"
    shape="M12 2.2l9.6 9.6L12 21.4 2.4 11.8z"
    cut={
      <>
        <path d="M12 6.6l1.8 1.8L12 10.2l-1.8-1.8z" fill="black" stroke="none" />
        <path d="M7.6 11.6 12 16l4.4-4.4" strokeWidth={2} />
      </>
    }
  />
);

/** Chemtech: a curled sprout over two leaves. */
const ChemtechIcon: React.FC<IconProps> = (p) => (
  <Cutout
    {...p}
    name="chemtech"
    shape="M12.4 2.8c3.4 0 5.6 2.4 5 5.6-.5 2.4-2.6 3.8-4.4 3.9V15c1.4-1.8 4.2-2.6 7.4-1.4-2.4.6-4.6 2.6-6.2 7.6h-4.4C8.2 16.2 6 14.2 3.6 13.6c3.2-1.2 6-.4 7.4 1.4v-2.8c-1.6-.4-3-1.6-3.3-3.4L5.6 7.6l2.4-.4c.8-2.6 2.4-4.4 4.4-4.4z"
    cut={<path d="M12.6 8.2a.8.8 0 1 1 .9-1.1 1.9 1.9 0 0 1-.8 2.9 2.4 2.4 0 0 1-2.9-1.6" />}
  />
);

/** Elder: a long horned face. */
const ElderIcon: React.FC<IconProps> = (p) => (
  <Cutout
    {...p}
    name="elder"
    shape="M12 21.6c-2-1-3.5-3-4.2-5.5-1.3-.5-2-2-1.8-4 .3-2.5 1.2-5 2.5-6.5-.3-1-.5-2-.2-3 1.3 1 2 2.5 2.1 4.5l.6.6h2l.6-.6c.1-2 .8-3.5 2.1-4.5.3 1 .1 2-.2 3 1.3 1.5 2.2 4 2.5 6.5.2 2-.5 3.5-1.8 4-.7 2.5-2.2 4.5-4.2 5.5z"
    cut={
      <>
        <path d="M8.8 12.2 11.2 13.4 10.6 14.8z" fill="black" stroke="none" />
        <path d="M15.2 12.2 12.8 13.4 13.4 14.8z" fill="black" stroke="none" />
        <path d="M10.4 7.6 9.8 10M13.6 7.6l.6 2.4" strokeWidth={1} />
      </>
    }
  />
);

const ELEMENTS: Record<string, { Icon: React.FC<IconProps>; colour: string }> = {
  Infernal: { Icon: InfernalIcon, colour: "text-[#f07a45]" },
  Ocean: { Icon: OceanIcon, colour: "text-[#6fd3c4]" },
  Mountain: { Icon: MountainIcon, colour: "text-[#c7a184]" },
  Cloud: { Icon: CloudIcon, colour: "text-[#a9d6f7]" },
  Hextech: { Icon: HextechIcon, colour: "text-[#56b4dc]" },
  Chemtech: { Icon: ChemtechIcon, colour: "text-[#95d455]" },
  Elder: { Icon: ElderIcon, colour: "text-[#bba8ee]" },
};

/** The element's colour as a hex code (`#rrggbb`), or `undefined` for an unknown element. */
export const elementHex = (element?: string | null) =>
  element ? ELEMENTS[element]?.colour.match(/#[0-9a-f]{6}/i)?.[0] : undefined;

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
