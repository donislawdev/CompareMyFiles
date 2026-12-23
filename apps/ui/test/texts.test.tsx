import { readdirSync, readFileSync } from "node:fs";
import { join } from "node:path";
import type { ReactElement } from "react";
import { renderToStaticMarkup } from "react-dom/server";
import { describe, expect, test } from "vitest";
import { Start, type EngineState } from "../src/Start.tsx";
import english from "../src/texts/en.json";
import { createSay, type Say, type Texts } from "../src/texts/say.ts";

const marked: Say = (key) => `[${key}]`;

/** Visible words and spoken labels of a screen that did not come through a text key. */
function hardCoded(screen: ReactElement): string[] {
  const html = renderToStaticMarkup(screen);
  const labels = [...html.matchAll(/ (?:aria-label|title|alt|placeholder)="([^"]*)"/g)];
  const words = html.replace(/<[^>]*>/g, "\n").split("\n");
  return [...labels.map((m) => m[1] ?? ""), ...words]
    .map((text) => text.replace(/\[[\w.]+\]/g, "").trim())
    .filter((text) => text !== "");
}

const states: EngineState[] = [
  { is: "starting" },
  { is: "ready", version: "1.2.3" },
  { is: "failed" },
];

describe("texts", () => {
  test.each(states)("the first screen says nothing outside the keys: $is", (engine) => {
    expect(hardCoded(<Start say={marked} engine={engine} />)).toEqual([]);
  });

  test("the check sees a word and a label written into the code", () => {
    const wrong = (
      <button type="button" title="Go">
        Compare {marked("app.name")}
      </button>
    );
    expect(hardCoded(wrong)).toEqual(["Go", "Compare"]);
  });

  test("every key is used", () => {
    const folder = join(import.meta.dirname, "../src");
    const code = readdirSync(folder, { recursive: true, encoding: "utf8" })
      .filter((name) => /\.tsx?$/.test(name) && !name.includes("pkg"))
      .map((name) => readFileSync(join(folder, name), "utf8"))
      .join("\n");
    const unused = [...Object.keys(english), "not.used"].filter(
      (key) => !code.includes(`"${key}"`),
    );
    expect(unused).toEqual(["not.used"]);
  });

  test("a number takes the plural form of its language", () => {
    const rows = { one: "{count} wiersz", few: "{count} wiersze", other: "{count} wierszy" };
    const say = createSay("pl", { ...english, "app.name": rows } satisfies Texts);
    const forms = [1, 3, 5, 12345].map((count) => say("app.name", { count }));
    expect(forms.map((f) => f.replace(/\s/g, " "))).toEqual([
      "1 wiersz",
      "3 wiersze",
      "5 wierszy",
      "12 345 wierszy",
    ]);
  });

  test("a missing value is an error and not a hole on the screen", () => {
    const say = createSay("en", english);
    expect(() => say("engine.ready")).toThrow("version");
  });
});
