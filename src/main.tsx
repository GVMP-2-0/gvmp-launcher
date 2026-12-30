import { StrictMode } from "react";
import { createRoot } from "react-dom/client";

import { App } from "./App";
import "./index.css";
import { isTauri, loadBackend } from "./lib/backend";

if (isTauri) {
  window.addEventListener("contextmenu", (event) => event.preventDefault());
}

const backend = await loadBackend();

createRoot(document.getElementById("root") as HTMLElement).render(
  <StrictMode>
    <App backend={backend} />
  </StrictMode>,
);
