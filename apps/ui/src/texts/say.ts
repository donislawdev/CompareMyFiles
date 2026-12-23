import english from "./en.json";

export type Key = keyof typeof english;
/** A text, or one text for each plural form the language has. `other` is always there. */
export type Entry = string | ({ other: string } & Partial<Record<Intl.LDMLPluralRule, string>>);
export type Texts = Record<Key, Entry>;
export type Values = Record<string, string | number>;
export type Say = (key: Key, values?: Values) => string;

/**
 * Makes the function that turns a key into a sentence of one language.
 *
 * A sentence with a number takes its form from `count`. A placeholder without a value is a
 * mistake of ours, so it stops here instead of reaching the screen as `{count}`.
 */
export function createSay(language: string, texts: Texts): Say {
  const plural = new Intl.PluralRules(language);
  const number = new Intl.NumberFormat(language);
  return (key, values = {}) => {
    const entry = texts[key];
    const form = typeof entry === "string" ? entry : entry[plural.select(Number(values["count"]))];
    const text = form ?? (entry as { other: string }).other;
    return text.replace(/\{(\w+)\}/g, (_, name: string) => {
      const value = values[name];
      if (value === undefined) throw new Error(`text ${key} needs a value for ${name}`);
      return typeof value === "number" ? number.format(value) : value;
    });
  };
}

export const sayInEnglish: Say = createSay("en", english);
