import React from "react";
import ReactDOM from "react-dom/client";
import Viewer from "../components/Viewer";
import { useViewerSocket } from "../hooks/useViewerSocket";
import { retryImages } from "../lib/retryImages";
import "../css/Viewer.css";

// Runs in a plain browser (OBS browser source), not in a Tauri window:
// no Tauri APIs here, state arrives over the app's WebSocket.
const ViewerPage: React.FC = () => {
  const state = useViewerSocket();
  return (
    <Viewer state={state}></Viewer>
  );
};

retryImages();

ReactDOM.createRoot(document.getElementById("root") as HTMLElement).render(
  <React.StrictMode>
    <ViewerPage />
  </React.StrictMode>
);
