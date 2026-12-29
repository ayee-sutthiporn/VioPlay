import { t } from "./i18n.svelte";
import type { Card } from "./api";
import type { Section } from "./sections";

/** What TMDB sorts one card by. */
export interface Groups { genres: string[]; origin: string | null; collection: string | null; keywords: string[]; cartoon: boolean }
export interface Known extends Groups { tv: boolean }
export type Kind = "genre" | "origin" | "collection" | "keyword";
/** At most one of each kind is pressed; they narrow together. */
export type Picks = Partial<Record<Kind, string>>;
export interface SubGroup { kind: Kind; title: string; items: [string, number][] }
export interface Tab { label: string; value: string | null; count: number }
type Of = (card: Card) => Known | undefined;

const HIDDEN = "h:";
const BIG = [["big:film", "หนัง"], ["big:series", "ซีรีส์"], ["big:cartoon", "การ์ตูน"], ["big:other", "อื่น ๆ"]] as const;
const KINDS: [Kind, string][] = [["genre", "แนว"], ["origin", "ประเทศ"], ["collection", "ชุดภาค"], ["keyword", "คีย์เวิร์ด"]];
const KEYWORDS = 15;

function bigOf(card: Card, known: Known | undefined): string {
  if (known?.cartoon) return "big:cartoon";
  if (known) return known.tv ? "big:series" : "big:film";
  return card.series ? "big:series" : "big:other";
}

const valuesOf = (known: Known | undefined, kind: Kind): string[] => {
  if (!known) return [];
  if (kind === "genre") return known.genres;
  if (kind === "keyword") return known.keywords;
  return [known[kind]].filter((v): v is string => v !== null);
};

/** Hidden categories are never asked about, so they keep the tab they had. */
function inTab(cards: Card[], knownOf: Of, filter: string): Card[] {
  if (filter.startsWith(HIDDEN)) return cards.filter((c) => c.hidden && c.category === filter.slice(HIDDEN.length));
  return cards.filter((c) => !c.hidden && bigOf(c, knownOf(c)) === filter);
}

const picked = (cards: Card[], knownOf: Of, picks: Picks): Card[] =>
  cards.filter((c) => Object.entries(picks).every(([kind, name]) => valuesOf(knownOf(c), kind as Kind).includes(name)));

export function bigTabs(cards: Card[], knownOf: Of): Tab[] {
  const bigs = BIG.map(([value, label]) => ({ label: t(label), value, count: inTab(cards, knownOf, value).length })).filter((tab) => tab.count);
  const names = [...new Set(cards.filter((c) => c.hidden).map((c) => c.category))].filter((c): c is string => c !== null);
  const hidden = names.map((name) => ({ label: name, value: HIDDEN + name, count: inTab(cards, knownOf, HIDDEN + name).length }));
  return [{ label: t("ทั้งหมด"), value: null, count: cards.filter((c) => !c.hidden).length }, ...bigs, ...hidden];
}

export function tmdbSections(cards: Card[], knownOf: Of, filter: string | null, picks: Picks): Section[] {
  if (filter !== null) return [{ title: null, cards: picked(inTab(cards, knownOf, filter), knownOf, picks) }];
  return BIG.map(([value, label]) => ({ label, found: inTab(cards, knownOf, value) }))
    .filter((s) => s.found.length)
    .map((s) => ({ title: `${t(s.label)} (${s.found.length})`, cards: s.found }));
}

/** The most frequent first, then by name. */
function counted(lists: string[][]): [string, number][] {
  const counts = new Map<string, number>();
  for (const name of lists.flat()) counts.set(name, (counts.get(name) ?? 0) + 1);
  return [...counts].sort((a, b) => b[1] - a[1] || a[0].localeCompare(b[0]));
}

/** The ways one big category can be cut further. */
export function subGroups(cards: Card[], knownOf: Of, filter: string | null, picks: Picks): SubGroup[] {
  if (filter === null || filter.startsWith(HIDDEN)) return [];
  const all = inTab(cards, knownOf, filter);
  return KINDS.map(([kind, title]) => {
    const { [kind]: _, ...others } = picks;
    let items = counted(picked(all, knownOf, others).map((c) => valuesOf(knownOf(c), kind)));
    // a set or keyword of one film alone sorts nothing
    if (kind === "collection" || kind === "keyword") {
      const shared = new Set(counted(all.map((c) => valuesOf(knownOf(c), kind))).filter(([, n]) => n > 1).map(([name]) => name));
      items = items.filter(([name]) => shared.has(name));
      if (kind === "keyword") items = items.filter(([name], i) => i < KEYWORDS || name === picks.keyword);
    }
    return { kind, title: t(title), items };
  }).filter((g) => g.items.length);
}

/** Cards whose own, file's or TMDB's title holds the text; nothing leaves the computer. */
export function searched(cards: Card[], tmdbTitle: (card: Card) => string | undefined, text: string): Card[] {
  const wanted = text.trim().toLowerCase();
  return cards.filter((c) => !c.hidden && [c.title, c.file_title, tmdbTitle(c)].some((v) => v?.toLowerCase().includes(wanted)));
}
