import { createRoot } from "react-dom/client";
import App from "./App";
import { desktop } from "./client";
import "./style.css";

if (desktop) document.documentElement.classList.add("native");
createRoot(document.getElementById("root")!).render(<App />);
