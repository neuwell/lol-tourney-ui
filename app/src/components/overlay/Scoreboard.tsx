import React from "react";
import type { ViewState } from "../../bindings/ViewState";
import type { TeamScore } from "../../bindings/TeamScore";
import { formatTime } from "../../lib/time";
import { DRAGON_ICONS, PANEL, SIDE, type Side } from "./theme";

// Shown while a TeamScore field is null, i.e. until the spectator-screen OCR provides it.
const PLACEHOLDER = {
  blue: { gold: 15200, grubs: 4, barons: 2, dragons: ["Chemtech"] },
  red: { gold: 14800, grubs: 2, barons: 2, dragons: ["Hextech", "Infernal"] },
};

const Stat: React.FC<{ icon: string; label: string; value: React.ReactNode }> = ({ icon, label, value }) => (
  <div className="flex items-center gap-1.5">
    <img src={icon} alt={label} className="w-5 h-5" />
    <span className="arcane-num text-lg font-bold">{value}</span>
  </div>
);

const Dragons: React.FC<{ dragons: string[]; side: Side }> = ({ dragons, side }) => (
  <div className={`flex gap-1 ${side === "blue" ? "flex-row-reverse" : ""}`}>
    {dragons.map((kind, i) =>
      DRAGON_ICONS[kind] ? <img key={i} src={DRAGON_ICONS[kind]} alt={kind} className="w-6 h-6" /> : null,
    )}
  </div>
);

/** One team's half: name and stats, mirrored for red so both read outward-in. */
const TeamHalf: React.FC<{ side: Side; name: string; score?: TeamScore }> = ({ side, name, score }) => {
  const p = PLACEHOLDER[side];
  const gold = (score?.gold ?? p.gold) / 1000;
  const stats = [
    <Stat key="towers" icon="Tower-icon.png" label="Towers" value={score?.towers ?? 0} />,
    <Stat key="gold" icon="Gold-icon.png" label="Gold" value={`${gold.toFixed(1)}k`} />,
    <Stat key="grubs" icon="Grub-icon.png" label="Grubs" value={score?.grubs ?? p.grubs} />,
    <Stat key="barons" icon="Baron-icon.png" label="Barons" value={score?.barons ?? p.barons} />,
  ];
  const blue = side === "blue";
  return (
    <div className={`flex-1 flex flex-col ${blue ? "items-end" : "items-start"}`}>
      <div className={`flex items-center gap-5 h-12 ${blue ? "" : "flex-row-reverse"}`}>
        <span className={`arcane-title text-xl font-black uppercase ${SIDE[side].text}`}>{name}</span>
        <div className={`flex items-center gap-4 text-white ${blue ? "" : "flex-row-reverse"}`}>{stats}</div>
      </div>
      <div className="h-7 flex items-center">
        <Dragons dragons={score?.dragons ?? p.dragons} side={side} />
      </div>
    </div>
  );
};

/** Top-centre bar: team names, objectives, kills and the game clock. */
const Scoreboard: React.FC<{ state?: ViewState }> = ({ state }) => {
  const game = state?.game;
  const blue = game?.scoreboard.blue;
  const red = game?.scoreboard.red;
  const soul = game?.next_drake.soul;

  return (
    <div className="absolute top-0 left-1/2 -translate-x-1/2 w-[820px]">
      <div className={`relative flex items-stretch ${PANEL} rounded-b-lg overflow-hidden`}>
        {/* Side colour bars that fade out top and bottom. */}
        <div className={`absolute left-0 inset-y-2 w-1 rounded-full ${SIDE.blue.accent} opacity-80 shadow-[0_0_10px_#6aaeff]`} />
        <div className={`absolute right-0 inset-y-2 w-1 rounded-full ${SIDE.red.accent} opacity-80 shadow-[0_0_10px_#ff6b80]`} />

        <div className="flex-1 pl-6 pr-4">
          <TeamHalf side="blue" name={state?.teams.blue ?? "Blue"} score={blue} />
        </div>

        <div className="arcane-rule-v my-2" />
        <div className="w-44 flex flex-col items-center justify-center py-1">
          <div className="flex items-center gap-3">
            <span className="arcane-num text-4xl font-black text-[#cfe4ff] arcane-glow-blue">{blue?.kills ?? 0}</span>
            <span className="arcane-star text-sm">✦</span>
            <span className="arcane-num text-4xl font-black text-[#ffd3da] arcane-glow-red">{red?.kills ?? 0}</span>
          </div>
          <span className="arcane-num arcane-gold text-sm font-bold">{formatTime(game?.game_time ?? 0)}</span>
        </div>
        <div className="arcane-rule-v my-2" />

        <div className="flex-1 pl-4 pr-6">
          <TeamHalf side="red" name={state?.teams.red ?? "Red"} score={red} />
        </div>
      </div>

      {soul && (
        <div className="flex justify-center -mt-px">
          <div className={`${PANEL} relative rounded-b-md px-3 py-0.5 flex items-center gap-1.5`}>
            {DRAGON_ICONS[soul] && <img src={DRAGON_ICONS[soul]} alt={soul} className="w-4 h-4" />}
            <span className="arcane-title arcane-gold text-xs font-bold uppercase">{soul} Soul</span>
          </div>
        </div>
      )}
    </div>
  );
};

export default Scoreboard;
