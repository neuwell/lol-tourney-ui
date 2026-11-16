import { useEffect, useState } from "react";

// Used until versions.json answers (or if it can't be reached).
const FALLBACK_VERSION = "15.22.1";

/** Latest Data Dragon version, for champion images. */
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

export const championImage = (version: string, key: string) =>
  `https://ddragon.leagueoflegends.com/cdn/${version}/img/champion/${key}.png`;

export const itemImage = (version: string, id: number) =>
  `https://ddragon.leagueoflegends.com/cdn/${version}/img/item/${id}.png`;
