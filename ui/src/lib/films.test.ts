import { expect, test } from "vitest";
import { about, resumeAt, tmdbLanguage, type Film } from "./films";

test("the line under a card says the year and score it has", () => {
  const film = { year: 2004, rating: 7.84 } as Film;
  expect(about(film)).toBe("2004 · ★ 7.8");
  expect(about({ ...film, rating: 0 })).toBe("2004");
  expect(about({ ...film, year: null, rating: 0 })).toBe("");
});

test("TMDB is asked in the language of the app", () => {
  expect([tmdbLanguage("th"), tmdbLanguage("zh"), tmdbLanguage("en")]).toEqual(["th-TH", "zh-CN", "en-US"]);
});

test("play on a series goes on where the viewer is", () => {
  expect(resumeAt([0, 0, 0])).toBe(0);
  expect(resumeAt([1, 0.4, 0])).toBe(1);
  expect(resumeAt([1, 1, 0])).toBe(2);
  // the furthest one half watched, not an earlier one left behind
  expect(resumeAt([0.3, 1, 0.5])).toBe(2);
  expect(resumeAt([1, 1])).toBe(0);
});
