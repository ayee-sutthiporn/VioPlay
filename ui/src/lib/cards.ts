import { send } from "./api";

const known = new Map<string, Promise<string | null>>();
let last: Promise<unknown> = Promise.resolve();

/** One picture at a time, each asked for once. */
export function cardPicture(path: string): Promise<string | null> {
  let found = known.get(path);
  if (!found) {
    found = last.then(() => send("picture", { path }) as Promise<string | null>).catch(() => null)
      .then((url) => (url === null && known.delete(path), url));
    last = found;
    known.set(path, found);
  }
  return found;
}

/** Calls `show` when the element comes into sight. */
export function onSight(element: HTMLElement, show: () => void) {
  const watcher = new IntersectionObserver((seen) => {
    if (seen.some((s) => s.isIntersecting)) {
      watcher.disconnect();
      show();
    }
  }, { rootMargin: "200px" });
  watcher.observe(element);
  return () => watcher.disconnect();
}
