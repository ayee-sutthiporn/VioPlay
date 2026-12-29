import { expect, test } from "vitest";
import { about, tmdbLanguage, type Film } from "./films";

test("the line under a card says the year and score it has", () => {
  const film = { year: 2004, rating: 7.84 } as Film;
  expect(about(film)).toBe("2004 · ★ 7.8");
  expect(about({ ...film, rating: 0 })).toBe("2004");
  expect(about({ ...film, year: null, rating: 0 })).toBe("");
});

test("TMDB is asked in the language of the app", () => {
  expect([tmdbLanguage("th"), tmdbLanguage("zh"), tmdbLanguage("en")]).toEqual(["th-TH", "zh-CN", "en-US"]);
});
