<script lang="ts">
  import { clock, send, type Snapshot } from "./api";

  let { view, bottom }: { view: Snapshot; bottom: number } = $props();
  let lengths = $state<(number | null)[]>([]);
  let width = $state<number | null>(null);
  let list: HTMLElement;
  const shown = $derived(width ?? view.playlist_width);
  const current = $derived(view.playlist.findIndex((i) => i.current));
  // read lengths again only when the folder's files change, not on every snapshot
  const names = $derived(view.playlist.map((i) => i.name).join("\n"));

  $effect(() => {
    names;
    lengths = [];
    send("durations").then((found) => (lengths = found as (number | null)[]));
  });
  $effect(() => {
    if (current >= 0) list?.children[current]?.scrollIntoView({ block: "nearest" });
  });

  function down(e: PointerEvent) {
    (e.currentTarget as HTMLElement).setPointerCapture(e.pointerId);
    width = shown;
  }
  function move(e: PointerEvent) {
    if (width !== null) width = Math.min(640, Math.max(240, window.innerWidth - e.clientX));
  }
  function up() {
    if (width === null) return;
    send("set_playlist", { open: true, width });
    setTimeout(() => (width = null), 400); // until a snapshot carries the new width
  }
</script>

<aside style:width="{shown}px" style:bottom="{bottom}px">
  <div class="grip" role="separator" onpointerdown={down} onpointermove={move} onpointerup={up}></div>
  <div class="list" bind:this={list}>
    {#each view.playlist as item, index}
      <button class={{ current: item.current }} onclick={(e) => { send("step", { offset: index - current }); e.currentTarget.blur(); }}>
        <span class="order">{index + 1}.</span>
        <span class="name">{item.name}</span>
        <span class="length">{lengths[index] ? clock(lengths[index]!) : ""}</span>
      </button>
    {/each}
  </div>
</aside>

<style>
  aside { position: fixed; z-index: 2; top: var(--top, 32px); right: 0; display: flex; background: rgba(20, 18, 40, 0.9); }
  .grip { width: 6px; cursor: ew-resize; }
  .list { flex: 1; overflow-y: auto; padding: 10px 8px; color-scheme: dark; }
  button { display: flex; width: 100%; gap: 8px; padding: 8px; border: 0; border-radius: 10px; color: #fff;
           background: transparent; text-align: left; cursor: pointer; }
  button:hover { background: rgba(255, 255, 255, 0.1); }
  button.current { background: rgba(124, 92, 255, 0.4); }
  .name { flex: 1; overflow-wrap: anywhere; }
  .length, .order { opacity: 0.7; font-variant-numeric: tabular-nums; }
</style>
