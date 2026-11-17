import { useEffect, useState } from "react";

const CDN = "https://ddragon.leagueoflegends.com/cdn";

// Used until versions.json answers (or if it can't be reached).
const FALLBACK_VERSION = "16.22.1";

/** Latest Data Dragon version, for versioned images (champion squares, items, spells). */
export const useDataDragonVersion = () => {
  const [version, setVersion] = useState(FALLBACK_VERSION);
  useEffect(() => {
    fetch("https://ddragon.leagueoflegends.com/api/versions.json")
      .then((res) => res.json())
      .then((versions: string[]) => versions[0] && setVersion(versions[0]))
      .catch(() => {});
  }, []);
  return version;
};

type RuneTree = { id: number; icon: string; slots: { runes: { id: number; icon: string }[] }[] };

/** Rune / rune tree ID -> icon URL, from runesReforged.json. */
export const useRuneIcons = (version: string) => {
  const [icons, setIcons] = useState<Record<number, string>>({});
  useEffect(() => {
    fetch(`${CDN}/${version}/data/en_US/runesReforged.json`)
      .then((res) => res.json())
      .then((trees: RuneTree[]) => {
        const map: Record<number, string> = {};
        for (const tree of trees) {
          map[tree.id] = `${CDN}/img/${tree.icon}`;
          for (const slot of tree.slots) for (const rune of slot.runes) map[rune.id] = `${CDN}/img/${rune.icon}`;
        }
        setIcons(map);
      })
      .catch(() => {});
  }, [version]);
  return icons;
};

/**
 * Item ID -> total gold cost (`gold.total` in item.json, recipe included).
 * Empty until it loads. The game client's own `price` is only the last
 * recipe step (Black Cleaver 225 rather than 3000), so it isn't used.
 */
export const useItemCosts = (version: string) => {
  const [costs, setCosts] = useState<Record<number, number>>({});
  useEffect(() => {
    fetch(`${CDN}/${version}/data/en_US/item.json`)
      .then((res) => res.json())
      .then((json: { data: Record<string, { gold: { total: number } }> }) => {
        const map: Record<number, number> = {};
        for (const [id, item] of Object.entries(json.data)) map[Number(id)] = item.gold.total;
        setCosts(map);
      })
      .catch(() => {});
  }, [version]);
  return costs;
};

/** Total value of the items a player holds (stacks counted), or null until the costs have loaded. */
export const itemGold = (
  player: { items: ({ id: number; count: number } | null)[]; trinket: { id: number; count: number } | null; quest_item: { id: number; count: number } | null },
  costs: Record<number, number>,
): number | null => {
  if (Object.keys(costs).length === 0) return null;
  const held = [...player.items, player.trinket, player.quest_item];
  return held.reduce((sum, item) => sum + (item ? (costs[item.id] ?? 0) * item.count : 0), 0);
};

type GoldSource = Parameters<typeof itemGold>[0] & { total_gold: number | null };

/**
 * A player's gold: the total read from the spectator scoreboard (or the mock's
 * demo data) when there is one, otherwise the value of the items held. Null
 * until either is known.
 */
export const playerGold = (player: GoldSource, costs: Record<number, number>): number | null =>
  player.total_gold ?? itemGold(player, costs);

/**
 * Two players' gold to compare (a lane): both totals when both were read,
 * otherwise both item values, never one of each. Null until the item costs
 * have loaded.
 */
export const laneGolds = (a: GoldSource, b: GoldSource, costs: Record<number, number>): [number, number] | null => {
  if (a.total_gold !== null && b.total_gold !== null) return [a.total_gold, b.total_gold];
  const [ia, ib] = [itemGold(a, costs), itemGold(b, costs)];
  return ia === null || ib === null ? null : [ia, ib];
};

/**
 * A team's gold when the scoreboard's team total isn't known: the players'
 * total gold if every one of them has been read, otherwise (some or none
 * read) the value of the items they hold, so the two teams are always
 * compared like for like. Null until the item costs have loaded.
 */
export const teamGold = (team: GoldSource[], costs: Record<number, number>): number | null => {
  if (team.length === 0) return null;
  const totals = team.map((p) => p.total_gold);
  if (totals.every((t) => t !== null)) return totals.reduce<number>((sum, t) => sum + (t ?? 0), 0);
  const items = team.map((p) => itemGold(p, costs));
  return items.some((g) => g === null) ? null : items.reduce<number>((sum, g) => sum + (g ?? 0), 0);
};

export const championImage = (version: string, key: string) => `${CDN}/${version}/img/champion/${key}.png`;
export const itemImage = (version: string, id: number) => `${CDN}/${version}/img/item/${id}.png`;
export const spellImage = (version: string, key: string) => `${CDN}/${version}/img/spell/${key}.png`;
/** Portrait art of the skin (308x560). */
export const loadingArt = (key: string, skin: number) => `${CDN}/img/champion/loading/${key}_${skin}.jpg`;
/** Wide splash art of the skin (1215x717). */
export const splashArt = (key: string, skin: number) => `${CDN}/img/champion/splash/${key}_${skin}.jpg`;

/** Falls back to the default skin when Data Dragon has no art for this skin number. */
export const fallbackToDefaultSkin = (e: React.SyntheticEvent<HTMLImageElement>) => {
  const img = e.currentTarget;
  const fallback = img.src.replace(/_\d+\.jpg$/, "_0.jpg");
  if (img.src !== fallback) img.src = fallback;
};
