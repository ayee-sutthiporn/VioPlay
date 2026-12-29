<script lang="ts">
  import { i18n, t } from "./i18n.svelte";
  import { onMount } from "svelte";
  import { send } from "./api";
  import { about, tmdbLanguage, type Film } from "./films";

  let { card, title, series, film, onClose, onChosen }:
    { card: string; title: string; series: boolean; film: Film | null; onClose: () => void; onChosen: (film: Film | null) => void } = $props();
  // svelte-ignore state_referenced_locally
  let text = $state(film?.title ?? title);
  // svelte-ignore state_referenced_locally
  let tv = $state(film?.tv ?? series);
  let found = $state<Film[] | null>(null);
  let poster = $state<string | null>(null);
  let problem = $state<string | null>(null);

  onMount(() => {
    if (film?.poster) send("film_poster", { path: film.poster }).then((url) => (poster = url as string | null));
  });
  async function search(e: SubmitEvent) {
    e.preventDefault();
    problem = null;
    try {
      found = (await send("film_search", { text, tv, language: tmdbLanguage(i18n.lang) })) as Film[];
    } catch (error) {
      problem = String(error);
    }
  }
  async function choose(info: Film | null) {
    onChosen((await send("film_choose", { card, info })) as Film | null);
    onClose();
  }
</script>

<svelte:window onkeydown={(e) => e.code === "Escape" && onClose()} />
<div class="shade" role="presentation" onpointerdown={onClose}></div>
<div class="box" role="dialog">
  {#if film}
    <div class="top">
      {#if poster}<img src={poster} alt="" />{/if}
      <div>
        <b>{film.title}</b>
        <span class="about">{about(film)}</span>
        <p>{film.overview}</p>
      </div>
    </div>
  {:else}
    <b>{title}</b>
    <span class="about">{t("ยังไม่มีข้อมูลของเรื่องนี้")}</span>
  {/if}
  <form onsubmit={search}>
    <input type="text" bind:value={text} />
    <label><input type="checkbox" bind:checked={tv} />{t("ซีรีส์")}</label>
    <button>{t("ค้นหา")}</button>
  </form>
  {#if problem}<p class="problem">{t(problem)}</p>{/if}
  {#if found}
    <ul>
      {#each found as one (one.id)}<li><button onclick={() => choose(one)}>{one.title}<span class="about">{about(one)}</span></button></li>{/each}
    </ul>
    {#if !found.length}<span class="about">{t("ไม่พบ ลองพิมพ์ชื่อภาษาอังกฤษ")}</span>{/if}
  {/if}
  <div class="buttons">
    {#if film}<button onclick={() => choose(null)}>{t("ไม่ใช่เรื่องนี้ เอาข้อมูลออก")}</button>{/if}
    <button onclick={onClose}>{t("ปิด")}</button>
  </div>
</div>

<style>
  .shade { position: fixed; inset: 0; z-index: 1; background: #0008; }
  .box { position: fixed; z-index: 2; top: calc(50% + var(--top, 32px) / 2); left: 50%; transform: translate(-50%, -50%); width: min(560px, 94vw);
         max-height: calc(100vh - var(--top, 32px) - 24px); overflow-y: auto; box-sizing: border-box; display: flex; flex-direction: column; gap: 10px;
         padding: 18px; border-radius: 16px; background: #1c1935; box-shadow: 0 8px 24px #000a; color-scheme: dark; }
  .top { display: flex; gap: 14px; align-items: flex-start; }
  .top div { display: flex; flex-direction: column; gap: 4px; }
  img { width: 140px; border-radius: 10px; }
  .top p { margin: 4px 0 0; font-size: 13px; opacity: 0.9; user-select: text; }
  .about { font-size: 12px; opacity: 0.7; }
  form { display: flex; align-items: center; gap: 8px; }
  form input[type="text"] { flex: 1; min-width: 0; border: 0; border-radius: 10px; padding: 8px; color: #fff; background: #2d2950; }
  label { display: flex; align-items: center; gap: 4px; }
  input[type="checkbox"] { accent-color: #7c5cff; }
  ul { margin: 0; padding: 0; list-style: none; }
  li button { display: flex; justify-content: space-between; gap: 10px; width: 100%; margin-bottom: 4px; border-radius: 8px; text-align: left; }
  button { border: 0; border-radius: 16px; padding: 7px 14px; color: #fff; background: #3a365a; cursor: pointer; }
  .buttons { display: flex; justify-content: flex-end; gap: 8px; }
  .problem { margin: 0; color: #ffb4b4; }
</style>
