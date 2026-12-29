import { expect, test } from "vitest";
import { subGroups, tmdbSections, tmdbTabs, type Groups } from "./genres";
import type { Card } from "./api";

const card = (title: string, category: string | null = null, hidden = false): Card =>
  ({ key: title, title, category, hidden, series: false, videos: [], progress: [], file_title: title, named: false });
const cards = [card("a", "Folder"), card("b"), card("c"), card("s", "Vaulted", true), card("z")];
const of = (genres: string[], rest: Partial<Groups> = {}): Groups => ({ genres, origin: null, collection: null, keywords: [], ...rest });
const known: Record<string, Groups> = {
  a: of(["Action", "Comedy"], { origin: "Anime", collection: "Kite", keywords: ["isekai", "school"] }),
  b: of(["Comedy", "Action"], { origin: "Thai", collection: "Kite", keywords: ["isekai"] }),
  c: of(["Comedy"], { collection: "Alone" }),
};
const groupsOf = (c: Card) => known[c.title];
const titles = (found: { title: string | null; cards: Card[] }[]) => found.map((s) => [s.title, s.cards.map((c) => c.title).join("")]);

test("genres are the tabs, the fullest first, then the unknown and the hidden", () => {
  expect(tmdbTabs(cards, groupsOf)).toEqual(
    [["ทั้งหมด", null], ["Comedy", "Comedy"], ["Action", "Action"], ["อื่น ๆ", ""], ["Vaulted", "h:Vaulted"]]);
});

test("a film is in every genre it has, and a hidden one only under its own tab", () => {
  expect(titles(tmdbSections(cards, groupsOf, null, null))).toEqual([["Comedy (3)", "abc"], ["Action (2)", "ab"], ["อื่น ๆ (1)", "z"]]);
  expect(titles(tmdbSections(cards, groupsOf, "Action", null))).toEqual([[null, "ab"]]);
  expect(titles(tmdbSections(cards, groupsOf, "", null))).toEqual([[null, "z"]]);
  expect(titles(tmdbSections(cards, groupsOf, "h:Vaulted", null))).toEqual([[null, "s"]]);
});

test("a genre is cut further by another genre, origin, set or keyword", () => {
  expect(subGroups(cards, groupsOf, "Comedy")).toEqual([
    { kind: "genre", title: "แนวรอง", items: [["Action", 2]] },
    { kind: "origin", title: "ประเทศ / อนิเมะ", items: [["Anime", 1], ["Thai", 1]] },
    { kind: "collection", title: "ชุดภาค", items: [["Kite", 2]] },
    { kind: "keyword", title: "คีย์เวิร์ด", items: [["isekai", 2]] },
  ]);
  expect(titles(tmdbSections(cards, groupsOf, "Comedy", { kind: "origin", name: "Thai" }))).toEqual([[null, "b"]]);
  expect(titles(tmdbSections(cards, groupsOf, "Comedy", { kind: "keyword", name: "isekai" }))).toEqual([[null, "ab"]]);
  expect(subGroups(cards, groupsOf, null)).toEqual([]);
  expect(subGroups(cards, groupsOf, "")).toEqual([]);
});
