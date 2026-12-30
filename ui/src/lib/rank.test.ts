import { expect, test } from "vitest";
import { ranked } from "./rank";
import type { Card } from "./api";

const card = (title: string): Card =>
  ({ key: title, title, category: null, hidden: false, series: false, videos: [], progress: [], file_title: title, named: false });

test("the highest score first with its place, those without a score last and unplaced", () => {
  const scores: Record<string, number> = { b: 6.5, c: 8.1, d: 6.5, e: 0 };
  const found = ranked([card("a"), card("d"), card("e"), card("b"), card("c")], (c) => scores[c.title]);
  expect(found.cards.map((c) => c.title)).toEqual(["c", "b", "d", "a", "e"]);
  expect(["c", "b", "d", "a", "e"].map((t) => found.place.get(t))).toEqual([1, 2, 3, undefined, undefined]);
});
