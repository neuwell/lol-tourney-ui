import { useEffect, useState } from "react";
import type { ViewState } from "../bindings/ViewState";

const RECONNECT_DELAY_MS = 1000;

/**
 * Viewer (OBS browser source): receives the state from the app's local server over WebSocket.
 * Reconnects automatically, so the overlay recovers when the app is restarted.
 */
export const useViewerSocket = () => {
  const [state, setState] = useState<ViewState>();

  useEffect(() => {
    let socket: WebSocket | undefined;
    let retry: number | undefined;
    let closed = false;

    const connect = () => {
      const protocol = location.protocol === "https:" ? "wss" : "ws";
      socket = new WebSocket(`${protocol}://${location.host}/ws`);
      socket.onmessage = (e) => setState(JSON.parse(e.data));
      socket.onclose = () => {
        if (!closed) retry = setTimeout(connect, RECONNECT_DELAY_MS);
      };
    };
    connect();

    return () => {
      closed = true;
      clearTimeout(retry);
      socket?.close();
    };
  }, []);

  return state;
};
