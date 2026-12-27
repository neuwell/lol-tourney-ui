import React from "react";
import type { ViewState } from "../../bindings/ViewState";
import type { TeamScore } from "../../bindings/TeamScore";
import { formatTime } from "../../lib/time";
import { PANEL, SIDE, type Side } from "./theme";
import { ElementIcon, elementHex, GoldIcon, GrubIcon, InhibitorIcon, TowerIcon } from "./icons";
import type { TeamBase } from "../../bindings/TeamBase";
import type { Structure } from "../../bindings/Structure";
import SlideDown from "./SlideDown";
import Clock from "./Clock";
import SeriesWins from "./SeriesWins";
import type { Series } from "../../bindings/Series";
import { teamGold, useDataDragonVersion, useItemCosts } from "../../hooks/useDataDragonVersion";

const Stat: React.FC<{ icon: React.ReactNode; value: React.ReactNode; large?: boolean }> = ({ icon, value, large }) => (
  <div className="flex items-center gap-1.5">
    <span className="arcane-gold">{icon}</span>
    <span className={`arcane-num font-bold ${large ? "text-2xl" : "text-lg"}`}>{value}</span>
  </div>
);

// The three dragons before the soul, all one size (px); only the soul slot,
// the fourth, is larger.
const DRAGON_SLOTS = [22, 22, 22];
const SOUL_SLOT = 28;
// An empty slot: a plain disc a shade lighter than the bar.
const SLOT_BG = "bg-white/10";

/** An element's icon at `px` pixels. */
const SizedElement: React.FC<{ element?: string | null; px: number }> = ({ element, px }) => (
  <span className="inline-flex" style={{ width: px, height: px }}>
    <ElementIcon element={element} className="w-full h-full" />
  </span>
);

/**
 * The soul slot, the fourth. Empty, a plain disc (no faint element in it:
 * a greyed dragon reads as one that was taken). While the team is one dragon
 * from the soul and the dragon is up (LIVE), it pulses in the rift's element
 * colour. Taken, an opaque disc
 * in the element's colour, ringed in the element's colour and gold, so it
 * reads clearly over whatever the game shows behind the bar. The rings are
 * drawn inside the disc, so it stays within the bar.
 */
const SoulSlot: React.FC<{ element: string | null; taken: boolean; atSoulPoint: boolean; riftElement: string | null }> = ({
  element,
  taken,
  atSoulPoint,
  riftElement,
}) => {
  const size = { width: SOUL_SLOT, height: SOUL_SLOT };
  if (!taken) {
    const hex = elementHex(riftElement) ?? "#d9bd82";
    return (
      <span className={`relative rounded-full shrink-0 ${SLOT_BG}`} style={size}>
        {atSoulPoint && (
          <span
            title="Soul point"
            className="soul-point absolute inset-0 rounded-full"
            style={{ background: `${hex}40`, boxShadow: `inset 0 0 0 2px ${hex}` }}
          />
        )}
      </span>
    );
  }
  const hex = elementHex(element) ?? "#d9bd82";
  return (
    <span title="Dragon Soul" className="relative flex items-center justify-center rounded-full shrink-0 bg-[#15161b]" style={size}>
      <span className="absolute inset-0 rounded-full" style={{ background: `${hex}40` }} />
      <span
        className="absolute inset-0 rounded-full"
        style={{ boxShadow: `inset 0 0 0 1.5px #d9bd82, inset 0 0 0 3px #15161b, inset 0 0 0 4.5px ${hex}` }}
      />
      <span className="relative inline-flex">
        <SizedElement element={element} px={16} />
      </span>
    </span>
  );
};

/** The four dragon slots, filling from the centre outwards: three dragons, then the soul. */
const DragonSlots: React.FC<{
  dragons: string[];
  side: Side;
  riftElement: string | null;
  hasSoul: boolean;
  soulOpen: boolean;
  drakeLive: boolean;
}> = ({ dragons, side, riftElement, hasSoul, soulOpen, drakeLive }) => {
  // The fourth elemental dragon secures the soul, of its own element.
  const taken = hasSoul || dragons.length >= 4;
  // One dragon away from the soul, while no one has it yet and that dragon is up.
  const atSoulPoint = !taken && soulOpen && drakeLive && dragons.length === 3;
  return (
    // The first dragon is next to the centre (mirrored for blue, whose centre is on the right).
    <div className={`flex items-center gap-1.5 ${side === "blue" ? "flex-row-reverse" : ""}`}>
      {DRAGON_SLOTS.map((px, i) => (
        <span
          key={i}
          className={`flex items-center justify-center rounded-full shrink-0 ${SLOT_BG}`}
          style={{ width: px, height: px }}
        >
          {/* Unknown elements (entered by hand before the rift transformed) get the plain dragon. */}
          {dragons[i] !== undefined && <SizedElement element={dragons[i]} px={Math.round(px * 0.64)} />}
        </span>
      ))}
      <SoulSlot element={dragons[3] ?? riftElement} taken={taken} atSoulPoint={atSoulPoint} riftElement={riftElement} />
    </div>
  );
};

/**
 * One team's half, mirrored for red so both read outward-in. Top row: name
 * at the outer edge, towers and gold towards the centre; bottom row:
 * voidgrubs at the outer edge, the dragon slots under the gold. Icons stay
 * on the left of their values on both sides.
 */
const TeamHalf: React.FC<{
  side: Side;
  name: string;
  score?: TeamScore;
  hasSoul: boolean;
  /** Whether no team has the soul yet. */
  soulOpen: boolean;
  /** Whether the next dragon is up (its timer reads LIVE). */
  drakeLive: boolean;
  riftElement: string | null;
  fallbackGold: number | null;
  series?: Series;
}> = ({ side, name, score, hasSoul, soulOpen, drakeLive, riftElement, fallbackGold, series }) => {
  // A TeamScore field is null until something provides it (gold: the
  // scoreboard OCR, or else the players' item values; voidgrubs: the
  // announcement OCR); it starts from 0 like a fresh game.
  const gold = (score?.gold ?? fallbackGold ?? 0) / 1000;
  // Elders aren't listed here (their buff shows in the drake timer's area).
  const dragons = (score?.dragons ?? []).filter((kind) => kind !== "Elder");
  // Outer edge on the left for blue, on the right for red.
  const row = `flex items-center justify-between ${side === "blue" ? "" : "flex-row-reverse"}`;
  return (
    <div className="relative flex-1 h-[76px] flex flex-col justify-center gap-1 text-white">
      {/* The games won, down the outer edge: the rows have no width to spare. */}
      <div className={`absolute inset-y-0 flex items-center ${side === "blue" ? "-left-3.5" : "-right-3.5"}`}>
        <SeriesWins series={series} side={side} vertical className="w-[7px] h-[15px]" />
      </div>
      <div className={`${row} h-10`}>
        <span className={`arcane-title text-xl font-black uppercase ${SIDE[side].text}`}>{name}</span>
        {/* Gold is the most important, so larger and next to the kills. */}
        <div className={`flex items-center gap-5 ${side === "blue" ? "" : "flex-row-reverse"}`}>
          <Stat icon={<TowerIcon title="Towers" />} value={score?.towers ?? 0} />
          <Stat icon={<GoldIcon title="Gold" className="w-6 h-6" />} value={<>{gold.toFixed(1)}<span className="text-[0.75em]">k</span></>} large />
        </div>
      </div>
      <div className={`${row} h-7`}>
        <div className="[&_span.arcane-num]:text-base">
          <Stat icon={<GrubIcon title="Voidgrubs" className="w-4 h-4" />} value={score?.grubs ?? 0} />
        </div>
        <DragonSlots dragons={dragons} side={side} riftElement={riftElement} hasSoul={hasSoul} soulOpen={soulOpen} drakeLive={drakeLive} />
      </div>
    </div>
  );
};

/** One inhibitor or nexus turret: gold while standing, greyed out with a respawn countdown while down. */
const StructureCell: React.FC<{ s: Structure; now: number; icon: React.ReactNode; side: Side }> = ({
  s,
  now,
  icon,
  side,
}) => (
  <div className="flex flex-col items-center w-7">
    {/* Standing: the team's colour; down: grey with the respawn countdown. */}
    <span className={s.destroyed ? "text-[#ffffff40]" : SIDE[side].text}>{icon}</span>
    <Clock
      text={s.destroyed && s.respawn_time !== null ? formatTime(s.respawn_time - now) : ""}
      className="arcane-num text-[11px] leading-tight text-[#ffffffd9] h-3.5"
    />
  </div>
);

/** A team's inhibitors (top, mid, bot) and nexus turrets, shown while any of its inhibitors is down. */
const BasePanel: React.FC<{ base: TeamBase; now: number; side: Side }> = ({ base, now, side }) => {
  const inhibitors = base.inhibitors.map((s, i) => (
    <StructureCell key={`i${i}`} s={s} now={now} side={side} icon={<InhibitorIcon title={["Top", "Mid", "Bot"][i]} />} />
  ));
  const nexus = base.nexus_turrets.map((s, i) => (
    <StructureCell key={`n${i}`} s={s} now={now} side={side} icon={<TowerIcon title="Nexus turret" />} />
  ));
  // Inhibitors next to the bar, nexus turrets on the outside (mirrored for blue).
  return (
    <div
      className={`${PANEL} overlay-bg-bar relative rounded-b-md h-12 flex items-center gap-0.5 ${
        side === "blue" ? "flex-row-reverse px-1.5" : "px-1.5"
      }`}
    >
      {inhibitors}
      <div className="arcane-rule-v self-stretch my-2 mx-0.5" />
      {nexus}
    </div>
  );
};

/** Top-centre bar: team names, objectives, kills and the game clock. */
const Scoreboard: React.FC<{ state?: ViewState }> = ({ state }) => {
  const game = state?.game;
  const blue = game?.scoreboard.blue;
  const red = game?.scoreboard.red;
  const soulOwner = game?.next_drake.soul_owner ?? null;
  const soulElement = game?.next_drake.soul ?? null;
  // The next dragon is up: the same test as the drake timer's "LIVE".
  const drakeLive = Math.floor((game?.next_drake.respawn_time ?? 300) - (game?.game_time ?? 0)) <= 0;
  // Team gold when the scoreboard couldn't be read: the players' gold as the stats table shows it.
  const itemCosts = useItemCosts(useDataDragonVersion());
  const fallbackGold = (side: Side) => teamGold(game?.roster[side] ?? [], itemCosts);

  return (
    // Centred by left/right 0 and auto margins rather than a translate: OBS's
    // built-in browser can be an older Chromium that ignores Tailwind 4's
    // `translate` property, which left the bar shifted right.
    <div className="absolute top-0 left-0 right-0 mx-auto w-[920px]">
      <div className={`relative flex items-stretch ${PANEL} overlay-bg-bar rounded-b-lg overflow-hidden`}>
        {/* Side colour bars that fade out top and bottom. */}
        <div className={`absolute left-0 inset-y-2 w-1 rounded-full ${SIDE.blue.accent}`} />
        <div className={`absolute right-0 inset-y-2 w-1 rounded-full ${SIDE.red.accent}`} />

        <div className="flex-1 pl-6 pr-4">
          <TeamHalf side="blue" name={state?.teams.blue ?? "Blue"} score={blue} hasSoul={soulOwner === "blue"} soulOpen={soulOwner === null} drakeLive={drakeLive} riftElement={soulElement} fallbackGold={fallbackGold("blue")} series={state?.series} />
        </div>

        <div className="arcane-rule-v my-2" />
        <div className="w-44 flex flex-col items-center justify-center py-1">
          {/* Two equal columns either side of the star, so it stays dead centre
              whatever the digits (9 vs 12 shifts nothing). */}
          <div className="w-full grid grid-cols-[1fr_auto_1fr] items-center gap-3">
            <span className="arcane-num text-4xl font-black text-[#cfe4ff] text-right">{blue?.kills ?? 0}</span>
            <span className="arcane-star text-sm">✦</span>
            <span className="arcane-num text-4xl font-black text-[#ffd3da] text-left">{red?.kills ?? 0}</span>
          </div>
          <Clock text={formatTime(game?.game_time ?? 0)} className="arcane-num arcane-gold text-lg font-bold leading-tight" />
        </div>
        <div className="arcane-rule-v my-2" />

        <div className="flex-1 pl-4 pr-6">
          <TeamHalf side="red" name={state?.teams.red ?? "Red"} score={red} hasSoul={soulOwner === "red"} soulOpen={soulOwner === null} drakeLive={drakeLive} riftElement={soulElement} fallbackGold={fallbackGold("red")} series={state?.series} />
        </div>
      </div>

      {/* Outside the bar on each team's side: its base, while one of its inhibitors is down. */}
      {(["blue", "red"] as const).map((side) => {
        const base = game?.bases?.[side];
        const showBase = Boolean(base?.inhibitors.some((s) => s.destroyed));
        // Drops in from the top when it appears and slides back up when it goes.
        return (
          <div
            key={side}
            className={`absolute top-0 w-max flex items-start gap-2 ${
              side === "blue" ? "right-full mr-2 flex-row-reverse" : "left-full ml-2"
            }`}
          >
            <SlideDown show={showBase}>
              {base && <BasePanel base={base} now={game?.game_time ?? 0} side={side} />}
            </SlideDown>
          </div>
        );
      })}
    </div>
  );
};

export default Scoreboard;
