import { describe, expect, it } from "vitest";
import { plain, tints } from "./tint";

const picture = (...parts: [number, number, number, number][]) =>
  parts.flatMap(([r, g, b, count]) => Array.from({ length: count }, () => [r, g, b, 255]).flat());

describe("tints", () => {
  it("takes the strongest hues of the cover, the biggest first", () => {
    expect(tints(picture([20, 40, 220, 30], [220, 30, 30, 60], [30, 200, 60, 10]))).toEqual(
      ["hsl(0, 80%, 68%)", "hsl(234, 80%, 68%)", "hsl(131, 80%, 68%)"]);
  });
  it("fills up a cover of one colour with its neighbours", () => {
    expect(tints(picture([220, 30, 30, 5]))).toEqual(["hsl(0, 80%, 68%)", "hsl(35, 80%, 68%)", "hsl(70, 80%, 68%)"]);
  });
  it("keeps the app's colours for a grey or black cover", () => {
    expect(tints(picture([128, 128, 128, 20], [10, 0, 0, 20]))).toBe(plain);
  });
});
