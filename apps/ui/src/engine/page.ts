import type { Engine } from "./contract.ts";
import type { Answer, Question } from "./worker.ts";

/**
 * The engine in a thread of its own, so the page stays alive while it counts.
 *
 * The thread is started with the first question. When it dies, everything that waited for it
 * fails, and the next question starts a new one: memory the engine took is given back only then.
 */
export function createEngine(start: () => Worker): Engine {
  let worker: Worker | undefined;
  let last = 0;
  const waiting = new Map<number, { resolve: (v: string) => void; reject: (e: Error) => void }>();

  function stop(why: string) {
    worker?.terminate();
    worker = undefined;
    for (const one of waiting.values()) one.reject(new Error(why));
    waiting.clear();
  }

  function running(): Worker {
    if (worker) return worker;
    const fresh = start();
    fresh.addEventListener("message", (event: MessageEvent<Answer>) => {
      const { id, value, error } = event.data;
      if (error !== undefined) return stop(error);
      waiting.get(id)?.resolve(value ?? "");
      waiting.delete(id);
    });
    fresh.addEventListener("error", (event) => stop(event.message || "the engine did not start"));
    worker = fresh;
    return fresh;
  }

  function ask(question: Question["ask"]): Promise<string> {
    return new Promise((resolve, reject) => {
      const id = ++last;
      waiting.set(id, { resolve, reject });
      running().postMessage({ id, ask: question } satisfies Question);
    });
  }

  return { version: () => ask("version") };
}

export const engine: Engine = createEngine(
  () => new Worker(new URL("./worker.ts", import.meta.url), { type: "module" }),
);
