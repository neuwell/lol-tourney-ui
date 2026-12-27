import React from "react";
import ReactDOM from "react-dom/client";
import DraftBoard from "../components/draft/DraftBoard";
import { Stage } from "../components/Viewer";
import { useViewerSocket } from "../hooks/useViewerSocket";
import { retryImages } from "../lib/retryImages";
import "../css/Viewer.css";
import "../css/draft.css";

// Champion select scene for OBS (browser source, 1920x1080). Like the viewer,
// it runs in a plain browser and gets the state over the app's WebSocket.
const DraftPage: React.FC = () => {
  const state = useViewerSocket();
  return (
    <Stage state={state}>
      <DraftBoard state={state} />
    </Stage>
  );
};

retryImages();

ReactDOM.createRoot(document.getElementById("root") as HTMLElement).render(
  <React.StrictMode>
    <DraftPage />
  </React.StrictMode>,
);
