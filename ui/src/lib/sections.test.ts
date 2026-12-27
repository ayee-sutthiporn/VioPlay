import { expect, test } from "vitest";
import { chips, sections } from "./sections";
import type { Card } from "./api";

const card = (title: string, category: string | null, hidden = false): Card =>
  ({ key: title, title, category, hidden, series: false, videos: [], progress: [], file_title: title, named: false });
const cards = [card("a", "A"), card("b", "A"), card("s", "S", true), card("z", null)];

test("everything is grouped by category and leaves hidden ones out", () => {
  expect(sections(cards, null).map((s) => [s.title, s.cards.length])).toEqual([["A (2)", 2], ["ไม่มีหมวด (1)", 1]]);
});

test("one category is a single untitled block, hidden or not", () => {
  expect(sections(cards, "S")).toEqual([{ title: null, cards: [cards[2]] }]);
  expect(sections(cards, "")[0].cards).toEqual([cards[3]]);
});

test("chips follow the page order", () => {
  expect(chips(cards)).toEqual([["ทั้งหมด", null], ["A", "A"], ["S", "S"], ["ไม่มีหมวด", ""]]);
});
