import { t } from "./i18n.svelte";
import type { Card } from "./api";

export interface Section { title: string | null; cards: Card[] }
const NONE = "ไม่มีหมวด";

/** filter: null = everything, "" = no category. */
export function sections(cards: Card[], filter: string | null): Section[] {
  if (filter !== null) return [{ title: null, cards: cards.filter((c) => (c.category ?? "") === filter) }];
  const groups = new Map<string, Card[]>();
  for (const card of cards.filter((c) => !c.hidden)) {
    const name = card.category ?? t(NONE);
    groups.set(name, [...(groups.get(name) ?? []), card]);
  }
  return [...groups].map(([name, found]) => ({ title: `${name} (${found.length})`, cards: found }));
}

export function chips(cards: Card[]): [string, string | null][] {
  const names = [...new Set(cards.map((c) => c.category).filter((c): c is string => c !== null))];
  const none: [string, string][] = cards.some((c) => c.category === null) ? [[t(NONE), ""]] : [];
  return [[t("ทั้งหมด"), null], ...names.map((n): [string, string] => [n, n]), ...none];
}
