import React from "react";
import ReactDOM from "react-dom/client";
import MayhemBoard from "../components/mayhem/MayhemBoard";
import { Stage } from "../components/Viewer";
import { useViewerSocket } from "../hooks/useViewerSocket";
import { retryImages } from "../lib/retryImages";
import "../css/Viewer.css";
import "../css/draft.css";
import "../css/mayhem.css";

// Champion select scene for ARAM: Mayhem, for OBS (browser source, 1920x1080).
// Like the draft scene, it gets the state over the app's WebSocket.
const MayhemPage: React.FC = () => {
  const state = useViewerSocket();
  return (
    <Stage state={state}>
      <MayhemBoard state={state} />
    </Stage>
  );
};

retryImages();

ReactDOM.createRoot(document.getElementById("root") as HTMLElement).render(
  <React.StrictMode>
    <MayhemPage />
  </React.StrictMode>,
);
