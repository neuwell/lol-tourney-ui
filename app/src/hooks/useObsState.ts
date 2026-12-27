import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { useEffect, useState } from "react";
import type { ObsState } from "../bindings/ObsState";

/** Control Panel: the connection to OBS, its scenes and the one on air, kept in sync via the `obs` event. */
export const useObsState = () => {
  const [state, setState] = useState<ObsState>();

  useEffect(() => {
    const unlisten = listen<ObsState>("obs", (e) => setState(e.payload));
    invoke<ObsState>("get_obs_state").then(setState).catch(console.error);
    return () => {
      unlisten.then((f) => f());
    };
  }, []);

  return state;
};
