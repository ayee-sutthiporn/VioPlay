/** An SVG path of thin bars about the middle line, one unit wide each and 100 high, for levels of 0 to 255. */
export function barsPath(levels: ArrayLike<number>): string {
  let path = "";
  for (let i = 0; i < levels.length; i++) {
    const tall = Math.max(3, Math.round((levels[i] / 255) * 100));
    path += `M${i} ${50 - tall / 2}h.6v${tall}h-.6z`;
  }
  return path;
}
