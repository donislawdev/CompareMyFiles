import type { Say } from "./texts/say.ts";

export type EngineState = { is: "starting" } | { is: "ready"; version: string } | { is: "failed" };

function engineLine(say: Say, engine: EngineState): string {
  switch (engine.is) {
    case "starting":
      return say("engine.starting");
    case "ready":
      return say("engine.ready", { version: engine.version });
    case "failed":
      return say("engine.failed");
  }
}

/** The first screen. It only shows what it is given, so every state can be drawn in a test. */
export function Start({ say, engine }: Readonly<{ say: Say; engine: EngineState }>) {
  return (
    <main className="start">
      <h1>{say("app.name")}</h1>
      <p className="start-promise">{say("app.promise")}</p>
      <p>{say("app.early")}</p>
      <output className="start-engine" data-state={engine.is}>
        {engineLine(say, engine)}
      </output>
    </main>
  );
}
