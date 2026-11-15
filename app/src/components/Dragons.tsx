import React from 'react'

// Dragon type -> icon in public/.
const ICONS: Record<string, string> = {
  Fire: "DragonInfernal.png",
  Water: "DragonOcean.png",
  Earth: "DragonMountain.png",
  Air: "DragonCloud.png",
  Hextech: "DragonHextech.png",
  Chemtech: "DragonChemtech.png",
  Elder: "DragonElder.png",
};

// TODO: DragonKill doesn't arrive from the real game client; placeholders until
// the dragons taken can be read from the spectator screen (OCR).
const PLACEHOLDER = { blue: ["Chemtech"], red: ["Hextech", "Fire"] };

const DragonIcons: React.FC<{ dragons: string[] }> = ({ dragons }) => (
  <>
    {dragons.map((kind, i) =>
      ICONS[kind] ? <img key={i} src={ICONS[kind]} alt={kind} className="w-6 h-6" /> : null
    )}
  </>
);

/** Dragons each team has taken: blue on the left, red on the right, oldest nearest the centre. */
const Dragons: React.FC<{ blue?: string[]; red?: string[] }> = ({
  blue = PLACEHOLDER.blue,
  red = PLACEHOLDER.red,
}) => (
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

export default Dragons;
