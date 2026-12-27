<script lang="ts">
  import { clock, send } from "./api";
  import { secondAt } from "./preview";

  let { time, length, title, chapters }: { time: number; length: number; title: string; chapters: number[] } = $props();
  let dragged = $state<number | null>(null);
  let hover = $state<{ x: number; ms: number } | null>(null);
  let shown = $state<{ ms: number; url: string } | null>(null);
  const position = $derived(dragged ?? time);
  const value = (e: Event) => Number((e.currentTarget as HTMLInputElement).value);
  const pictures = new Map<number, string>();
  let asking = false;

  const film = $derived(title); // the prop is re-read on every player update; this changes only with the film

  $effect(() => {
    film; // another film, other pictures
    pictures.clear();
    shown = null;
  });

  // one request at a time, always for where the pointer is now
  async function load() {
    if (asking) return;
    asking = true;
    while (hover && shown?.ms !== hover.ms) {
      const ms = hover.ms;
      const atMs = Math.max(0, Math.min(ms, length - 1000)); // there is no frame at the very end
      const url = pictures.get(ms) ?? ((await send("preview", { atMs })) as string | null);
      if (url === null) {
        if (hover?.ms === ms) break;
        continue;
      }
      pictures.set(ms, url);
      shown = { ms, url };
    }
    asking = false;
  }

  function point(e: PointerEvent) {
    if (!length) return;
    const bar = (e.currentTarget as HTMLElement).getBoundingClientRect();
    const x = e.clientX - bar.left;
    hover = { x: Math.min(bar.width - 84, Math.max(84, x)), ms: secondAt(x, bar.width, length) };
    load();
  }

  function seek(e: Event) {
    send("seek_to", { ms: value(e) });
    dragged = null;
    (e.currentTarget as HTMLElement).blur();
  }
</script>

<div class="seek">
  {#if hover}
    <div class="preview" style:left="{hover.x}px">
      <!-- a picture of another second is dimmed until the right one arrives -->
      {#if shown}<img src={shown.url} alt="" class={{ stale: shown.ms !== hover.ms }} />{/if}
      <span>{clock(hover.ms)}</span>
    </div>
  {/if}
  {#each chapters as at}
    {#if at > 0 && at < length}<i style:left="calc(6.5px + (100% - 13px) * {at / length})"></i>{/if}
  {/each}
  <input type="range" min="0" max={Math.max(1, length)} value={position}
         style:--fill="{(position / Math.max(1, length)) * 100}%"
         onpointermove={point} onpointerleave={() => (hover = null)}
         oninput={(e) => (dragged = value(e))} onchange={seek} />
</div>

<style>
  .seek { position: relative; flex: 1; display: flex; }
  input { flex: 1; }
  i { position: absolute; top: 3px; width: 2px; height: 11px; margin-left: -1px; background: #fffa; pointer-events: none; }
  .preview { position: absolute; bottom: 24px; transform: translateX(-50%); display: flex; flex-direction: column;
             align-items: center; gap: 4px; pointer-events: none; }
  img { width: 160px; border-radius: 10px; border: 2px solid #7c5cff; }
  img.stale { opacity: 0.35; }
  span { padding: 1px 8px; border-radius: 8px; background: #000d; font-size: 12px; font-variant-numeric: tabular-nums; }
</style>
