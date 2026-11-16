import React from "react";
import type { PlayerView } from "../../bindings/PlayerView";
import type { ItemView } from "../../bindings/ItemView";
import type { Cooldown } from "../../bindings/Cooldown";
import { itemImage, spellImage } from "../../hooks/useDataDragonVersion";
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

/** Summoner spells stacked, with the runes (main large, secondary small) beside them. */
export const SpellsAndKeystone: React.FC<{
  player: PlayerView;
  version: string;
  runeIcons: Record<number, string>;
  size?: "sm" | "md";
}> = ({ player, version, runeIcons, size = "sm" }) => {
  const spell = size === "sm" ? "w-[18px] h-[18px]" : "w-6 h-6";
  return (
    <div className="flex items-center gap-1">
      <div className="flex flex-col gap-0.5">
        {player.spells.map((s) => (
          <div key={s.key} className={`relative ${spell} rounded-sm arcane-frame overflow-hidden`}>
            <img src={spellImage(version, s.key)} alt={s.key} className="w-full h-full" />
            <CooldownVeil cooldown={s.cooldown} />
          </div>
        ))}
      </div>
      <Runes player={player} runeIcons={runeIcons} size={size} />
    </div>
  );
};

// Wards whose count is always shown: Control Ward (held), Stealth Ward trinket
// (charges, as reported in `count`; Oracle Lens / Farsight have none).
const WARD_ITEMS = [2055, 3340];

const ItemIcon: React.FC<{ item: ItemView | null; version: string; className: string; round?: boolean }> = ({
  item,
  version,
  className,
  round,
}) => (
  <div className={`relative w-6 h-6 shrink-0 ${className}`}>
    {item && (
      <img
        src={itemImage(version, item.id)}
        alt=""
        // Round slots clip the image only, so the count can sit over the edge.
        className={`w-full h-full ${round ? "rounded-full" : ""}`}
        // Items removed from Data Dragon: leave the slot empty rather than a broken image.
        onError={(e) => (e.currentTarget.style.visibility = "hidden")}
      />
    )}
    {item && <CooldownVeil cooldown={item.cooldown} />}
    {item && (item.count > 1 || WARD_ITEMS.includes(item.id)) && (
      // A plain number in the corner (stack size; for Control Wards, always shown).
      <span className="absolute -bottom-0.5 right-0 text-[11px] leading-none font-bold text-white tabular-nums [paint-order:stroke] [-webkit-text-stroke:2px_rgb(var(--overlay-bg-rgb))]">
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
export const Items: React.FC<{ player: PlayerView; side: Side; version: string }> = ({ player, side, version }) => {
  const showQuest = player.quest_item !== null || QUEST_POCKET_ROLES.includes(player.position);
  const pockets = [
    // Space is kept even when hidden, so the inventory columns line up across rows.
    <ItemIcon
      key="quest"
      item={player.quest_item}
      version={version}
      className={showQuest ? "overlay-bg-well ring-1 ring-[#d9bd82]/70" : "invisible"}
    />,
    <ItemIcon key="trinket" item={player.trinket} version={version} className="overlay-bg-well rounded-full" round />,
  ];
  const inventory = (
    <div className="flex gap-0.5">
      {player.items.map((item, slot) => (
        <ItemIcon key={slot} item={item} version={version} className="overlay-bg-well ring-1 ring-[#d9bd82]/15" />
      ))}
    </div>
  );
  return side === "blue" ? (
    <div className="flex items-center gap-1.5">
      {[...pockets].reverse()}
      {inventory}
    </div>
  ) : (
    <div className="flex items-center gap-1.5">
      {inventory}
      {pockets}
    </div>
  );
};

/** Gold as "12.3k". */
export const formatGold = (gold: number) => `${(gold / 1000).toFixed(1)}k`;
