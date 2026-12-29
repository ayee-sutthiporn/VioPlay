<script lang="ts">
  import type { Snippet } from "svelte";
  import { i18n, t } from "./i18n.svelte";
  import { send } from "./api";
  import { about, tmdbLanguage, type Details, type Film } from "./films";
  import Icon from "./Icon.svelte";

  let { card, title, series, film, play, onPlay, onBack, onChosen, episodes }: {
    card: string; title: string; series: boolean; film: Film | null; play: string;
    onPlay: () => void; onBack: () => void; onChosen: (film: Film | null) => void; episodes?: Snippet;
  } = $props();
  let details = $state<Details | null>(null);
  let poster = $state<string | null>(null);
  let backdrop = $state<string | null>(null);
  let faces = $state<Record<string, string | null>>({});
  let problem = $state<string | null>(null);
  let correcting = $state(false);
  let text = $state("");
  let tv = $state(false);
  let found = $state<Film[] | null>(null);
  let asked = 0;

  const image = (path: string | null, size: string) =>
    path ? (send("film_image", { path, size }) as Promise<string | null>) : Promise.resolve(null);

  // everything on the page follows the film shown and the language; an answer for another is dropped
  $effect(() => {
    const shown = film, language = tmdbLanguage(i18n.lang), round = ++asked;
    details = poster = backdrop = problem = found = null;
    faces = {};
    correcting = false;
    text = shown?.title ?? title;
    tv = shown?.tv ?? series;
    if (!shown) return;
    image(shown.poster, "w342").then((url) => round === asked && (poster = url));
    image(shown.backdrop, "w1280").then((url) => round === asked && (backdrop = url));
    send("film_details", { card, language }).then((answer) => {
      if (round !== asked) return;
      details = answer as Details | null;
      for (const { photo } of details?.cast ?? []) if (photo) image(photo, "w185").then((url) => round === asked && (faces[photo] = url));
    }, (e) => round === asked && (problem = String(e)));
  });

  const facts = $derived(film ? [about(film), details?.runtime ? t("{n} นาที", { n: details.runtime }) : "", details?.genres.join(", ") ?? ""]
    .filter(Boolean).join(" · ") : "");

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
    onChosen((await send("film_choose", { card, info, language: tmdbLanguage(i18n.lang) })) as Film | null);
    correcting = false;
  }
</script>

<div class="page">
  <div class="hero" style:background-image={backdrop ? `url("${backdrop}")` : null}>
    <button class="back" onclick={onBack}><Icon name="left" size={18} />{t("กลับ")}</button>
    <div class="head">
      {#if poster}<img class="poster" src={poster} alt="" />{/if}
      <div class="about">
        <h1>{film?.title ?? title}</h1>
        {#if film && film.title !== title}<span class="dim">{title}</span>{/if}
        {#if facts}<span>{facts}</span>{/if}
        {#if details?.directors.length}<span class="dim">{t(film?.tv ? "สร้างโดย {names}" : "กำกับโดย {names}", { names: details.directors.join(", ") })}</span>{/if}
        <button class="play" onclick={onPlay}><Icon name="play" size={18} />{play}</button>
        {#if film}<p>{film.overview}</p>{:else}<span class="dim">{t("ยังไม่มีข้อมูลของเรื่องนี้")}</span>{/if}
      </div>
    </div>
  </div>
  {#if problem}<p class="problem">{t(problem)}</p>{/if}

  {#if details?.cast.length}
    <h2>{t("นักแสดง")}</h2>
    <ul class="cast">
      {#each details.cast as person}
        <li>
          <span class="face">{#if person.photo && faces[person.photo]}<img src={faces[person.photo]} alt="" />{/if}</span>
          <b title={person.name}>{person.name}</b>
          <span class="dim" title={person.role}>{person.role}</span>
        </li>
      {/each}
    </ul>
  {/if}

  {@render episodes?.()}

  {#if film}<button class="wrong" aria-expanded={correcting} onclick={() => (correcting = !correcting)}>{t("ไม่ใช่เรื่องนี้?")}</button>{/if}
  {#if !film || correcting}
    <form onsubmit={search}>
      <input type="text" bind:value={text} />
      <label><input type="checkbox" bind:checked={tv} />{t("ซีรีส์")}</label>
      <button>{t("ค้นหา")}</button>
      {#if film}<button type="button" onclick={() => choose(null)}>{t("ไม่ใช่เรื่องนี้ เอาข้อมูลออก")}</button>{/if}
    </form>
    {#if found}
      <ul class="found">
        {#each found as one (one.id)}<li><button onclick={() => choose(one)}>{one.title}<span class="dim">{about(one)}</span></button></li>{/each}
      </ul>
      {#if !found.length}<span class="dim">{t("ไม่พบ ลองพิมพ์ชื่อภาษาอังกฤษ")}</span>{/if}
    {/if}
  {/if}
</div>

<style>
  .page { padding: 12px 0 8px; }
  .hero { position: relative; border-radius: 18px; padding: 16px 20px 20px; background: #1c1935 center top / cover no-repeat; }
  /* the words stay readable over any picture */
  .hero::before { content: ""; position: absolute; inset: 0; border-radius: inherit; background: linear-gradient(90deg, #12101ff2 35%, #12101fb3); }
  .hero > * { position: relative; }
  .head { display: flex; gap: 22px; align-items: flex-start; margin-top: 12px; }
  .poster { width: 200px; flex: none; border-radius: 12px; box-shadow: 0 8px 24px #000a; }
  .about { display: flex; flex-direction: column; align-items: flex-start; gap: 6px; min-width: 0; }
  h1 { margin: 0; font-size: 26px; line-height: 1.3; }
  h2 { margin: 18px 0 10px; font-size: 16px; }
  p { margin: 4px 0 0; max-width: 70ch; user-select: text; }
  .dim { font-size: 12px; opacity: 0.7; }
  button { display: inline-flex; align-items: center; gap: 6px; border: 0; border-radius: 17px; padding: 7px 16px; color: #fff; background: #3a365a; cursor: pointer; }
  button.play { margin: 6px 0; padding: 9px 26px; background: #7c5cff; font-weight: 600; }
  button.play:hover { background: #8d70ff; }
  .cast { display: flex; gap: 12px; overflow-x: auto; margin: 0; padding: 0 0 6px; list-style: none; scrollbar-width: thin; scrollbar-color: #3a365a transparent; }
  .cast li { display: flex; flex-direction: column; width: 100px; flex: none; font-size: 13px; }
  .cast b, .cast .dim { overflow: hidden; white-space: nowrap; text-overflow: ellipsis; }
  .face { width: 100px; height: 140px; margin-bottom: 6px; border-radius: 10px; overflow: hidden; background: linear-gradient(135deg, #2b2752, #1a1a2b); }
  .face img { width: 100%; height: 100%; object-fit: cover; }
  .wrong { margin-top: 18px; background: #26223f; }
  form { display: flex; flex-wrap: wrap; align-items: center; gap: 8px; margin-top: 12px; }
  form input[type="text"] { width: 320px; border: 0; border-radius: 10px; padding: 8px; color: #fff; background: #2d2950; }
  label { display: flex; align-items: center; gap: 4px; }
  input[type="checkbox"] { accent-color: #7c5cff; }
  .found { max-width: 520px; margin: 10px 0 0; padding: 0; list-style: none; }
  .found button { justify-content: space-between; width: 100%; margin-bottom: 4px; border-radius: 8px; }
  .problem { color: #ffb4b4; }
</style>
