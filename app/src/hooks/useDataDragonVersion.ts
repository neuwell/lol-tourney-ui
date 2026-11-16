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
