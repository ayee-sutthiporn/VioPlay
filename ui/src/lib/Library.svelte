<script lang="ts">
  import { i18n, t } from "./i18n.svelte";
  import { tick, untrack } from "svelte";
  import FilmPage from "./FilmPage.svelte";
  import { about, resumeAt, tmdbLanguage, type Film } from "./films";
  import { open } from "@tauri-apps/plugin-dialog";
  import { emptyPage, send, type Card, type Page } from "./api";
  import { chips, sections } from "./sections";
  import { bigTabs, searched, subGroups, tmdbSections, type Groups, type Kind, type Known, type Picks } from "./genres";
  import Sidebar from "./Sidebar.svelte";
  import { ranked } from "./rank";
  import Cards from "./Cards.svelte";
  import Icon from "./Icon.svelte";
  import CardMenu, { type Target } from "./CardMenu.svelte";
  import SubtitleDialog from "./SubtitleDialog.svelte";
  import DeleteDialog from "./DeleteDialog.svelte";

  let { hidden, onPlay, onSettings, onOpenFile, onMusic }:
    { hidden: boolean; onPlay: (path: string) => void; onSettings: () => void; onOpenFile: () => void; onMusic: () => void } = $props();
  let page = $state<Page>(emptyPage);
  let filter = $state<string | null>(null);
  let picks = $state<Picks>({}); // what is pressed under a big category
  let byScore = $state(localStorage.getItem("vioplay.order") === "score");
  let query = $state(""); // the title typed in the search box
  let box: HTMLInputElement;
  let menuOpen = $state(localStorage.getItem("vioplay.sidebar") !== "closed");
  let openKey = $state<string | null>(null);
  let lengths = $state<Record<string, number | null>>({});
  let scroller: HTMLElement;
  const scrolled: Record<string, number> = {};
  let menu = $state<Target | null>(null);
  let subtitling = $state<{ path: string; title: string } | null>(null);
  let deleting = $state<{ paths: string[]; title: string } | null>(null);
  let working = $state<string | null>(null); // what the AI is doing
  let problem = $state<string | null>(null);
  let note = $state<string | null>(null);
  let stop = false;
  let managing = $state(false); // the category menu is open
  let films = $state<Record<string, Film | null>>({});
  let tmdb = $state(false); // turned on, and there is a key
  let looking = 0; // the round of questions under way
  let asking: Promise<void> = Promise.resolve();
  let paged = $state(false); // the card opened shows its own page, not just its episodes
  const keyOf = (card: Card) => (card.series ? card.key : card.videos[0].path);
  const opened = $derived(page.cards.find((c) => keyOf(c) === openKey) ?? null);
  const detailed = $derived(paged && tmdb && opened !== null && !opened.hidden);
  const series = $derived(opened?.series && !detailed ? opened : null);
  // with TMDB on the categories are its own; the folders' come back when it is off
  const knownOf = (card: Card): Known | undefined => {
    const film = films[keyOf(card)];
    return film?.groups ? { ...film.groups, tv: film.tv } : undefined;
  };
  const tabs = $derived(tmdb ? bigTabs(page.cards, knownOf)
    : chips(page.cards).map(([label, value]) => ({ label, value, count: sections(page.cards, value).flatMap((s) => s.cards).length })));
  const searching = $derived(query.trim() !== "");
  const found = $derived(searching ? searched(page.cards, (c) => films[keyOf(c)]?.title, query) : []);
  const shelves = $derived(searching ? [{ title: null, cards: found }]
    : tmdb ? tmdbSections(page.cards, knownOf, filter, picks) : sections(page.cards, filter));
  // by score everything shown is one list, so there is one first place
  const ranking = $derived(tmdb && byScore
    ? ranked(shelves.flatMap((s) => s.cards), (c) => films[keyOf(c)]?.rating) : null);
  const shown = $derived(ranking ? [{ title: null, cards: ranking.cards }] : shelves);
  const subs = $derived(tmdb ? subGroups(page.cards, knownOf, filter, picks) : []);

  export async function reload() {
    page = (await send("get_library")) as Page;
    // genres arrive with the films, so with TMDB on this waits for them
    if (!tmdb) keepFilter();
    readLengths(page.cards.filter((c) => !c.series).map((c) => c.videos[0].path));
    asking = readFilms();
  }

  function keepFilter() {
    if (filter !== null && !tabs.some((tab) => tab.value === filter)) { filter = null; picks = {}; }
    for (const [kind, name] of Object.entries(picks))
      if (!subs.some((g) => g.kind === kind && g.items.some(([item]) => item === name))) delete picks[kind as Kind];
  }

  // one at a time, each card filling in as its answer comes; hidden categories are not asked about
  async function readFilms() {
    const round = ++looking;
    const was = tmdb;
    tmdb = (await send("tmdb_ready")) as boolean;
    if (!tmdb) films = {};
    if (was !== tmdb) { filter = null; picks = {}; }
    const language = tmdbLanguage(i18n.lang);
    for (const card of tmdb ? page.cards.filter((c) => !c.hidden) : []) {
      const key = keyOf(card);
      try {
        const film = (await send("film_info", { card: key, title: card.named ? card.title : card.file_title, file: card.file_title, series: card.series, language })) as Film | null;
        if (round !== looking) return;
        films[key] = film;
      } catch (e) {
        // no network or a wrong key: asking the rest would fail the same way
        if (round === looking) problem = String(e);
        return;
      }
    }
    // then what each is sorted by further, which takes a question of its own
    for (const card of tmdb ? page.cards.filter((c) => !c.hidden) : []) {
      const key = keyOf(card);
      if (!films[key]) continue;
      try {
        const groups = (await send("film_groups", { card: key, language })) as Groups | null;
        if (round !== looking) return;
        if (groups && films[key]) films[key].groups = groups;
      } catch (e) {
        if (round === looking) problem = String(e);
        return;
      }
    }
    keepFilter();
  }
  /** The viewer picked the film: what it is sorted by is asked afresh. */
  async function chosen(card: Card, film: Film | null) {
    const key = keyOf(card);
    films[key] = film;
    if (!film) return keepFilter();
    try {
      const groups = (await send("film_groups", { card: key, language: tmdbLanguage(i18n.lang) })) as Groups | null;
      if (groups && films[key]?.id === film.id) films[key]!.groups = groups;
    } catch (e) {
      problem = String(e);
    }
    keepFilter();
  }
  // the language decides what comes back
  $effect(() => {
    i18n.lang;
    untrack(() => { if (page.cards.length) asking = readFilms(); });
  });
  export function back() {
    if (managing) managing = false;
    else openKey = null;
  }
  /** The first page: every category, from the top. */
  export function home() {
    managing = false;
    note = null;
    menu = null;
    subtitling = null;
    deleting = null;
    openKey = null;
    filter = null;
    picks = {};
    query = "";
    for (const key in scrolled) delete scrolled[key];
    scroller.scrollTop = 0;
  }
  /** Ctrl+F. */
  export function find() {
    openKey = null;
    box.focus();
    box.select();
  }
  function pick(kind: Kind, name: string) {
    query = "";
    openKey = null;
    if (picks[kind] === name) delete picks[kind];
    else picks[kind] = name;
    scroller.scrollTop = 0;
  }
  function order(value: string) {
    byScore = value === "score";
    localStorage.setItem("vioplay.order", value);
    scroller.scrollTop = 0;
  }
  function toggleMenu() {
    menuOpen = !menuOpen;
    localStorage.setItem("vioplay.sidebar", menuOpen ? "open" : "closed");
  }
  function manage(action: () => unknown) {
    managing = false;
    action();
  }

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
    note = null;
    scrolled[filter ?? "*"] = scroller.scrollTop;
    filter = next;
    picks = {};
    query = "";
    openKey = null;
    await tick();
    scroller.scrollTop = scrolled[next ?? "*"] ?? 0;
  }

  async function addFolder() {
    const path = await open({ directory: true, defaultPath: page.folders[0] });
    if (typeof path !== "string") return;
    problem = null;
    try {
      await send("add_folder", { path });
    } catch (e) {
      problem = String(e);
    }
    await reload();
  }

  async function removeFromList(paths: string[]) {
    await send("hide_films", { paths });
    await reload();
  }

  // moving a film away is only offered with Ctrl+Shift held, so the usual menu gives nothing away
  const at = (e: MouseEvent) => ({ x: e.clientX, y: e.clientY, offer: e.ctrlKey && e.shiftKey });
  function show(card: Card, asPage: boolean) {
    openKey = keyOf(card);
    paged = asPage;
    if (card.series) readLengths(card.videos.map((v) => v.path));
  }
  const playOf = (card: Card) => onPlay(card.videos[card.series ? resumeAt(card.progress) : 0].path);
  /** What the button on the film's page says: a series names the episode it goes on with. */
  function playLabel(card: Card): string {
    const at = card.series ? resumeAt(card.progress) : 0;
    const begun = at > 0 || (card.progress[at] > 0 && card.progress[at] < 0.95);
    return t(begun ? "เล่นต่อ" : "เล่น") + (card.series ? ` · ${card.videos[at].title}` : "");
  }
  const tile = (card: Card) => {
    const film = films[keyOf(card)];
    return {
      key: keyOf(card),
      video: card.videos[0].path,
      title: card.title,
      picture: film?.picture,
      about: film ? about(film) : "",
      note: card.series ? t("{n} ตอน", { n: card.videos.length }) : "",
      progress: card.series ? card.progress.filter((p) => p >= 0.95).length / card.videos.length : card.progress[0],
      menu: (e: MouseEvent) =>
        (menu = { key: card.key, title: card.title, named: card.named, fileTitle: card.file_title, card, ...at(e),
                  paths: card.videos.map((v) => v.path) }),
      // a film known to TMDB opens its page, with a button on the card to play at once
      pick: () => (film ? show(card, true) : card.series ? show(card, false) : onPlay(card.videos[0].path)),
      play: film ? () => playOf(card) : undefined,
    };
  };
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
    problem = note = null;
    stop = false;
    if (!items.length) { problem = "ไม่มีการ์ดที่ต้องทำ"; return; }
    for (let done = 0; done < items.length && !stop; done += size) {
      working = `${t(label)} ${done}/${items.length}…`;
      try {
        const changed = await send(command, { items: items.slice(done, done + size), ...args });
        // asked about one card and it looks the same: say why
        if (args.replace && items.length === 1 && changed === 0) note = t("AI ได้ชื่อเดิม ไม่มีอะไรเปลี่ยน");
      } catch (e) {
        problem = String(e);
        await reload(); // some of the batch may have been named all the same
        break;
      }
      await reload();
    }
    working = null;
  }
  const sortByAi = () =>
    inBatches("AI กำลังแยกหมวด", page.cards.filter((c) => c.category === null).map((c) => ({ key: c.key, name: c.title })), 20,
      "ai_sort", { categories: page.categories });
  /** What a card is named by; a hidden one has no `card`, so nothing about it leaves this computer. */
  const named = (c: Card) => ({ key: c.key, name: c.file_title, card: c.hidden ? null : keyOf(c) });
  async function nameByTmdb(card: Card) {
    problem = note = null;
    try {
      const changed = await send("film_name", { item: named(card), language: tmdbLanguage(i18n.lang) });
      if (changed === 0) note = t("ชื่อตรงกับ TMDB อยู่แล้ว");
    } catch (e) {
      problem = String(e);
    }
    await reload();
  }
  let renaming = $state(false); // asking before every name is written over
  // titles are long answers, and a slow model must not run into the request timeout
  async function nameByAi(replace = false) {
    renaming = false;
    await asking; // TMDB's names are used first, so its answers come first
    const items = page.cards.filter((c) => !c.hidden && (replace || !c.named)).map(named);
    if (!replace && !items.length) { note = t("ทุกการ์ดมีชื่อแล้ว ใช้ “ตั้งชื่อใหม่ทั้งหมด” ถ้าต้องการเปลี่ยน"); return; }
    await inBatches("AI กำลังตั้งชื่อ", items, 3, "ai_name", { replace, language: tmdbLanguage(i18n.lang) });
  }
</script>

<div class={["library", { hidden }]}>
  <nav>
    <button class="burger" title={t("หมวดหมู่")} aria-label={t("หมวดหมู่")} aria-expanded={menuOpen} onclick={toggleMenu}>
      <Icon name="menu" size={20} />
    </button>
    <label class="search">
      <Icon name="search" size={16} />
      <input type="search" placeholder={t("ค้นหาชื่อเรื่อง")} aria-label={t("ค้นหาชื่อเรื่อง")} bind:this={box} bind:value={query}
             oninput={() => (openKey = null)} onkeydown={(e) => e.code === "Escape" && ((query = ""), box.blur())} />
    </label>
    {#if tmdb}
      <label class="order">{t("เรียงตาม")}
        <select value={byScore ? "score" : "usual"} onchange={(e) => order(e.currentTarget.value)}>
          <option value="usual">{t("ปกติ")}</option>
          <option value="score">{t("คะแนนสูงสุด")}</option>
        </select>
      </label>
    {/if}
    <span class="space"></span>
    {#if working}
      <span class="working">{working}</span><button class="stop" onclick={() => (stop = true)}>{t("หยุด")}</button>
    {/if}
    <div class="manage">
      <button aria-haspopup="menu" aria-expanded={managing} onclick={() => (managing = !managing)}>
        {t(tmdb ? "จัดการชื่อ" : "จัดการหมวด")}<Icon name="down" size={14} />
      </button>
      {#if managing}
        <div class="shade" role="presentation" onpointerdown={() => (managing = false)}></div>
        <div class="dropdown" role="menu">
          {#if !tmdb}<button role="menuitem" disabled={working !== null} onclick={() => manage(sortByAi)}>{t("AI แยกหมวด")}</button>{/if}
          <button role="menuitem" disabled={working !== null} onclick={() => manage(() => nameByAi())}>{t("AI ตั้งชื่อ")}</button>
          <button role="menuitem" disabled={working !== null} onclick={() => manage(() => (renaming = true))}>{t("ตั้งชื่อใหม่ทั้งหมด…")}</button>
        </div>
      {/if}
    </div>
    <header>
      <button onclick={addFolder}><Icon name="folder" size={18} />{t("เพิ่มโฟลเดอร์")}</button>
      <button onclick={onMusic}><Icon name="notes" size={18} />{t("เพลง")}</button>
      <button class="main-action" onclick={onOpenFile}><Icon name="film" size={18} />{t("เปิดไฟล์")}</button>
      <button class="icon-only" title={t("สแกนใหม่")} aria-label={t("สแกนใหม่")} onclick={reload}><Icon name="refresh" size={20} /></button>
      <button class="icon-only" title={t("ตั้งค่า")} aria-label={t("ตั้งค่า")} onclick={onSettings}><Icon name="gear" size={20} /></button>
    </header>
  </nav>
  {#if note}<p>{note}</p>{/if}
  {#if page.error}<p class="problem">{t(page.error)}</p>{/if}
  {#if problem}<p class="problem">{t(problem)}</p>{/if}
  {#if page.missing.length}<p class="problem">{t("ไม่พบโฟลเดอร์ {list} (ต่อไดรฟ์แล้วหรือยัง)", { list: page.missing.join(", ") })}</p>{/if}

  <div class="content">
  {#if menuOpen}<Sidebar {tabs} chosen={searching ? undefined : filter} groups={subs} {picks} onChoose={choose} onPick={pick} />{/if}
  <div class="body">
    <main bind:this={scroller} class={{ hidden: series !== null || detailed }}>
      {#if page.folders.length && page.cards.length === 0}<p class="empty">{t("ยังไม่มีวิดีโอในโฟลเดอร์ที่เลือกไว้")}</p>{/if}
      {#if searching}<h2>{t("ผลการค้นหา")} ({found.length})</h2>{/if}
      {#each shown as section (section.title)}
        {#if section.title}<h2>{section.title}</h2>{/if}
        <Cards tiles={section.cards.map((c) => ({ ...tile(c), place: ranking?.place.get(c.key) }))} {lengths} slide={section.title !== null} tall={tmdb} />
      {/each}
    </main>
    {#snippet filmPage(card: Card)}
      <main>
        {#snippet list()}
          <h2>{t("ตอนทั้งหมด")}</h2>
          <Cards tiles={episodes(card)} {lengths} slide={false} />
        {/snippet}
        {#key keyOf(card)}
          <FilmPage card={keyOf(card)} title={card.title} series={card.series} film={films[keyOf(card)] ?? null} play={playLabel(card)}
                    onPlay={() => playOf(card)} onBack={back} onChosen={(film) => chosen(card, film)}
                    episodes={card.series ? list : undefined} />
        {/key}
      </main>
    {/snippet}
    {#if detailed && opened}
      {@render filmPage(opened)}
    {:else if series}
      <main>
        <h2><button onclick={back}><Icon name="left" size={18} />{t("กลับ")}</button> {series.title}</h2>
        <Cards tiles={episodes(series)} {lengths} slide={false} />
      </main>
    {/if}
  </div>
  </div>
  {#if menu}
    <CardMenu target={menu} categories={page.categories} movable={!tmdb || (menu.card?.hidden ?? false)} onClose={() => (menu = null)} onChanged={reload}
              onPutAway={() => menu && putAway(menu.key, menu.paths)}
              onRemove={() => menu && removeFromList(menu.paths)}
              onDelete={() => menu && (deleting = { paths: menu.paths, title: menu.title })}
              onInfo={tmdb && menu.card && !menu.card.hidden ? () => menu?.card && show(menu.card, true) : null}
              onSubtitle={() => menu && (subtitling = { path: menu.paths[0], title: menu.title })}
              onTmdbName={menu.card && films[keyOf(menu.card)] ? () => menu?.card && nameByTmdb(menu.card) : null}
              onAiName={() => menu?.card && inBatches("AI กำลังตั้งชื่อ", [named(menu.card)], 1, "ai_name",
                { replace: true, language: tmdbLanguage(i18n.lang) })} />
  {/if}
  {#if renaming}
    <div class="shade" role="presentation" onpointerdown={() => (renaming = false)}></div>
    <div class="confirm" role="alertdialog" aria-label={t("ตั้งชื่อใหม่ทั้งหมด…")}>
      <p>{t("ชื่อของทุกการ์ดจะถูกเขียนทับ รวมถึงชื่อที่พิมพ์เอง และกู้คืนไม่ได้")}</p>
      <div><button onclick={() => (renaming = false)}>{t("ยกเลิก")}</button><button class="main" onclick={() => nameByAi(true)}>{t("ตั้งชื่อใหม่")}</button></div>
    </div>
  {/if}
  {#if subtitling}<SubtitleDialog {...subtitling} onClose={() => (subtitling = null)} />{/if}
  {#if deleting}
    <DeleteDialog {...deleting} onClose={() => (deleting = null)}
                  onDone={(failed) => { deleting = null; problem = failed; reload(); }} />
  {/if}
</div>

<style>
  .library { position: fixed; inset: var(--top, 32px) 0 0; display: flex; flex-direction: column; padding: 0 32px; background: #12101f; color-scheme: dark; }
  /* hidden, not removed: the page stays where it was scrolled to */
  .hidden { visibility: hidden; }
  header { display: flex; align-items: center; gap: 8px; margin-bottom: 6px; }
  button { display: inline-flex; align-items: center; justify-content: center; gap: 6px; border: 0; color: #fff; background: transparent; cursor: pointer; }
  button:disabled { opacity: 0.4; cursor: default; }
  header button, .manage > button, .stop { height: 34px; border-radius: 8px; padding: 0 14px; background: #26223f; }
  header button:hover, .manage > button:hover, .stop:hover { background: #332e54; }
  header button.main-action { background: #7c5cff; }
  header button.main-action:hover { background: #8d70ff; }
  header button.icon-only { width: 34px; padding: 0; background: transparent; }
  header button.icon-only:hover { background: #26223f; }
  nav { display: flex; flex-wrap: wrap; align-items: center; gap: 10px; padding-top: 10px; border-bottom: 1px solid #ffffff1a; }
  .burger { width: 34px; height: 34px; border-radius: 8px; margin-bottom: 6px; }
  .burger:hover { background: #26223f; }
  .search { display: flex; flex: 0 1 320px; align-items: center; gap: 8px; height: 34px; margin-bottom: 6px; padding: 0 10px; border-radius: 8px; background: #26223f; }
  .search input { flex: 1; min-width: 0; border: 0; outline: 0; color: #fff; background: transparent; }
  .space { flex: 1; }
  .order { display: flex; align-items: center; gap: 8px; margin-bottom: 6px; font-size: 13px; color: #b9b6cc; }
  .order select { height: 34px; border: 0; border-radius: 8px; padding: 0 8px; color: #fff; background: #26223f; cursor: pointer; }
  .content { display: flex; flex: 1; min-height: 0; }
  .working { font-size: 13px; opacity: 0.8; }
  .manage { position: relative; margin-bottom: 6px; }
  .shade { position: fixed; inset: 0; z-index: 1; }
  .confirm { position: fixed; z-index: 2; top: 40%; left: 50%; transform: translate(-50%, -50%); width: 380px; padding: 18px; border-radius: 14px; background: #1c1935; box-shadow: 0 8px 24px #000a; }
  .confirm p { margin: 0 0 14px; }
  .confirm div { display: flex; justify-content: flex-end; gap: 8px; }
  .confirm button { border-radius: 16px; padding: 7px 18px; background: #3a365a; }
  .confirm button.main { background: #7c5cff; }
  .dropdown { position: absolute; z-index: 2; top: 40px; right: 0; width: 210px; padding: 6px; border-radius: 10px; background: #1c1935; box-shadow: 0 8px 24px #000a; }
  .dropdown button { display: flex; justify-content: flex-start; width: 100%; padding: 7px 10px; border-radius: 6px; text-align: left; }
  .dropdown button:hover:not(:disabled) { background: rgba(124, 92, 255, 0.45); }
  .body { position: relative; flex: 1; margin-top: 4px; }
  main { position: absolute; inset: 0; overflow-y: auto; padding: 0 0 24px 14px; }
  h2 button { height: 34px; border-radius: 8px; padding: 0 14px; background: #26223f; }
  h2 { display: flex; align-items: center; gap: 10px; margin: 16px 0 12px; font-size: 17px; font-weight: 600; }
  .empty { margin-top: 20vh; text-align: center; opacity: 0.7; }
  .problem { color: #ffb4b4; }
</style>
