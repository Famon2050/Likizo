import { createRoot } from "react-dom/client";
import "@fontsource-variable/plus-jakarta-sans";
import { App } from "./App";
import "./style.css";

createRoot(document.getElementById("root")!).render(<App />);
if ("serviceWorker" in navigator && import.meta.env.PROD) navigator.serviceWorker.register("./sw.js").catch(console.error);
