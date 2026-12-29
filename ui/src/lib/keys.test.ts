import { expect, test } from "vitest";
import { action, settingsKey } from "./keys";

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

test("Enter fills the screen, and other settings have their keys", () => {
  expect(action("Enter", false, 5)).toEqual(["toggle_fullscreen", {}]);
  expect(action("NumpadEnter", false, 5)).toEqual(["toggle_fullscreen", {}]);
  expect(action("KeyL", false, 5)).toEqual(["playlist", {}]);
  expect(action("PageDown", false, 5)).toEqual(["step", { offset: 1 }]);
  expect(action("PageUp", false, 5)).toEqual(["step", { offset: -1 }]);
  expect(action("KeyP", false, 5)).toEqual(["picture", {}]);
  expect(action("KeyV", false, 5)).toEqual(["cycle_aspect", {}]);
  expect(action("BracketLeft", false, 5)).toEqual(["rate_by", { step: -1 }]);
  expect(action("BracketRight", false, 5)).toEqual(["rate_by", { step: 1 }]);
  expect(action("Backslash", false, 5)).toEqual(["set_rate", { rate: 1 }]);
});

test("Ctrl with a comma opens the settings, with a number one of its sections", () => {
  expect(settingsKey("Comma", true)).toBe("open");
  expect(settingsKey("Digit1", true)).toBe(0);
  expect(settingsKey("Numpad7", true)).toBe(6);
  expect(settingsKey("Digit8", true)).toBeNull();
  expect(settingsKey("Digit1", false)).toBeNull();
});
