import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { useEffect, useState } from "react";
import type { ReplayState } from "../bindings/ReplayState";

/** Control Panel: the recorder, the saved clips, the queue and what is playing, kept in sync via the `replay` event. */
export const useReplayState = () => {
  const [state, setState] = useState<ReplayState>();

  useEffect(() => {
    const unlisten = listen<ReplayState>("replay", (e) => setState(e.payload));
    invoke<ReplayState>("get_replay_state").then(setState).catch(console.error);
    return () => {
      unlisten.then((f) => f());
    };
  }, []);

  return state;
};
