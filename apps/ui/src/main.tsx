import { StrictMode, useEffect, useState } from "react";
import { createRoot } from "react-dom/client";
import { engine } from "#engine";
import { Start, type EngineState } from "./Start.tsx";
import { sayInEnglish } from "./texts/say.ts";
import "./styles/tokens.css";
import "./styles/app.css";

function App() {
  const [state, setState] = useState<EngineState>({ is: "starting" });
  useEffect(() => {
    let shown = true;
    engine.version().then(
      (version) => shown && setState({ is: "ready", version }),
      () => shown && setState({ is: "failed" }),
    );
    return () => {
      shown = false;
    };
  }, []);
  return <Start say={sayInEnglish} engine={state} />;
}

const root = document.getElementById("root");
if (!root) throw new Error("the page has no place for the interface");
createRoot(root).render(
  <StrictMode>
    <App />
  </StrictMode>,
);
