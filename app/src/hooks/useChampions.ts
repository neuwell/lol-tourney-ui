import { useEffect, useState } from "react";

const CDN = "https://ddragon.leagueoflegends.com/cdn";

export type Champion = {
  /** Data Dragon key used in image paths, e.g. "MonkeyKing". */
  key: string;
  /** Display name, e.g. "Wukong". */
  name: string;
};

/**
 * Champion id (the number the League client uses) -> Data Dragon key and name,
 * from champion.json. Empty until it loads.
 */
export const useChampions = (version: string, locale = "en_US") => {
  const [champions, setChampions] = useState<Record<number, Champion>>({});
  useEffect(() => {
    fetch(`${CDN}/${version}/data/${locale}/champion.json`)
      .then((res) => res.json())
      .then((json: { data: Record<string, { id: string; key: string; name: string }> }) => {
        const map: Record<number, Champion> = {};
        for (const c of Object.values(json.data)) map[Number(c.key)] = { key: c.id, name: c.name };
        setChampions(map);
      })
      .catch(() => {});
  }, [version, locale]);
  return champions;
};

/**
 * Summoner spell id -> Data Dragon image key (e.g. 4 -> "SummonerFlash"),
 * from summoner.json. Empty until it loads.
 */
export const useSummonerSpells = (version: string) => {
  const [spells, setSpells] = useState<Record<number, string>>({});
  useEffect(() => {
    fetch(`${CDN}/${version}/data/en_US/summoner.json`)
      .then((res) => res.json())
      .then((json: { data: Record<string, { id: string; key: string }> }) => {
        const map: Record<number, string> = {};
        for (const s of Object.values(json.data)) map[Number(s.key)] = s.id;
        setSpells(map);
      })
      .catch(() => {});
  }, [version]);
  return spells;
};

/** Role icon from CommunityDragon (the League client's position selector). */
export const positionIcon = (position: string) =>
  `https://raw.communitydragon.org/latest/plugins/rcp-fe-lol-clash/global/default/assets/images/position-selector/positions/icon-position-${position}.png`;
