import { expect, test } from "vitest";
import { secondAt } from "./preview";

test("the pointer maps to the whole second under the thumb's centre", () => {
  expect(secondAt(6.5, 1013, 100_000)).toBe(0);
  expect(secondAt(506.5, 1013, 100_000)).toBe(50_000);
  expect(secondAt(2000, 1013, 100_000)).toBe(100_000);
  expect(secondAt(-5, 1013, 100_000)).toBe(0);
  expect(secondAt(300, 1013, 0)).toBe(0);
});
