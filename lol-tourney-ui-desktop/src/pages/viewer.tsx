import React from "react";
import ReactDOM from "react-dom/client";
import Viewer from "../components/Viewer";
import FeatsOfStrength from "../components/FeatsOfStrength";
import "../css/Viewer.css";

ReactDOM.createRoot(document.getElementById("root") as HTMLElement).render(
  <React.StrictMode>
    <div className="max-w-4xl mx-auto min-h-screen">
      <Viewer></Viewer>
      <FeatsOfStrength></FeatsOfStrength>
    </div>
  </React.StrictMode>
);