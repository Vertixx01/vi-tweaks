import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import { App } from "@/app/App";
import { begin } from "@/lib/store";
import "@/styles.css";

void begin();
createRoot(document.getElementById("root")!).render(<StrictMode><App /></StrictMode>);
