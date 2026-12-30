<script lang="ts">
  import { t } from "./i18n.svelte";
  import { clock } from "./api";
  import Icon from "./Icon.svelte";
  import Thumb from "./Thumb.svelte";

  export interface Tile { key: string; video: string; title: string; note: string; progress: number; picture?: string | null; about?: string; place?: number; play?: () => void; pick: () => void; menu: (e: MouseEvent) => void }
  // `tall` makes the cards the shape of a poster
  let { tiles, lengths, slide, tall = false }:
    { tiles: Tile[]; lengths: Record<string, number | null>; slide: boolean; tall?: boolean } = $props();
  let row: HTMLElement;
  const move = (direction: number) => row.scrollBy({ left: direction * Math.max(row.clientWidth - 120, 120), behavior: "smooth" });
</script>

<div class="block">
  <div class={["cards", { slide, tall }]} bind:this={row}>
    {#each tiles as tile (tile.key)}
      <div class="tile">
      <button class="card" title={tile.title} onclick={tile.pick}
              oncontextmenu={(e) => { e.preventDefault(); tile.menu(e); }}>
        <span class="picture">
          <span class="play"><Icon name="play" size={34} /></span>
          {#if tile.picture}<img class="thumb" src={tile.picture} alt="" />{:else}<Thumb path={tile.video} />{/if}
          {#if tile.place}<span class={["place", { top: tile.place <= 3 }]}>{tile.place}</span>{/if}
          <span class="note">{tile.note || (lengths[tile.key] ? clock(lengths[tile.key]!) : "")}</span>
          {#if tile.progress > 0}<span class="progress" style:width="{tile.progress * 100}%"></span>{/if}
        </span>
        <span class="title">{tile.title}</span>
        {#if tile.about}<span class="about">{tile.about}</span>{/if}
      </button>
      <!-- beside the card, not in it: a button cannot hold another -->
      {#if tile.play}<button class="go" title={t("เล่น")} aria-label={t("เล่น")} onclick={tile.play}><Icon name="play" size={24} /></button>{/if}
      </div>
    {/each}
  </div>
  {#if slide}
    <button class="arrow left" title={t("เลื่อนซ้าย")} onclick={() => move(-1)}><Icon name="left" /></button>
    <button class="arrow right" title={t("เลื่อนขวา")} onclick={() => move(1)}><Icon name="right" /></button>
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
  .tile { position: relative; align-self: start; }
  .go { position: absolute; top: 38px; left: calc(50% - 24px); width: 48px; height: 48px; display: grid; place-items: center; padding: 0;
        border: 0; border-radius: 24px; color: #fff; background: #7c5cffe6; cursor: pointer; opacity: 0; }
  .tile:hover .go, .go:focus-visible { opacity: 1; }
  .tall .go { top: 96px; }
  .tall .card { width: 160px; }
  .tall .picture { height: 240px; border-radius: 14px; }
  .card:hover .picture { outline: 2px solid #7c5cff; outline-offset: -2px; }
  .play { position: absolute; inset: 0; display: grid; place-items: center; opacity: 0.55; }
  .card:hover .picture :global(.thumb) { opacity: 0.85; }
  .place { position: absolute; left: 8px; top: 8px; z-index: 1; min-width: 28px; box-sizing: border-box; padding: 2px 8px; border-radius: 10px; background: #000d; font-size: 15px; font-weight: 700; text-align: center; }
  .place.top { color: #201a02; background: #fbbf24; }
  .note { position: absolute; right: 10px; bottom: 10px; padding: 2px 8px; border-radius: 10px; background: #000c; font-size: 12px; font-weight: 500; }
  .note:empty { display: none; }
  .progress { position: absolute; left: 0; bottom: 0; height: 4px; background: #7c5cff; }
  .title { display: block; margin-top: 8px; font-size: 13px; font-weight: 500; overflow: hidden; white-space: nowrap; text-overflow: ellipsis; }
  img.thumb { position: absolute; inset: 0; width: 100%; height: 100%; object-fit: cover; }
  .about { display: block; font-size: 12px; opacity: 0.65; }
  .arrow { position: absolute; top: 45%; width: 36px; height: 36px; border: 1px solid #fff4; border-radius: 18px; color: #fff;
           background: #101018d0; display: grid; place-items: center; padding: 0; cursor: pointer; opacity: 0; }
  .block:hover .arrow { opacity: 1; }
  .left { left: 4px; }
  .right { right: 4px; }
</style>
