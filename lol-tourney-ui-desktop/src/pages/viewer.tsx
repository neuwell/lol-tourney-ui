import React from "react";
import ReactDOM from "react-dom/client";
import Viewer from "../components/Viewer";
import FeatsOfStrength from "../components/FeatsOfStrength";
import { useViewerSocket } from "../hooks/useViewerSocket";
import "../css/Viewer.css";

// Runs in a plain browser (OBS browser source), not in a Tauri window:
// no Tauri APIs here, state arrives over the app's WebSocket.
const ViewerPage: React.FC = () => {
  const state = useViewerSocket();
  return (
    <div className="max-w-4xl mx-auto min-h-screen">
      <Viewer state={state}></Viewer>
      <FeatsOfStrength></FeatsOfStrength>
    </div>
  );
};

ReactDOM.createRoot(document.getElementById("root") as HTMLElement).render(
  <React.StrictMode>
    <ViewerPage />
  </React.StrictMode>
);
