import React from 'react'
import type { ViewState } from "../bindings/ViewState";
import Scoreboard from "./overlay/Scoreboard";
import ChampionColumn from "./overlay/ChampionColumn";
import ObjectiveTimers from "./overlay/ObjectiveTimers";

/** The broadcast overlay, laid out for a 1920x1080 OBS browser source. */
const Viewer: React.FC<{ state?: ViewState }> = ({ state }) => (
  <div className="relative w-screen h-screen overflow-hidden">
    <Scoreboard state={state} />
    <ObjectiveTimers state={state} />
    <ChampionColumn side="blue" players={state?.game?.roster.blue ?? []} />
    <ChampionColumn side="red" players={state?.game?.roster.red ?? []} />
  </div>
);

export default Viewer;
