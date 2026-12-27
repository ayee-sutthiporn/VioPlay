<script lang="ts">
  import { tick } from "svelte";
  import { open } from "@tauri-apps/plugin-dialog";
  import { emptyPage, send, type Card, type Page } from "./api";
  import { chips, sections } from "./sections";
  import Cards from "./Cards.svelte";

  let { hidden, onPlay, onSettings, onOpenFile }:
    { hidden: boolean; onPlay: (path: string) => void; onSettings: () => void; onOpenFile: () => void } = $props();
  let page = $state<Page>(emptyPage);
  let filter = $state<string | null>(null);
  let openKey = $state<string | null>(null);
  let lengths = $state<Record<string, number | null>>({});
  let scroller: HTMLElement;
  const scrolled: Record<string, number> = {};
  const series = $derived(page.cards.find((c) => c.key === openKey) ?? null);

  export async function reload() {
    page = (await send("get_library")) as Page;
    if (filter !== null && !chips(page.cards).some(([, f]) => f === filter)) filter = null;
    readLengths(page.cards.filter((c) => !c.series).map((c) => c.videos[0].path));
  }
  export function back() { openKey = null; }

  // a few at a time, so the first cards get their time without waiting for the whole folder
  async function readLengths(paths: string[]) {
    const missing = paths.filter((p) => !(p in lengths));
    for (let i = 0; i < missing.length; i += 20) {
      const batch = missing.slice(i, i + 20);
      const found = (await send("lengths", { paths: batch })) as (number | null)[];
      batch.forEach((path, n) => (lengths[path] = found[n]));
    }
  }

  async function choose(next: string | null) {
    scrolled[filter ?? "*"] = scroller.scrollTop;
    filter = next;
    openKey = null;
    await tick();
    scroller.scrollTop = scrolled[next ?? "*"] ?? 0;
  }

  async function pickFolder() {
    const path = await open({ directory: true, defaultPath: page.folder });
    if (typeof path === "string") { await send("set_main_folder", { path }); await reload(); }
  }

  const tile = (card: Card) => ({
    key: card.series ? card.key : card.videos[0].path,
    title: card.title,
    note: card.series ? `${card.videos.length} ตอน` : "",
    progress: card.series ? card.progress.filter((p) => p >= 0.95).length / card.videos.length : card.progress[0],
    pick: () => {
      if (!card.series) return onPlay(card.videos[0].path);
      openKey = card.key;
      readLengths(card.videos.map((v) => v.path));
    },
  });
  const episodes = (card: Card) =>
    card.videos.map((v, i) => ({ key: v.path, title: v.title, note: "", progress: card.progress[i], pick: () => onPlay(v.path) }));
</script>

<div class={["library", { hidden }]}>
  <header>
    <span class="logo">VioPlay</span>
    <button onclick={pickFolder}>เลือกโฟลเดอร์</button>
    <button onclick={onOpenFile}>เปิดไฟล์</button>
    <button onclick={reload}>สแกนใหม่</button>
    <button onclick={onSettings}>ตั้งค่า</button>
  </header>
  <nav>
    {#each chips(page.cards) as [name, value]}
      <button class={{ chosen: filter === value }} onclick={() => choose(value)}>{name}</button>
    {/each}
    <span class="space"></span>
    <button onclick={() => send("edit_categories", { names: chips(page.cards).map(([, f]) => f).filter(Boolean) })}>แก้หมวด</button>
    <button onclick={reload}>โหลดหมวดใหม่</button>
  </nav>
  {#if page.error}<p class="problem">{page.error}</p>{/if}

  <div class="body">
    <main bind:this={scroller} class={{ hidden: series !== null }}>
      {#if page.missing}<p class="empty">ไม่พบโฟลเดอร์หลัก กด "เลือกโฟลเดอร์"</p>
      {:else if page.folder && page.cards.length === 0}<p class="empty">ยังไม่มีวิดีโอในโฟลเดอร์นี้</p>{/if}
      {#each sections(page.cards, filter) as section (section.title)}
        {#if section.title}<h2>{section.title}</h2>{/if}
        <Cards tiles={section.cards.map(tile)} {lengths} slide={section.title !== null} />
      {/each}
    </main>
    {#if series}
      <main>
        <h2><button onclick={back}>‹ กลับ</button> {series.title}</h2>
        <Cards tiles={episodes(series)} {lengths} slide={false} />
      </main>
    {/if}
  </div>
</div>

<style>
  .library { position: fixed; inset: 0; display: flex; flex-direction: column; padding: 0 32px; background: #12101f; color-scheme: dark; }
  /* hidden, not removed: the page stays where it was scrolled to */
  .hidden { visibility: hidden; }
  header, nav { display: flex; flex-wrap: wrap; align-items: center; gap: 8px; padding: 12px 0 0; }
  .logo { flex: 1; font-size: 22px; font-weight: 600; }
  .space { flex: 1; }
  header button, nav button, h2 button { border: 0; border-radius: 16px; padding: 7px 16px; color: #fff; background: #26223f; cursor: pointer; }
  nav button.chosen { background: #7c5cff; }
  .body { position: relative; flex: 1; margin-top: 12px; }
  main { position: absolute; inset: 0; overflow-y: auto; padding-bottom: 24px; }
  h2 { margin: 12px 0 10px; font-size: 18px; }
  .empty { margin-top: 20vh; text-align: center; opacity: 0.7; }
  .problem { color: #ffb4b4; }
</style>
