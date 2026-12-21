import React from "react";
import ReactDOM from "react-dom/client";
import App from "./App";
import OverlayView from "./views/OverlayView";
import "./index.css";

// The compact overlay is the same bundle in a small, separate window.
const isOverlay =
  new URLSearchParams(window.location.search).get("overlay") === "1";

ReactDOM.createRoot(document.getElementById("root") as HTMLElement).render(
  <React.StrictMode>
    {isOverlay ? <OverlayView /> : <App />}
  </React.StrictMode>
);
