import { useEffect, useState } from "react";

const CDN = "https://ddragon.leagueoflegends.com/cdn";
// Images come through the app's server, which keeps them on disk (src-tauri/src/images.rs).
const IMAGES = "/ddragon";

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
          map[tree.id] = `${IMAGES}/img/${tree.icon}`;
          for (const slot of tree.slots) for (const rune of slot.runes) map[rune.id] = `${IMAGES}/img/${rune.icon}`;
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

/** A team's gold: its players' gold summed, or null until all of them are known. */
export const teamGold = (team: GoldSource[], costs: Record<number, number>): number | null => {
  if (team.length === 0) return null;
  const golds = team.map((p) => playerGold(p, costs));
  return golds.some((g) => g === null) ? null : golds.reduce<number>((sum, g) => sum + (g ?? 0), 0);
};

export const championImage = (version: string, key: string) => `${IMAGES}/${version}/img/champion/${key}.png`;
export const itemImage = (version: string, id: number) => `${IMAGES}/${version}/img/item/${id}.png`;
export const spellImage = (version: string, key: string) => `${IMAGES}/${version}/img/spell/${key}.png`;
/** Portrait art of the skin (308x560). */
export const loadingArt = (key: string, skin: number) => `${IMAGES}/img/champion/loading/${key}_${skin}.jpg`;
/**
 * Wide splash art of the skin with the champion in the middle (1280x720).
 * Data Dragon spells Fiddlesticks' files differently here, and only here.
 */
export const centeredArt = (key: string, skin: number) =>
  `${IMAGES}/img/champion/centered/${key === "Fiddlesticks" ? "FiddleSticks" : key}_${skin}.jpg`;
/** Wide splash art of the skin (1215x717). */
export const splashArt = (key: string, skin: number) => `${IMAGES}/img/champion/splash/${key}_${skin}.jpg`;

/** Falls back to the default skin when Data Dragon has no art for this skin number. */
export const fallbackToDefaultSkin = (e: React.SyntheticEvent<HTMLImageElement>) => {
  const img = e.currentTarget;
  const fallback = img.src.replace(/_\d+\.jpg$/, "_0.jpg");
  if (img.src !== fallback) img.src = fallback;
};
