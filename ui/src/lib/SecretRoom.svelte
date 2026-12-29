<script lang="ts">
  import { t } from "./i18n.svelte";
  import { onMount } from "svelte";
  import { send, type Card } from "./api";
  import Cards, { type Tile } from "./Cards.svelte";
  import Icon from "./Icon.svelte";
  import SubtitleDialog from "./SubtitleDialog.svelte";

  let { hidden, onPlay, onLeave }: { hidden: boolean; onPlay: (path: string) => void; onLeave: () => void } = $props();
  let gate = $state<{ password_set: boolean; open: boolean } | null>(null);
  let password = $state("");
  let again = $state("");
  let problem = $state<string | null>(null);
  let busy = $state(false);
  let cards = $state<Card[]>([]);
  let openKey = $state<string | null>(null);
  let lengths = $state<Record<string, number | null>>({});
  // `single` is the film, when the menu is of one film and not a series
  let menu = $state<{ paths: string[]; x: number; y: number; single: string | null; title: string } | null>(null);
  let made = $state(false);
  let subtitling = $state<{ path: string; title: string } | null>(null);
  $effect(() => {
    made = false;
    if (menu?.single) send("subtitle_exists", { path: menu.single }).then((v) => (made = v as boolean));
  });
  const series = $derived(cards.find((c) => c.key === openKey) ?? null);

  onMount(async () => (gate = (await send("secret_state")) as { password_set: boolean; open: boolean }));

  export async function reload() {
    if (!gate?.open) return;
    cards = (await send("secret_cards")) as Card[];
    if (!cards.some((c) => c.key === openKey)) openKey = null;
    readLengths(cards.filter((c) => !c.series).map((c) => c.videos[0].path));
  }
  /** Escape: out of a series first, then out of the room. */
  export function back() {
    if (subtitling) subtitling = null;
    else if (menu) menu = null;
    else if (openKey !== null) openKey = null;
    else onLeave();
  }

  async function readLengths(paths: string[]) {
    const found = (await send("lengths", { paths })) as (number | null)[];
    paths.forEach((path, n) => (lengths[path] = found[n]));
  }

  async function unlock(e: SubmitEvent) {
    e.preventDefault();
    if (busy || !gate) return;
    if (!gate.password_set && password.length < 4) return void (problem = "รหัสต้องมีอย่างน้อย 4 ตัว");
    if (!gate.password_set && password !== again) return void (problem = "รหัสสองช่องไม่ตรงกัน");
    busy = true;
    const right = (await send("secret_unlock", { password })) as boolean;
    busy = false;
    password = again = "";
    if (!right) return void (problem = "รหัสไม่ถูก");
    problem = null;
    gate = { password_set: true, open: true };
    reload();
  }

  async function takeOut(paths: string[]) {
    menu = null;
    problem = null;
    try {
      await send("take_out", { paths });
    } catch (e) {
      problem = String(e);
    }
    reload();
  }

  // put away before there was encryption: the file still carries its own name
  const unencrypted = (path: string) => /\.(mp4|mkv|avi|mov)\.vpd$/i.test(path);
  async function encrypt(paths: string[]) {
    menu = null;
    problem = null;
    try {
      await send("encrypt", { paths });
    } catch (e) {
      problem = String(e);
    }
    reload();
  }

  // put away before there was a hidden folder for them
  const outside = (path: string) => !/[\\/]_vault[\\/]/i.test(path);
  async function stow(paths: string[]) {
    menu = null;
    problem = null;
    try {
      await send("stow_films", { paths });
    } catch (e) {
      problem = String(e);
    }
    reload();
  }

  const tile = (card: Card): Tile => ({
    key: card.key,
    video: card.videos[0].path,
    title: card.title,
    note: card.series ? t("{n} ตอน", { n: card.videos.length }) : "",
    progress: card.series ? card.progress.filter((p) => p >= 0.95).length / card.videos.length : card.progress[0],
    menu: (e) => (menu = { paths: card.videos.map((v) => v.path), x: e.clientX, y: e.clientY, title: card.title,
                           single: card.series ? null : card.videos[0].path }),
    pick: () => {
      if (!card.series) return onPlay(card.videos[0].path);
      openKey = card.key;
      readLengths(card.videos.map((v) => v.path));
    },
  });
  const episodes = (card: Card): Tile[] =>
    card.videos.map((v, i) => ({ key: v.path, video: v.path, title: v.title, note: "", progress: card.progress[i],
                                 pick: () => onPlay(v.path), menu: (e) => (menu = { paths: [v.path], x: e.clientX, y: e.clientY, title: v.title, single: v.path }) }));
  const focus = (input: HTMLInputElement) => input.focus();
</script>

<div class={["room", { hidden }]}>
  <header>
    <button onclick={back}><Icon name="left" size={18} />{t(series ? "กลับ" : "หน้าหลัก")}</button>
    {#if series}<h2>{series.title}</h2>{/if}
  </header>
  {#if gate && !gate.open}
    <form onsubmit={unlock}>
      <b>{t(gate.password_set ? "ใส่รหัสผ่าน" : "ตั้งรหัสผ่าน")}</b>
      <input type="password" autocomplete="off" bind:value={password} {@attach focus} />
      {#if !gate.password_set}<input type="password" autocomplete="off" placeholder={t("พิมพ์อีกครั้ง")} bind:value={again} />{/if}
      {#if problem}<p class="problem">{t(problem)}</p>{/if}
      <button class="main" disabled={busy}>{t("ตกลง")}</button>
    </form>
  {:else if gate}
    {#if problem}<p class="problem">{t(problem)}</p>{/if}
    <main>
      {#if series}<Cards tiles={episodes(series)} {lengths} slide={false} />
      {:else if cards.length}<Cards tiles={cards.map(tile)} {lengths} slide={false} />
      {:else}<p class="empty">{t("ยังไม่มีอะไรเก็บไว้")}</p>{/if}
    </main>
  {/if}
  {#if menu}
    <div class="shade" role="presentation" onpointerdown={() => (menu = null)}></div>
    <div class="menu" style:left="{Math.min(menu.x, window.innerWidth - 236)}px" style:top="{Math.min(menu.y, window.innerHeight - 190)}px">
      {#if menu.single}
        <button onclick={() => { if (menu?.single) subtitling = { path: menu.single, title: menu.title }; menu = null; }}>{t("ให้ AI ทำซับไทย")}</button>
        {#if made}<button onclick={() => { send("subtitle_delete", { path: menu?.single }); menu = null; }}>{t("ลบซับ AI")}</button>{/if}
      {/if}
      {#if menu.paths.some(unencrypted)}<button onclick={() => menu && encrypt(menu.paths.filter(unencrypted))}>{t("เข้ารหัส")}</button>{/if}
      {#if menu.paths.some(outside)}<button onclick={() => menu && stow(menu.paths.filter(outside))}>{t("ย้ายเข้าโฟลเดอร์ห้องลับ")}</button>{/if}
      <button onclick={() => menu && takeOut(menu.paths)}>{t("เอาออกจากที่เก็บ")}</button>
    </div>
  {/if}
  {#if subtitling}<SubtitleDialog {...subtitling} onClose={() => (subtitling = null)} />{/if}
</div>

<style>
  .room { position: fixed; inset: var(--top, 32px) 0 0; display: flex; flex-direction: column; padding: 0 32px; background: #12101f; color-scheme: dark; }
  .hidden { visibility: hidden; }
  header { display: flex; align-items: center; gap: 12px; padding: 12px 0; }
  h2 { margin: 0; font-size: 17px; font-weight: 600; }
  header button { display: inline-flex; align-items: center; gap: 6px; height: 34px; border: 0; border-radius: 17px; padding: 0 16px; color: #fff; background: #26223f; cursor: pointer; }
  form { display: flex; flex-direction: column; gap: 10px; width: 300px; margin: 14vh auto 0; }
  input { border: 0; border-radius: 10px; padding: 10px; color: #fff; background: #26223f; }
  .main { border: 0; border-radius: 17px; height: 34px; color: #fff; background: linear-gradient(90deg, #7c5cff, #4f8cff); cursor: pointer; }
  main { flex: 1; overflow-y: auto; padding-bottom: 24px; }
  .empty { margin-top: 20vh; text-align: center; opacity: 0.7; }
  .problem { margin: 0; color: #ffb4b4; }
  .shade { position: fixed; inset: 0; z-index: 1; }
  .menu { position: fixed; z-index: 2; box-sizing: border-box; width: 232px; padding: 6px; border-radius: 14px; background: #1c1935; box-shadow: 0 8px 24px #000a; }
  .menu button { display: block; width: 100%; padding: 6px 10px; border: 0; border-radius: 8px; color: #fff; background: transparent; text-align: left; cursor: pointer; }
  .menu button:hover { background: rgba(124, 92, 255, 0.45); }
</style>
