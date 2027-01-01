// What a row of the song list shows of its song, the small cover and the waveform. Read only for the rows that come
// into view, a few at a time.
import { SvelteMap } from "svelte/reactivity";
import { send } from "./api";

function lazily(command: string, atOnce: number) {
  const known = new SvelteMap<string, string | null>();
  const asked = new Set<string>();
  const waiting: string[] = [];
  let reading = 0;

  function next() {
    while (reading < atOnce && waiting.length) {
      // the one asked last is the one on screen now
      const path = waiting.pop()!;
      reading++;
      send(command, { path })
        .then((found) => known.set(path, found as string | null))
        .catch(() => asked.delete(path))
        .finally(() => { reading--; next(); });
    }
  }

  /** For `{@attach}` on a row: wanted once the row shows. */
  const wanted = (path: string) => (row: Element) => {
    if (!path || asked.has(path)) return;
    const watch = new IntersectionObserver(([seen]) => {
      if (!seen.isIntersecting) return;
      watch.disconnect();
      if (asked.has(path)) return;
      asked.add(path);
      waiting.push(path);
      next();
    });
    watch.observe(row);
    return () => watch.disconnect();
  };

  return { known, wanted };
}

export const covers = lazily("track_thumb", 3);
export const outlines = lazily("track_outline", 2);
