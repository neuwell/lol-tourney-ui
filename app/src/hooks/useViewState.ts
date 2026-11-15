import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { useEffect, useState } from "react";
import type { ViewState } from "../bindings/ViewState";

/** Control Panel: the state held by the Rust side, kept in sync via the `state` event. */
export const useViewState = () => {
  const [state, setState] = useState<ViewState>();

  useEffect(() => {
    const unlisten = listen<ViewState>("state", (e) => setState(e.payload));
    invoke<ViewState>("get_state").then(setState).catch(console.error);
    return () => {
      unlisten.then((f) => f());
    };
  }, []);

  return state;
};
