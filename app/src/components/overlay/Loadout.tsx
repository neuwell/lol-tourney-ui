import React from "react";
import type { PlayerView } from "../../bindings/PlayerView";
import type { ItemView } from "../../bindings/ItemView";
import type { Cooldown } from "../../bindings/Cooldown";
import { itemImage } from "../../hooks/useDataDragonVersion";
import type { Side } from "./theme";

/** Main rune (keystone) large, with the secondary rune tree small on its lower-right corner. */
export const Runes: React.FC<{ player: PlayerView; runeIcons: Record<number, string>; size?: "sm" | "md" }> = ({
  player,
  runeIcons,
  size = "sm",
}) => {
  const main = player.keystone !== null ? runeIcons[player.keystone] : undefined;
  const sub = player.secondary_tree !== null ? runeIcons[player.secondary_tree] : undefined;
  if (!main && !sub) return null;
  const box = size === "sm" ? "w-7 h-7" : "w-10 h-10";
  const subBox = size === "sm" ? "w-3.5 h-3.5" : "w-5 h-5";
  return (
    <div className={`relative shrink-0 ${box}`}>
      {main && (
        <img src={main} alt={player.keystone_name} className="w-full h-full rounded-full overlay-bg-solid p-0.5 ring-1 ring-[#d9bd82]/40" />
      )}
      {sub && (
        <img
          src={sub}
          alt=""
          className={`absolute -bottom-0.5 -right-0.5 ${subBox} rounded-full overlay-bg-full p-px ring-1 ring-[#d9bd82]/40`}
        />
      )}
    </div>
  );
};

/**
 * Greys the icon out from the bottom, as tall as the share of the cooldown
 * still to run (100% right after use, shrinking to nothing when ready).
 */
export const CooldownVeil: React.FC<{ cooldown: Cooldown | null }> = ({ cooldown }) => {
  if (!cooldown) return null;
  const left = Math.min(1, Math.max(0, cooldown.remaining / cooldown.total));
  return <div className="cooldown-veil" style={{ height: `${left * 100}%` }} />;
};

// Item slot sizes: "sm" (24px) in the detail card, "md" (30px) in the stats table.
const ITEM_BOX = { sm: "w-6 h-6", md: "w-[30px] h-[30px]" } as const;
// Space between the inventory and the pockets (tighter in the stats table, where every pixel counts).
const POCKET_GAP = { sm: "gap-1.5", md: "gap-1" } as const;
type ItemSize = keyof typeof ITEM_BOX;

const ItemIcon: React.FC<{ item: ItemView | null; version: string; className: string; round?: boolean; size: ItemSize }> = ({
  item,
  version,
  className,
  round,
  size,
}) => (
  <div className={`relative ${ITEM_BOX[size]} shrink-0 ${className}`}>
    {item && (
      <img
        src={itemImage(version, item.id)}
        alt=""
        // Round slots clip the image only, so the count can sit over the edge.
        className={`w-full h-full ${round ? "rounded-full" : ""}`}
      />
    )}
    {item && <CooldownVeil cooldown={item.cooldown} />}
    {item?.consumable && (
      // How many of a consumable are held (potions, Control Wards), shown at 1
      // too so 1 of 2 reads at a glance. Trinkets have none: the game reports
      // a Stealth Ward as 1 whatever its charges.
      <span className="absolute -bottom-0.5 right-0 text-[11px] leading-none font-bold text-white arcane-num [paint-order:stroke] [-webkit-text-stroke:2px_rgb(var(--overlay-bg-rgb))]">
        {item.count}
      </span>
    )}
  </div>
);

// Roles whose 2026 role quest reward lives in the Role Quest slot (Bot: boots,
// Support: Control Wards); the pocket is shown for them even while empty.
const QUEST_POCKET_ROLES = ["BOTTOM", "UTILITY"];

/**
 * Inventory slots 0-5 left to right, then the special pockets on the outer
 * edge: the Role Quest slot, and outermost the trinket (only one can be held).
 */
/**
 * A player's items: the six inventory slots, then the Role Quest pocket and
 * the trinket on the outer side. `inward` (the stats table) fills the slots
 * from the middle of the screen outward, so blue's start on the right.
 */
export const Items: React.FC<{ player: PlayerView; side: Side; version: string; size?: ItemSize; inward?: boolean }> = ({
  player,
  side,
  version,
  size = "sm",
  inward = false,
}) => {
  const showQuest = player.quest_item !== null || QUEST_POCKET_ROLES.includes(player.position);
  const pockets = [
    // Space is kept even when hidden, so the inventory columns line up across rows.
    <ItemIcon
      key="quest"
      item={player.quest_item}
      version={version}
      size={size}
      className={showQuest ? "overlay-bg-well ring-1 ring-[#d9bd82]/70" : "invisible"}
    />,
    // Drawn at 70%, as it drew the eye away from the items; its space stays, so the columns do too.
    <ItemIcon key="trinket" item={player.trinket} version={version} size={size} className="overlay-bg-well rounded-full scale-[0.7]" round />,
  ];
  const inventory = (
    <div className={`flex gap-0.5 ${inward && side === "blue" ? "flex-row-reverse" : ""}`}>
      {player.items.map((item, slot) => (
        <ItemIcon key={slot} item={item} version={version} size={size} className="overlay-bg-well ring-1 ring-[#d9bd82]/15" />
      ))}
    </div>
  );
  return side === "blue" ? (
    <div className={`flex items-center ${POCKET_GAP[size]}`}>
      {[...pockets].reverse()}
      {inventory}
    </div>
  ) : (
    <div className={`flex items-center ${POCKET_GAP[size]}`}>
      {inventory}
      {pockets}
    </div>
  );
};

/** Kills/deaths/assists, the slashes thin so the numbers stand out. */
export const Kda: React.FC<{ player: PlayerView }> = ({ player }) => {
  const slash = <span className="font-light">/</span>;
  return (
    <>
      {player.kills}
      {slash}
      {player.deaths}
      {slash}
      {player.assists}
    </>
  );
};

/** Gold as "12.3k". */
export const formatGold = (gold: number) => `${(gold / 1000).toFixed(1)}k`;
