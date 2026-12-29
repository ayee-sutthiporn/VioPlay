// The pages are written in Thai; `t` gives the same text in the language chosen. It also reads the messages the program
// sends, which are Thai sentences with numbers and names in them.
import { words } from "./words";

export type Lang = "th" | "en" | "zh";

export const i18n = $state<{ lang: Lang }>({ lang: "th" });

/** "auto" follows the language Windows speaks; anything it does not know is English. */
export function resolve(chosen: string, system: string): Lang {
  const wanted = chosen === "auto" ? system.slice(0, 2).toLowerCase() : chosen;
  return wanted === "th" || wanted === "zh" ? wanted : "en";
}

export function setLanguage(chosen: string) {
  i18n.lang = resolve(chosen, navigator.language);
  document.documentElement.lang = i18n.lang === "zh" ? "zh-CN" : i18n.lang;
}

const holes = /\{([a-zA-Z_]+)\}/g;
const fill = (text: string, values: Record<string, string | number>) =>
  text.replace(holes, (whole, name) => (name in values ? String(values[name]) : whole));

// the entries with holes, the most telling first
const patterns = Object.keys(words)
  .filter((key) => key.match(holes))
  .sort((a, b) => b.replace(holes, "").length - a.replace(holes, "").length)
  .map((key) => {
    const names = [...key.matchAll(holes)].map((m) => m[1]);
    const source = key.split(holes).map((part, n) => (n % 2 ? "(.+?)" : part.replace(/[.*+?^${}()|[\]\\]/g, "\\$&"))).join("");
    return { key, names, match: new RegExp(`^${source}$`) };
  });

export function t(text: string, values: Record<string, string | number> = {}): string {
  const lang = i18n.lang;
  if (lang === "th") return fill(text, values);
  const column = lang === "en" ? 0 : 1;
  if (words[text]) return fill(words[text][column], values);
  if (!/[\u0e00-\u0e7f]/.test(text)) return text;
  for (const { key, names, match } of patterns) {
    const found = match.exec(text);
    if (found) return fill(words[key][column], Object.fromEntries(names.map((name, n) => [name, t(found[n + 1])])));
  }
  return text;
}

/** Release notes may be written in several languages, each under `### th`, `### en` or `### zh`. */
export function notesFor(notes: string, lang: Lang): string {
  const parts = notes.split(/^### (th|en|zh)[ \t]*$/m);
  const found = (wanted: string) => parts.findIndex((part, n) => n % 2 === 1 && part === wanted);
  const at = [lang, "en", "th"].map(found).find((n) => n > 0);
  return at === undefined ? notes : parts[at + 1].trim();
}
