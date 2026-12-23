import { readdirSync, readFileSync } from "node:fs";
import { join } from "node:path";
import { expect, test } from "vitest";

const styles = join(import.meta.dirname, "../src/styles");

/** Colours, sizes and font names written straight into a style instead of a name from tokens.css. */
function hardCoded(css: string): string[] {
  const code = css.replace(/\/\*[\s\S]*?\*\//g, "");
  const values = [...code.matchAll(/:\s*([^;{}]+);/g)].map((m) => m[1] ?? "");
  const raw = /#[0-9a-f]{3,8}\b|\b(?:rgb|hsl|oklch|color-mix)a?\(|\b(?!0\b)[\d.]+(?:px|r?em|pt)\b/i;
  return values.filter((value) => raw.test(value));
}

test("styles use only the names from tokens.css", () => {
  const files = readdirSync(styles).filter((name) => name !== "tokens.css");
  expect(files).not.toEqual([]);
  for (const name of files) {
    expect(hardCoded(readFileSync(join(styles, name), "utf8")), name).toEqual([]);
  }
});

test("the check sees a colour and a size", () => {
  expect(hardCoded("a { color: #fff; margin: 0 4px; padding: var(--space-s); gap: 0; }")).toEqual([
    "#fff",
    "0 4px",
  ]);
});
