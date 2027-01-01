// The colours of the music player, taken from the song's cover.

export type Tint = [string, string, string];
/** For a song with no cover, or a cover with no colour in it. */
export const plain: Tint = ["#a78bfa", "#60a5fa", "#2dd4bf"];

const BUCKETS = 12;

/** The three strongest hues of a picture given as RGBA bytes, brightened so that they show on the dark page. */
export function tints(pixels: ArrayLike<number>): Tint {
  const weight = new Array<number>(BUCKETS).fill(0);
  const hues = new Array<number>(BUCKETS).fill(0);
  for (let i = 0; i + 3 < pixels.length; i += 4) {
    const r = pixels[i], g = pixels[i + 1], b = pixels[i + 2];
    const top = Math.max(r, g, b), spread = top - Math.min(r, g, b);
    // greys and near blacks have no hue to speak of
    if (spread < 30 || top < 50) continue;
    const sixth = top === r ? ((g - b) / spread + 6) % 6 : top === g ? (b - r) / spread + 2 : (r - g) / spread + 4;
    const hue = sixth * 60;
    const at = Math.floor(hue / (360 / BUCKETS)) % BUCKETS;
    weight[at] += spread;
    hues[at] += hue * spread;
  }
  const strong = weight.map((w, i) => [w, i]).filter(([w]) => w > 0).sort((a, b) => b[0] - a[0]);
  // a few stray pixels are not the colour of the cover
  const kept = strong.filter(([w]) => w >= strong[0][0] * 0.08).slice(0, 3).map(([w, i]) => Math.round(hues[i] / w));
  if (!kept.length) return plain;
  // a cover of one or two colours gets neighbours of the strongest
  while (kept.length < 3) kept.push((kept[0] + kept.length * 35) % 360);
  return kept.map((hue) => `hsl(${hue}, 80%, 68%)`) as Tint;
}

export function tintOf(cover: string): Promise<Tint> {
  return new Promise((done) => {
    const picture = new Image();
    picture.onload = () => {
      const canvas = document.createElement("canvas");
      canvas.width = canvas.height = 32;
      const pen = canvas.getContext("2d")!;
      pen.drawImage(picture, 0, 0, 32, 32);
      done(tints(pen.getImageData(0, 0, 32, 32).data));
    };
    picture.onerror = () => done(plain);
    picture.src = cover;
  });
}
