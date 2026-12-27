const THUMB = 13; // width of the seek bar's thumb: its centre never reaches the very ends

/** The time the pointer at `x` pixels along a seek bar `width` wide stands for, to the whole second. */
export function secondAt(x: number, width: number, lengthMs: number): number {
  const part = Math.min(1, Math.max(0, (x - THUMB / 2) / Math.max(1, width - THUMB)));
  return Math.floor((part * lengthMs) / 1000) * 1000;
}
