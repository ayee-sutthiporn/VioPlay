<script lang="ts">
  import { tick } from "svelte";
  import { open } from "@tauri-apps/plugin-dialog";
  import { emptyPage, send, type Card, type Page } from "./api";
  import { chips, sections } from "./sections";
  import Cards from "./Cards.svelte";
  import Icon from "./Icon.svelte";
  import CardMenu, { type Target } from "./CardMenu.svelte";
  import SubtitleDialog from "./SubtitleDialog.svelte";

  let { hidden, onPlay, onSettings, onOpenFile }:
    { hidden: boolean; onPlay: (path: string) => void; onSettings: () => void; onOpenFile: () => void } = $props();
  let page = $state<Page>(emptyPage);
  let filter = $state<string | null>(null);
  let openKey = $state<string | null>(null);
  let lengths = $state<Record<string, number | null>>({});
  let scroller: HTMLElement;
  const scrolled: Record<string, number> = {};
  let menu = $state<Target | null>(null);
  let subtitling = $state<{ path: string; title: string } | null>(null);
  let working = $state<string | null>(null); // what the AI is doing
  let problem = $state<string | null>(null);
  let stop = false;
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

  // moving a film away is only offered with Ctrl+Shift held, so the usual menu gives nothing away
  const at = (e: MouseEvent) => ({ x: e.clientX, y: e.clientY, offer: e.ctrlKey && e.shiftKey });
  const tile = (card: Card) => ({
    key: card.series ? card.key : card.videos[0].path,
    video: card.videos[0].path,
    title: card.title,
    note: card.series ? `${card.videos.length} ตอน` : "",
    progress: card.series ? card.progress.filter((p) => p >= 0.95).length / card.videos.length : card.progress[0],
    menu: (e: MouseEvent) =>
      (menu = { key: card.key, title: card.title, named: card.named, fileTitle: card.file_title, card, ...at(e),
               paths: card.videos.map((v) => v.path) }),
    pick: () => {
      if (!card.series) return onPlay(card.videos[0].path);
      openKey = card.key;
      readLengths(card.videos.map((v) => v.path));
    },
  });
  const episodes = (card: Card) =>
    card.videos.map((v, i) => {
      const file = v.path.replace(/^.*[\\/]/, "").replace(/\.[^.]*$/, "");
      return { key: v.path, video: v.path, title: v.title, note: "", progress: card.progress[i], pick: () => onPlay(v.path),
               menu: (e: MouseEvent) =>
                 (menu = { key: v.path, title: v.title, named: v.title !== file, fileTitle: file, card: null, ...at(e), paths: [v.path] }) };
    });

  async function putAway(key: string, paths: string[]) {
    problem = null;
    try {
      await send("put_away", { key, paths });
    } catch (e) {
      problem = String(e);
    }
    await reload();
  }

  type Item = { key: string; name: string };
  /** Asks about a few cards at a time and shows each batch as it comes, so stopping loses nothing. */
  async function inBatches(label: string, items: Item[], size: number, command: string, args: Record<string, unknown>) {
    if (working !== null) return;
    problem = null;
    stop = false;
    if (!items.length) { problem = "ไม่มีการ์ดที่ต้องทำ"; return; }
    for (let done = 0; done < items.length && !stop; done += size) {
      working = `${label} ${done}/${items.length}…`;
      try {
        await send(command, { items: items.slice(done, done + size), ...args });
      } catch (e) {
        problem = String(e);
        break;
      }
      await reload();
    }
    working = null;
  }
  const sortByAi = () =>
    inBatches("AI กำลังแยกหมวด", page.cards.filter((c) => c.category === null).map((c) => ({ key: c.key, name: c.title })), 20,
      "ai_sort", { categories: page.categories });
  // titles are long answers, and a slow model must not run into the request timeout
  const nameByAi = () =>
    inBatches("AI กำลังตั้งชื่อ", page.cards.filter((c) => !c.named && !c.hidden).map((c) => ({ key: c.key, name: c.file_title })), 3,
      "ai_name", { replace: false });
</script>

<div class={["library", { hidden }]}>
  <header>
    <span class="logo">VioPlay</span>
    <button onclick={pickFolder}><Icon name="folder" size={18} />เลือกโฟลเดอร์</button>
    <button onclick={onOpenFile}><Icon name="film" size={18} />เปิดไฟล์</button>
    <button onclick={reload}><Icon name="refresh" size={18} />สแกนใหม่</button>
    <button onclick={onSettings}><Icon name="gear" size={18} />ตั้งค่า</button>
  </header>
  <nav>
    {#each chips(page.cards) as [name, value]}
      <button class={{ chosen: filter === value }} onclick={() => choose(value)}>{name}</button>
    {/each}
    <span class="space"></span>
    {#if working}
      <span class="working">{working}</span><button onclick={() => (stop = true)}>หยุด</button>
    {:else}
      <button onclick={sortByAi}>AI แยกหมวด</button><button onclick={nameByAi}>AI ตั้งชื่อ</button>
    {/if}
    <button onclick={() => send("edit_categories", { names: chips(page.cards).map(([, f]) => f).filter(Boolean) })}><Icon name="edit" size={18} />แก้หมวด</button>
    <button onclick={reload}><Icon name="refresh" size={18} />โหลดหมวดใหม่</button>
  </nav>
  {#if page.error}<p class="problem">{page.error}</p>{/if}
  {#if problem}<p class="problem">{problem}</p>{/if}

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
        <h2><button onclick={back}><Icon name="left" size={18} />กลับ</button> {series.title}</h2>
        <Cards tiles={episodes(series)} {lengths} slide={false} />
      </main>
    {/if}
  </div>
  {#if menu}
    <CardMenu target={menu} categories={page.categories} onClose={() => (menu = null)} onChanged={reload}
              onPutAway={() => menu && putAway(menu.key, menu.paths)}
              onSubtitle={() => menu && (subtitling = { path: menu.paths[0], title: menu.title })}
              onAiName={() => menu && inBatches("AI กำลังตั้งชื่อ", [{ key: menu.key, name: menu.fileTitle }], 1, "ai_name", { replace: true })} />
  {/if}
  {#if subtitling}<SubtitleDialog {...subtitling} onClose={() => (subtitling = null)} />{/if}
</div>

<style>
  .library { position: fixed; inset: 0; display: flex; flex-direction: column; padding: 0 32px; background: #12101f; color-scheme: dark; }
  /* hidden, not removed: the page stays where it was scrolled to */
  .hidden { visibility: hidden; }
  header, nav { display: flex; flex-wrap: wrap; align-items: center; gap: 8px; padding: 12px 0 0; }
  .logo { flex: 1; font-size: 24px; font-weight: 700; letter-spacing: -0.01em; }
  .space { flex: 1; }
  .working { font-size: 13px; opacity: 0.8; }
  header button, nav button, h2 button { display: inline-flex; align-items: center; gap: 6px; height: 34px; border: 0; border-radius: 17px; padding: 0 16px; color: #fff; background: #26223f; cursor: pointer; }
  nav button.chosen { background: #7c5cff; }
  .body { position: relative; flex: 1; margin-top: 12px; }
  main { position: absolute; inset: 0; overflow-y: auto; padding-bottom: 24px; }
  h2 { display: flex; align-items: center; gap: 10px; margin: 16px 0 12px; font-size: 17px; font-weight: 600; }
  .empty { margin-top: 20vh; text-align: center; opacity: 0.7; }
  .problem { color: #ffb4b4; }
</style>
