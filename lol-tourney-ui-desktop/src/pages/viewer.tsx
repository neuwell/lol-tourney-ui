import React from "react";
import ReactDOM from "react-dom/client";
import Viewer from "../components/Viewer";
import "../css/Viewer.css";

ReactDOM.createRoot(document.getElementById("root") as HTMLElement).render(
  <React.StrictMode>
    <Viewer></Viewer>
  </React.StrictMode>
);