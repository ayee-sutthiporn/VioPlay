import { t } from "./i18n.svelte";
import type { Card } from "./api";
import type { Section } from "./sections";

/** What TMDB sorts one card by. */
export interface Groups { genres: string[]; origin: string | null; collection: string | null; keywords: string[] }
export type Kind = "genre" | "origin" | "collection" | "keyword";
export interface Sub { kind: Kind; name: string }
export interface SubGroup { kind: Kind; title: string; items: [string, number][] }
type Of = (card: Card) => Groups | undefined;

const OTHER = "อื่น ๆ";
const HIDDEN = "h:";
const KEYWORDS = 15;

const valuesOf = (groups: Groups, kind: Kind): string[] =>
  kind === "genre" ? groups.genres : kind === "keyword" ? groups.keywords : [groups[kind]].filter((v): v is string => v !== null);

/** The most frequent first, then by name. */
function counted(lists: string[][]): [string, number][] {
  const counts = new Map<string, number>();
  for (const name of lists.flat()) counts.set(name, (counts.get(name) ?? 0) + 1);
  return [...counts].sort((a, b) => b[1] - a[1] || a[0].localeCompare(b[0]));
}

/** The cards of one tab. Hidden categories are never asked about, so they keep the tab they had. */
function inTab(cards: Card[], groupsOf: Of, filter: string): Card[] {
  if (filter.startsWith(HIDDEN)) return cards.filter((c) => c.hidden && c.category === filter.slice(HIDDEN.length));
  const shown = cards.filter((c) => !c.hidden);
  if (filter === "") return shown.filter((c) => !groupsOf(c)?.genres.length);
  return shown.filter((c) => groupsOf(c)?.genres.includes(filter));
}

const genresOf = (cards: Card[], groupsOf: Of) => counted(cards.filter((c) => !c.hidden).map((c) => groupsOf(c)?.genres ?? []));

export function tmdbTabs(cards: Card[], groupsOf: Of): [string, string | null][] {
  const genres = genresOf(cards, groupsOf).map(([name]): [string, string] => [name, name]);
  const other: [string, string][] = inTab(cards, groupsOf, "").length ? [[t(OTHER), ""]] : [];
  const hidden = [...new Set(cards.filter((c) => c.hidden).map((c) => c.category))]
    .filter((c): c is string => c !== null)
    .map((c): [string, string] => [c, HIDDEN + c]);
  return [[t("ทั้งหมด"), null], ...genres, ...other, ...hidden];
}

export function tmdbSections(cards: Card[], groupsOf: Of, filter: string | null, sub: Sub | null): Section[] {
  if (filter !== null) {
    const found = inTab(cards, groupsOf, filter);
    const has = (card: Card) => { const g = groupsOf(card); return g !== undefined && valuesOf(g, sub!.kind).includes(sub!.name); };
    return [{ title: null, cards: sub ? found.filter(has) : found }];
  }
  const names: [string, string][] = [...genresOf(cards, groupsOf).map(([n]): [string, string] => [n, n]), [t(OTHER), ""]];
  return names
    .map(([name, value]) => ({ name, found: inTab(cards, groupsOf, value) }))
    .filter((s) => s.found.length)
    .map((s) => ({ title: `${s.name} (${s.found.length})`, cards: s.found }));
}

/** The ways one genre can be cut further. */
export function subGroups(cards: Card[], groupsOf: Of, filter: string | null): SubGroup[] {
  if (filter === null || filter === "" || filter.startsWith(HIDDEN)) return [];
  const all = inTab(cards, groupsOf, filter).map((c) => groupsOf(c)!);
  const items = (kind: Kind) => counted(all.map((g) => valuesOf(g, kind)));
  const groups: SubGroup[] = [
    { kind: "genre", title: t("แนวรอง"), items: items("genre").filter(([name]) => name !== filter) },
    { kind: "origin", title: t("ประเทศ / อนิเมะ"), items: items("origin") },
    // a set or keyword of one film alone sorts nothing
    { kind: "collection", title: t("ชุดภาค"), items: items("collection").filter(([, n]) => n > 1) },
    { kind: "keyword", title: t("คีย์เวิร์ด"), items: items("keyword").filter(([, n]) => n > 1).slice(0, KEYWORDS) },
  ];
  return groups.filter((g) => g.items.length);
}
