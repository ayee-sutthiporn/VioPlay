// The playlists of this window, and which of them the song list shows ("" is the queue being played).
import { listen } from "@tauri-apps/api/event";
import { open } from "@tauri-apps/plugin-dialog";
import { send } from "./api";
import { t } from "./i18n.svelte";
import { audios } from "./media";

export interface Song { path: string; name: string }
export interface Playlist { name: string; songs: Song[] }
export const playlists = $state({ all: [] as Playlist[], tab: "" });

async function load() {
  playlists.all = (await send("get_playlists")) as Playlist[];
  if (!playlists.all.some((l) => l.name === playlists.tab)) playlists.tab = "";
}

/** Reads the playlists and follows the changes made in either window. Answers how to stop. */
export function watchPlaylists(): () => void {
  load();
  const stop = listen("playlists-changed", load);
  return () => stop.then((off) => off());
}

export async function chooseSongs(name: string) {
  const paths = await open({ multiple: true, filters: [{ name: t("เพลง"), extensions: audios }] });
  if (paths) await send("playlist_add", { name, paths });
}
