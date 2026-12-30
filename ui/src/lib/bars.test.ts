import { describe, expect, it } from "vitest";
import { BANDS, WAVE, decode, pictureAt, settle } from "./bars";
import { advance, after, atRest, known, moving, resample, styles, type Style } from "./visualizer";
import { isMedia } from "./media";

const two = new Uint8Array(BANDS * 2).fill(10, 0, BANDS).fill(20, BANDS);

describe("bars", () => {
  it("reads the bytes the app sends", () => expect([...decode(btoa("\x00\x7f\xff"))]).toEqual([0, 127, 255]));
  it("takes the picture of the moment being played", () => {
    expect(pictureAt(two, 0)?.[0]).toBe(10);
    expect(pictureAt(two, 40)?.[0]).toBe(20);
    expect(pictureAt(two, 70)).toBeUndefined();
    expect(pictureAt(two, -100)).toBeUndefined();
    expect(pictureAt(two, 40, 16)?.[0]).toBe(10);
  });
  it("lets bars rise at once and sink slowly", () => {
    expect(settle([0, 200], [100, 0], 0.1)).toEqual([100, 140]);
    expect(settle([30], undefined, 1)).toEqual([0]);
  });
  it("knows which files the app opens", () => {
    expect(["a.MKV", "b.mp3", "c.Flac"].every(isMedia)).toBe(true);
    expect(["a.srt", "mp3", "b.mp3.txt"].some(isMedia)).toBe(false);
  });
});

describe("visualizer", () => {
  it("goes round the styles on every click", () => {
    let style = styles[0][0] as Style;
    const seen = styles.map(() => (style = after(style)));
    expect(seen).toEqual(["mirror", "line", "circle", "track", "off", "bars"]);
  });
  it("forgets a choice that is no longer offered", () => {
    expect(known("blue", ["purple", "blue"], "purple")).toBe("blue");
    expect(known("beige", ["purple", "blue"], "purple")).toBe("purple");
    expect(known(null, ["purple", "blue"], "purple")).toBe("purple");
  });
  it("squeezes or stretches the outline, keeping the loudest of each stretch", () => {
    expect(resample([1, 9, 2, 3], 2)).toEqual([9, 3]);
    expect(resample([5, 7], 4)).toEqual([5, 5, 7, 7]);
    expect(resample([], 3)).toEqual([]);
  });
  it("sinks to rest once the song is paused", () => {
    const data = { bars: new Uint8Array(BANDS).fill(200), wave: new Uint8Array(WAVE).fill(255), peaks: new Uint8Array(1) };
    let motion = advance(atRest(), data, 0, true, 0.1);
    expect([motion.heights[0], motion.shape[0], motion.swing, moving(motion)]).toEqual([200, 255, 1, true]);
    motion = advance(motion, data, 0, false, 1);
    expect(moving(motion)).toBe(false);
  });
});
