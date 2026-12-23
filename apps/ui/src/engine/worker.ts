import start, { engine_version } from "./pkg/compare_web.js";

export interface Question {
  id: number;
  ask: "version";
}
export interface Answer {
  id: number;
  value?: string;
  error?: string;
}

const ready = start();

async function answer({ id }: Question): Promise<Answer> {
  try {
    await ready;
    return { id, value: engine_version() };
  } catch (error) {
    return { id, error: String(error) };
  }
}

globalThis.addEventListener("message", (event: MessageEvent<Question>) => {
  void answer(event.data).then((result) => globalThis.postMessage(result));
});
