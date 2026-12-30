// The pictures of a track's sound, made by core/src/music.rs: FRAMES of them a second, each BANDS bytes of bars and
// WAVE bytes of the wave's shape.
export const BANDS = 32;
export const WAVE = 64;
export const FRAMES = 30;

export interface Waves { bars: Uint8Array; wave: Uint8Array; peaks: Uint8Array }

export const decode = (base64: string) => Uint8Array.from(atob(base64), (c) => c.charCodeAt(0));

/** The picture at this moment of the track; undefined past either end. */
export function pictureAt(data: Uint8Array, ms: number, size = BANDS): Uint8Array | undefined {
  const from = Math.floor((ms / 1000) * FRAMES) * size;
  return from >= 0 && from + size <= data.length ? data.subarray(from, from + size) : undefined;
}

/** Bars jump up with the sound and sink slowly after it. */
export function settle(shown: number[], target: ArrayLike<number> | undefined, seconds: number): number[] {
  const fall = seconds * 600;
  return shown.map((height, i) => Math.max(target?.[i] ?? 0, height - fall));
}
