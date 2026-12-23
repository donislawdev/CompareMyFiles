import { expect, test } from "vitest";
import { createEngine } from "../src/engine/page.ts";
import type { Answer, Question } from "../src/engine/worker.ts";

/** A thread that answers the way the test tells it to. */
class FakeWorker extends EventTarget {
  stopped = false;
  constructor(private readonly reply: (question: Question) => Answer | "dies") {
    super();
  }
  postMessage(question: Question) {
    queueMicrotask(() => {
      const answer = this.reply(question);
      const event =
        answer === "dies" ? new Event("error") : new MessageEvent("message", { data: answer });
      this.dispatchEvent(event);
    });
  }
  terminate() {
    this.stopped = true;
  }
}

test("answers reach the question they belong to, from one thread", async () => {
  let started = 0;
  const engine = createEngine(() => {
    started += 1;
    return new FakeWorker(({ id }) => ({ id, value: `answer ${id}` })) as unknown as Worker;
  });
  expect(await Promise.all([engine.version(), engine.version()])).toEqual(["answer 1", "answer 2"]);
  expect(started).toBe(1);
});

test.each(["dies", "says it failed"])(
  "after a thread that %s the next question works",
  async (how) => {
    const threads: FakeWorker[] = [];
    const engine = createEngine(() => {
      const first = threads.length === 0;
      const thread = new FakeWorker(({ id }) => {
        if (!first) return { id, value: "fine" };
        return how === "dies" ? "dies" : { id, error: "out of memory" };
      });
      threads.push(thread);
      return thread as unknown as Worker;
    });
    await expect(engine.version()).rejects.toThrow();
    expect(threads[0]?.stopped).toBe(true);
    expect(await engine.version()).toBe("fine");
  },
);
