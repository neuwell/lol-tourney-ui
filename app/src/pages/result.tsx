import React from "react";
import ReactDOM from "react-dom/client";
import ResultBoard from "../components/result/ResultBoard";
import { Stage } from "../components/Viewer";
import { useViewerSocket } from "../hooks/useViewerSocket";
import { retryImages } from "../lib/retryImages";
import "../css/Viewer.css";
import "../css/result.css";

// Result scene for OBS (browser source, 1920x1080). Like the viewer, it runs
// in a plain browser and gets the state over the app's WebSocket. Each load
// shows the winner first, then the result.
const ResultPage: React.FC = () => {
  const state = useViewerSocket();
  return (
    <Stage state={state}>
      <ResultBoard state={state} />
    </Stage>
  );
};

retryImages();

ReactDOM.createRoot(document.getElementById("root") as HTMLElement).render(
  <React.StrictMode>
    <ResultPage />
  </React.StrictMode>,
);
