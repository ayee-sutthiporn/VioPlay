<script lang="ts">
  // The page of the song list's own window: the list, its edges to resize it by, and the player's keys.
  import { onMount } from "svelte";
  import { emitTo, listen } from "@tauri-apps/api/event";
  import { getCurrentWindow } from "@tauri-apps/api/window";
  import { empty, send, type Settings, type Snapshot, hear } from "./api";
  import { setLanguage } from "./i18n.svelte";
  import { action } from "./keys";
  import SongList from "./SongList.svelte";
  import { plain, tintOf, type Tint } from "./tint";
  import type { TrackInfo } from "./api";

  let view = $state<Snapshot>(empty);
  let step = 5;
  const edges = ["North", "South", "East", "West", "NorthEast", "NorthWest", "SouthEast", "SouthWest"] as const;

  const path = $derived(view.path);
  let tint = $state.raw<Tint>(plain);
  // the same colours as the player's
  $effect(() => {
    const song = path;
    if (!song) return;
    send("track_info", { path: song }).then(async (found) => {
      const cover = (found as TrackInfo).cover;
      const next = cover ? await tintOf(cover) : plain;
      if (song === path) tint = next;
    });
  });

  // the language may have been changed since this window was made
  function read() {
    send("get_settings").then((found) => {
      const settings = found as Settings;
      step = settings.seek_step_seconds;
      setLanguage(settings.language);
    });
  }

  function keydown(e: KeyboardEvent) {
    if (e.altKey || e.target instanceof HTMLInputElement) return;
    const found = action(e.code, e.ctrlKey, step);
    if (!found || (e.code.endsWith("Enter") && (e.target as HTMLElement).closest?.("button"))) return;
    const [command, args] = found;
    if (command === "volume_by") send("set_volume", { percent: view.volume + (args.step as number) });
    else if (["toggle", "toggle_mute", "seek_by", "seek_to", "step"].includes(command)) send(command, args);
    else return;
    e.preventDefault();
  }

  onMount(() => {
    read();
    const stop = hear<Snapshot>("snapshot", (found) => (view = found));
    return () => stop.then((off) => off());
  });
</script>

<svelte:window onkeydown={keydown} onfocus={read} oncontextmenu={(e) => e.preventDefault()} />

<div class="window" style:--a={tint[0]}>
  <SongList {view} apart onOpen={() => emitTo("music", "songs-action", "open")} onSettings={() => emitTo("music", "songs-action", "settings")} />
</div>
{#each edges as edge}
  <div class="edge {edge}" role="presentation"
       onpointerdown={(e) => { if (e.button === 0) { e.preventDefault(); getCurrentWindow().startResizeDragging(edge); } }}></div>
{/each}

<style>
  .window { position: fixed; inset: 0; display: flex; flex-direction: column; border: 1px solid #3a365a; background: #14122a; color-scheme: dark; }
  .window :global(.heading) { border-bottom: 1px solid #2c2850; }
  .window :global(.songs) { padding-top: 4px; }
  .edge { position: fixed; z-index: 11; }
  .North, .South { left: 8px; right: 8px; height: 4px; cursor: ns-resize; }
  .East, .West { top: 8px; bottom: 8px; width: 4px; cursor: ew-resize; }
  .North { top: 0; }
  .South { bottom: 0; }
  .East { right: 0; }
  .West { left: 0; }
  .NorthEast, .NorthWest, .SouthEast, .SouthWest { width: 8px; height: 8px; }
  .NorthEast { top: 0; right: 0; cursor: nesw-resize; }
  .NorthWest { top: 0; left: 0; cursor: nwse-resize; }
  .SouthEast { bottom: 0; right: 0; cursor: nwse-resize; }
  .SouthWest { bottom: 0; left: 0; cursor: nesw-resize; }
</style>
