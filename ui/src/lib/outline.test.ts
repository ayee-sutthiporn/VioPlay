import { describe, expect, it } from "vitest";
import { barsPath } from "./outline";

describe("barsPath", () => {
  it("draws a bar a unit wide about the middle for each level, never thinner than a line", () => {
    expect(barsPath([255, 0])).toBe("M0 0h.6v100h-.6zM1 48.5h.6v3h-.6z");
    expect(barsPath([])).toBe("");
  });
});
