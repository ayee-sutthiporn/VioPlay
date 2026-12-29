import type { Groups } from "./genres";

/** What TMDB says about a card. */
export interface Film {
  id: number; tv: boolean; title: string; overview: string; year: number | null; rating: number;
  poster: string | null; backdrop: string | null; genres: number[]; picture?: string | null; groups?: Groups;
}

export const tmdbLanguage = (lang: string) => ({ th: "th-TH", zh: "zh-CN" })[lang] ?? "en-US";

/** The line under a card: the year and the score, what there is of them. */
export function about(film: Film): string {
  return [film.year, film.rating > 0 ? `★ ${film.rating.toFixed(1)}` : null].filter(Boolean).join(" · ");
}

/** What TMDB says about the people and length of one film. */
export interface Details { runtime: number | null; genres: string[]; directors: string[]; cast: { name: string; role: string; photo: string | null }[] }

const done = 0.95;

/** The episode to play next: the furthest one half watched, else the first not finished, else from the start. */
export function resumeAt(progress: number[]): number {
  const half = progress.reduce((found, p, i) => (p > 0 && p < done ? i : found), -1);
  if (half >= 0) return half;
  return Math.max(0, progress.findIndex((p) => p < done));
}
