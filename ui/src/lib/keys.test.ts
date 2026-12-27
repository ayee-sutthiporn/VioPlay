import { expect, test } from "vitest";
import { action } from "./keys";

test("keys are matched by position, so a Thai layout works", () => {
  expect(action("KeyM", false, 5)).toEqual(["toggle_mute", {}]);
  expect(action("Space", false, 5)).toEqual(["toggle", {}]);
});

test("arrows use the seek step, with Ctrl a minute", () => {
  expect(action("ArrowRight", false, 10)).toEqual(["seek_by", { ms: 10000 }]);
  expect(action("ArrowLeft", true, 10)).toEqual(["seek_by", { ms: -60000 }]);
  expect(action("KeyM", true, 5)).toBeNull();
});

test("G H shift the subtitles and J K the sound, 100 ms a press", () => {
  expect(action("KeyG", false, 5)).toEqual(["delay_subtitle", { ms: -100 }]);
  expect(action("KeyH", false, 5)).toEqual(["delay_subtitle", { ms: 100 }]);
  expect(action("KeyJ", false, 5)).toEqual(["delay_audio", { ms: -100 }]);
  expect(action("KeyK", false, 5)).toEqual(["delay_audio", { ms: 100 }]);
});
