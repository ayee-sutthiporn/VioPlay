import type { Card } from "./api";

/** The cards by score, and the place of each that has one. A score of 0 is TMDB's way of having none. */
export function ranked(cards: Card[], scoreOf: (card: Card) => number | undefined): { cards: Card[]; place: Map<string, number> } {
  const score = (card: Card) => scoreOf(card) || 0;
  const sorted = [...cards].sort((a, b) => score(b) - score(a) || a.title.localeCompare(b.title));
  return { cards: sorted, place: new Map(sorted.filter((c) => score(c) > 0).map((c, i) => [c.key, i + 1])) };
}
