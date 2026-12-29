import { expect, test } from "vitest";
import { bigTabs, searched, subGroups, tmdbSections, type Known } from "./genres";
import type { Card } from "./api";

const card = (title: string, series = false, category: string | null = null, hidden = false): Card =>
  ({ key: title, title, category, hidden, series, videos: [], progress: [], file_title: `${title}.file`, named: false });
const cards = [card("a"), card("b"), card("show", true), card("toon", true), card("lost"), card("folder", true), card("s", false, "Vaulted", true)];
const of = (genres: string[], rest: Partial<Known> = {}): Known =>
  ({ genres, origin: null, collection: null, keywords: [], tv: false, cartoon: false, ...rest });
const known: Record<string, Known> = {
  a: of(["Action", "Comedy"], { origin: "English", collection: "Kite", keywords: ["isekai", "school"] }),
  b: of(["Comedy"], { origin: "Thai", collection: "Kite", keywords: ["isekai"] }),
  show: of(["Drama"], { tv: true }),
  toon: of(["Comedy"], { tv: true, cartoon: true, origin: "Anime" }),
};
const knownOf = (c: Card) => known[c.title];
const titles = (found: { title: string | null; cards: Card[] }[]) => found.map((s) => [s.title, s.cards.map((c) => c.title).join(" ")]);

test("a card is in one big category: cartoon before film or series, a folder of episodes unknown is a series", () => {
  expect(bigTabs(cards, knownOf).map((t) => [t.label, t.value, t.count])).toEqual(
    [["ทั้งหมด", null, 6], ["หนัง", "big:film", 2], ["ซีรีส์", "big:series", 2], ["การ์ตูน", "big:cartoon", 1], ["อื่น ๆ", "big:other", 1], ["Vaulted", "h:Vaulted", 1]]);
  expect(titles(tmdbSections(cards, knownOf, null, {}))).toEqual(
    [["หนัง (2)", "a b"], ["ซีรีส์ (2)", "show folder"], ["การ์ตูน (1)", "toon"], ["อื่น ๆ (1)", "lost"]]);
  expect(titles(tmdbSections(cards, knownOf, "h:Vaulted", {}))).toEqual([[null, "s"]]);
});

test("picks of different groups narrow together", () => {
  expect(titles(tmdbSections(cards, knownOf, "big:film", { genre: "Comedy" }))).toEqual([[null, "a b"]]);
  expect(titles(tmdbSections(cards, knownOf, "big:film", { genre: "Comedy", origin: "Thai" }))).toEqual([[null, "b"]]);
});

test("each group counts what the other picks leave, so no choice leads to nothing", () => {
  expect(subGroups(cards, knownOf, "big:film", {})).toEqual([
    { kind: "genre", title: "แนว", items: [["Comedy", 2], ["Action", 1]] },
    { kind: "origin", title: "ประเทศ", items: [["English", 1], ["Thai", 1]] },
    { kind: "collection", title: "ชุดภาค", items: [["Kite", 2]] },
    { kind: "keyword", title: "คีย์เวิร์ด", items: [["isekai", 2]] },
  ]);
  expect(subGroups(cards, knownOf, "big:film", { origin: "Thai" })).toEqual([
    { kind: "genre", title: "แนว", items: [["Comedy", 1]] },
    { kind: "origin", title: "ประเทศ", items: [["English", 1], ["Thai", 1]] },
    { kind: "collection", title: "ชุดภาค", items: [["Kite", 1]] },
    { kind: "keyword", title: "คีย์เวิร์ด", items: [["isekai", 1]] },
  ]);
  expect(subGroups(cards, knownOf, null, {})).toEqual([]);
  expect(subGroups(cards, knownOf, "h:Vaulted", {})).toEqual([]);
});

test("search looks at the card, the file and TMDB's title, and leaves hidden ones out", () => {
  const tmdb = (c: Card) => (c.title === "b" ? "Paper Kite" : undefined);
  const find = (text: string) => searched(cards, tmdb, text).map((c) => c.title);
  expect(find(" KITE ")).toEqual(["b"]);
  expect(find("toon.fi")).toEqual(["toon"]);
  expect(find("s")).toEqual(["show", "lost"]);
});
