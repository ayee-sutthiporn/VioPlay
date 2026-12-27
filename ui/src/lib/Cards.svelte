<script lang="ts">
  import { clock } from "./api";

  export interface Tile { key: string; title: string; note: string; progress: number; pick: () => void }
  let { tiles, lengths, slide }: { tiles: Tile[]; lengths: Record<string, number | null>; slide: boolean } = $props();
  let row: HTMLElement;
  const move = (direction: number) => row.scrollBy({ left: direction * Math.max(row.clientWidth - 120, 120), behavior: "smooth" });
</script>

<div class="block">
  <div class={["cards", { slide }]} bind:this={row}>
    {#each tiles as tile (tile.key)}
      <button class="card" title={tile.title} onclick={tile.pick}>
        <span class="picture">
          <span class="play">▶</span>
          <span class="note">{tile.note || (lengths[tile.key] ? clock(lengths[tile.key]!) : "")}</span>
          {#if tile.progress > 0}<span class="progress" style:width="{tile.progress * 100}%"></span>{/if}
        </span>
        <span class="title">{tile.title}</span>
      </button>
    {/each}
  </div>
  {#if slide}
    <button class="arrow left" title="เลื่อนซ้าย" onclick={() => move(-1)}>‹</button>
    <button class="arrow right" title="เลื่อนขวา" onclick={() => move(1)}>›</button>
  {/if}
</div>

<style>
  .block { position: relative; }
  .cards { display: flex; flex-wrap: wrap; gap: 12px; }
  /* two rows, then on to the side */
  .cards.slide { display: grid; grid-auto-flow: column; grid-template-rows: repeat(2, auto); justify-content: start;
                 overflow-x: auto; scrollbar-width: none; }
  .card { width: 220px; padding: 0; border: 0; background: transparent; color: #fff; text-align: left; cursor: pointer; }
  .picture { position: relative; display: block; height: 124px; border-radius: 20px; overflow: hidden;
             background: linear-gradient(135deg, #2b2752, #1a1a2b); }
  .card:hover .picture { outline: 2px solid #7c5cff; outline-offset: -2px; }
  .play { position: absolute; inset: 0; display: grid; place-items: center; font-size: 30px; opacity: 0.6; }
  .note { position: absolute; right: 10px; bottom: 10px; padding: 2px 8px; border-radius: 10px; background: #000c; font-size: 12px; }
  .note:empty { display: none; }
  .progress { position: absolute; left: 0; bottom: 0; height: 4px; background: #7c5cff; }
  .title { display: block; margin-top: 6px; overflow: hidden; white-space: nowrap; text-overflow: ellipsis; }
  .arrow { position: absolute; top: 45%; width: 36px; height: 36px; border: 1px solid #fff4; border-radius: 18px; color: #fff;
           background: #101018d0; font-size: 22px; cursor: pointer; opacity: 0; }
  .block:hover .arrow { opacity: 1; }
  .left { left: 4px; }
  .right { right: 4px; }
</style>
