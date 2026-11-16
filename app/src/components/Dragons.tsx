import React from 'react'
import type { Scoreboard } from "../bindings/Scoreboard";

// Dragon type -> icon in public/.
// Same element names as gamestats.mapTerrain (and NextDrakeStatus.soul).
const ICONS: Record<string, string> = {
  Infernal: "DragonInfernal.png",
  Ocean: "DragonOcean.png",
  Mountain: "DragonMountain.png",
  Cloud: "DragonCloud.png",
  Hextech: "DragonHextech.png",
  Chemtech: "DragonChemtech.png",
  Elder: "DragonElder.png",
};

// Shown while TeamScore.dragons is null, i.e. until the spectator-screen OCR provides it.
const PLACEHOLDER = { blue: ["Chemtech"], red: ["Hextech", "Infernal"] };

const DragonIcons: React.FC<{ dragons: string[] }> = ({ dragons }) => (
  <>
    {dragons.map((kind, i) =>
      ICONS[kind] ? <img key={i} src={ICONS[kind]} alt={kind} className="w-6 h-6" /> : null
    )}
  </>
);

/** Dragons each team has taken: blue on the left, red on the right, oldest nearest the centre. */
const Dragons: React.FC<{ scoreboard?: Scoreboard }> = ({ scoreboard }) => {
  const blue = scoreboard?.blue.dragons ?? PLACEHOLDER.blue;
  const red = scoreboard?.red.dragons ?? PLACEHOLDER.red;
  return (
    <div className="relative h-14">
      <div className="absolute top-0 h-6 w-92 left-1/2 transform -translate-x-1/2 bg-black/50 px-4 py-1 flex justify-center items-center">
        <div className="w-1/2 h-full px-2 flex flex-row-reverse items-center">
          <DragonIcons dragons={blue} />
        </div>
        <div className="w-1/2 h-full px-2 flex items-center">
          <DragonIcons dragons={red} />
        </div>
      </div>
    </div>
  );
};

export default Dragons;
