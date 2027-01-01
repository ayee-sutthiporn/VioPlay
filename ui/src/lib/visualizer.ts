// The ways the music player draws a track's sound, and their colours.
import { BANDS, WAVE, settle, type Waves, pictureAt } from "./bars";

export const styles = [
  ["bars", "แท่ง"], ["mirror", "แท่งสองด้าน"], ["line", "คลื่นเส้น"], ["circle", "วงกลมรอบปก"], ["track", "รูปคลื่นทั้งเพลง"], ["off", "ปิดคลื่น"],
] as const;
export type Style = (typeof styles)[number][0];

export const colours = [
  { id: "cover", name: "ตามปกเพลง", stops: ["#ff9d7a", "#b6a0ff"] }, // replaced by the colours of the cover
  { id: "purple", name: "ม่วง", stops: ["#7c5cff", "#b98cff"] },
  { id: "blue", name: "น้ำเงิน", stops: ["#3b82f6", "#7dd3fc"] },
  { id: "green", name: "เขียว", stops: ["#10b981", "#86efac"] },
  { id: "orange", name: "ส้ม", stops: ["#f97316", "#fcd34d"] },
  { id: "pink", name: "ชมพู", stops: ["#ec4899", "#f9a8d4"] },
  { id: "rainbow", name: "ไล่สี", stops: ["#f472b6", "#a78bfa", "#60a5fa", "#34d399"] },
] as const;
export type Colour = (typeof colours)[number]["id"];

/** What was chosen before, if it is still on offer. */
export const known = <T extends string>(value: string | null, offered: readonly T[], otherwise: T): T =>
  offered.includes(value as T) ? (value as T) : otherwise;

/** The outline squeezed or stretched to `count` points, keeping the loudest of each stretch. */
export function resample(peaks: ArrayLike<number>, count: number): number[] {
  if (!peaks.length) return [];
  return Array.from({ length: count }, (_, i) => {
    const from = Math.floor((i * peaks.length) / count);
    const to = Math.max(from + 1, Math.floor(((i + 1) * peaks.length) / count));
    let top = 0;
    for (let at = from; at < to; at++) top = Math.max(top, peaks[at]);
    return top;
  });
}

/** What moves between one frame and the next; kept while paused, so that the waves sink instead of vanishing. */
export interface Motion { heights: number[]; shape: number[]; swing: number }
export const atRest = (): Motion => ({ heights: new Array(BANDS).fill(0), shape: new Array(WAVE).fill(128), swing: 0 });

export function advance(motion: Motion, data: Waves | null, ms: number, playing: boolean, seconds: number): Motion {
  const bars = playing && data ? pictureAt(data.bars, ms) : undefined;
  const wave = playing && data ? pictureAt(data.wave, ms, WAVE) : undefined;
  return {
    heights: settle(motion.heights, bars, seconds),
    shape: wave ? Array.from(wave) : motion.shape,
    swing: wave ? 1 : Math.max(0, motion.swing - seconds * 2.5),
  };
}

export const moving = (motion: Motion) => motion.swing > 0 || motion.heights.some((h) => h > 0);

export interface Scene { style: Style; colour: Colour; motion: Motion; peaks: Uint8Array | null; played: number; tint: readonly string[] }

export function paint(canvas: HTMLCanvasElement, { style, colour, motion, peaks, played, tint }: Scene) {
  const scale = window.devicePixelRatio;
  const width = Math.round(canvas.clientWidth * scale), height = Math.round(canvas.clientHeight * scale);
  if (canvas.width !== width || canvas.height !== height) [canvas.width, canvas.height] = [width, height];
  const pen = canvas.getContext("2d")!;
  pen.clearRect(0, 0, width, height);
  if (!width || !height) return;

  const stops: readonly string[] = colour === "cover" ? tint : (colours.find((c) => c.id === colour) ?? colours[0]).stops;
  // the mixed colours run across, the single ones from the foot upwards
  const shade = colour === "rainbow" || colour === "cover" ? pen.createLinearGradient(0, 0, width, 0) : pen.createLinearGradient(0, height, 0, 0);
  stops.forEach((stop, i) => shade.addColorStop(i / (stops.length - 1), stop));
  pen.fillStyle = pen.strokeStyle = shade;

  if (style === "bars" || style === "mirror") {
    const slot = width / motion.heights.length;
    motion.heights.forEach((level, i) => {
      const tall = Math.max(2 * scale, (level / 255) * height);
      pen.fillRect(i * slot + slot * 0.18, style === "bars" ? height - tall : (height - tall) / 2, slot * 0.64, tall);
    });
  } else if (style === "line") {
    pen.lineWidth = 2 * scale;
    pen.lineJoin = "round";
    pen.beginPath();
    motion.shape.forEach((value, i) => {
      const x = (i / (motion.shape.length - 1)) * width;
      const y = height / 2 - ((value - 128) / 128) * motion.swing * (height / 2 - scale);
      if (i) pen.lineTo(x, y);
      else pen.moveTo(x, y);
    });
    pen.stroke();
  } else if (style === "circle") {
    // the cover sits in the middle; the bars go round it, the same on both sides
    const around = [...motion.heights, ...[...motion.heights].reverse()];
    const half = Math.min(width, height) / 2, inner = half * 0.64;
    pen.lineWidth = Math.max(1, (Math.PI * 2 * inner) / around.length * 0.6);
    pen.lineCap = "round";
    pen.beginPath();
    around.forEach((level, i) => {
      const angle = ((i + 0.5) / around.length) * Math.PI * 2 - Math.PI / 2;
      const outer = inner + Math.max(scale, (level / 255) * (half - inner - pen.lineWidth));
      pen.moveTo(width / 2 + Math.cos(angle) * inner, height / 2 + Math.sin(angle) * inner);
      pen.lineTo(width / 2 + Math.cos(angle) * outer, height / 2 + Math.sin(angle) * outer);
    });
    pen.stroke();
  } else if (style === "track") {
    const step = 3 * scale;
    const outline = resample(peaks ?? [], Math.floor(width / step));
    if (!outline.length) return void pen.fillRect(0, height / 2 - scale, width * played, 2 * scale);
    const slot = width / outline.length;
    outline.forEach((level, i) => {
      const tall = Math.max(2 * scale, (level / 255) * height);
      pen.fillStyle = (i + 0.5) / outline.length <= played ? shade : "rgba(255, 255, 255, 0.22)";
      pen.fillRect(i * slot, (height - tall) / 2, slot * 0.66, tall);
    });
  }
}
