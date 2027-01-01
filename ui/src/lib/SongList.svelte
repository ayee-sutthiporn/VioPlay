<script lang="ts">
  // The songs under the player or in the window the list was pulled out into: the queue being played and the listener's
  // playlists, chosen along the top. That row is also the handle the list is pulled out by.
  import { onMount } from "svelte";
  import { getCurrentWebview } from "@tauri-apps/api/webview";
  import { t } from "./i18n.svelte";
  import { clock, send, type Snapshot } from "./api";
  import { audios } from "./media";
  import { covers, outlines } from "./rows.svelte";
  import { decode } from "./bars";
  import { barsPath } from "./outline";
  import { chooseSongs, playlists, watchPlaylists } from "./playlists.svelte";
  import Icon from "./Icon.svelte";

  // beside the song in the wide player, the list stays where it is
  let { view, apart, wide = false, onOpen, onSettings }:
    { view: Snapshot; apart: boolean; wide?: boolean; onOpen: () => void; onSettings: () => void } = $props();

  const tab = $derived(playlists.tab);
  const chosen = $derived(playlists.all.find((l) => l.name === tab));
  // read from the snapshot through these, so that the work below runs only when the songs change
  const queued = $derived(view.playlist.map((i) => i.name).join("\n") + "\n" + view.list);
  let queue = $state<string[]>([]);
  const rows = $derived(chosen
    ? chosen.songs.map((s) => ({ path: s.path, name: s.name, current: s.path === view.path }))
    : view.playlist.map((item, i) => ({ path: queue[i] ?? "", name: item.name, current: item.current })));
  const paths = $derived(rows.map((r) => r.path).join("\n"));
  const current = $derived(rows.findIndex((r) => r.current));
  const playing = $derived(view.state === "playing");
  const played = $derived(view.length_ms ? Math.min(1, view.time_ms / view.length_ms) : 0);
  const shape = (path: string) => {
    const found = outlines.known.get(path);
    return found ? barsPath(decode(found)) : "";
  };
  let lengths = $state<(number | null)[]>([]);
  let artists = $state<(string | null)[]>([]);
  let list: HTMLElement;
  let pressed: { x: number; y: number } | null = null;
  let naming = $state<{ old: string | null; song: string | null } | null>(null);
  let name = $state("");
  let menu = $state<{ x: number; y: number; song?: string; list?: string } | null>(null);
  let sure = $state(false);
  let menuWidth = $state(0);
  let menuHeight = $state(0);
  let problem = $state("");
  // a song of a playlist being dragged to another place: `to` is the gap it would drop into
  let held: { path: string; x: number; y: number } | null = null;
  let moving = $state<{ path: string; to: number } | null>(null);

  $effect(() => {
    queued;
    send("queue_paths").then((found) => (queue = found as string[]));
  });
  $effect(() => {
    const wanted = paths ? paths.split("\n") : [];
    const listed = tab;
    lengths = [];
    artists = [];
    if (!wanted.length || wanted.some((p) => !p)) return;
    const still = () => wanted.join("\n") === paths;
    (listed ? send("song_lengths", { paths: wanted }) : send("durations"))
      .then((found) => { if (still()) lengths = found as (number | null)[]; });
    send("track_artists", { paths: wanted }).then((found) => { if (still()) artists = found as (string | null)[]; });
  });
  $effect(() => {
    if (current >= 0) list?.children[current]?.scrollIntoView({ block: "nearest" });
  });

  onMount(() => {
    const stop = watchPlaylists();
    // files let go over the window join the playlist on screen; over the queue the app opens them as before
    const drop = getCurrentWebview().onDragDropEvent((e) => {
      if (e.payload.type !== "drop" || !playlists.tab) return;
      const songs = e.payload.paths.filter((p) => audios.includes(p.split(".").pop()!.toLowerCase()));
      if (songs.length) send("playlist_add", { name: playlists.tab, paths: songs });
    });
    // Escape closes the menu only, before it reaches the player and leaves the song
    const key = (e: KeyboardEvent) => {
      if (e.code !== "Escape" || !(menu || moving)) return;
      e.stopImmediatePropagation();
      menu = null;
      held = null;
      moving = null;
    };
    window.addEventListener("keydown", key, true);
    return () => {
      stop();
      drop.then((off) => off());
      window.removeEventListener("keydown", key, true);
    };
  });

  function down(e: PointerEvent) {
    pressed = e.button === 0 && !(e.target as HTMLElement).closest("button, input") ? { x: e.clientX, y: e.clientY } : null;
  }
  // only a real move drags, so that a double click still reaches us; the app follows the pointer from there
  function move(e: PointerEvent) {
    if (pressed && e.buttons === 1 && Math.hypot(e.clientX - pressed.x, e.clientY - pressed.y) > 6) {
      pressed = null;
      send("songs_drag");
    }
  }
  const hint = $derived(apart ? "ลากเพื่อย้าย · ดับเบิลคลิกเก็บกลับเข้าเครื่องเล่น" : "ลากออกไปเป็นหน้าต่างแยก · ดับเบิลคลิกแยกไปด้านข้าง");
  const swap = () => send(apart ? "songs_dock" : "songs_pop");
  const sideways = (e: WheelEvent) => ((e.currentTarget as HTMLElement).scrollLeft += e.deltaY);

  function play(index: number) {
    problem = "";
    if (!chosen) send("jump", { index });
    else send("play_playlist", { name: chosen.name, path: rows[index].path }).catch((e) => (problem = String(e)));
  }

  function lift(e: PointerEvent, path: string) {
    held = chosen && e.button === 0 ? { path, x: e.clientX, y: e.clientY } : null;
  }

  function carry(e: PointerEvent) {
    if (!held) return;
    if (!moving) {
      if (e.buttons !== 1 || Math.hypot(e.clientX - held.x, e.clientY - held.y) < 6) return;
      list.setPointerCapture(e.pointerId);
    }
    // near an edge the list runs on
    const box = list.getBoundingClientRect();
    if (e.clientY < box.top + 28) list.scrollTop -= 12;
    else if (e.clientY > box.bottom - 28) list.scrollTop += 12;
    const gap = [...list.children].findIndex((row) => {
      const r = row.getBoundingClientRect();
      return e.clientY < r.top + r.height / 2;
    });
    moving = { path: held.path, to: gap < 0 ? rows.length : gap };
  }

  function drop() {
    if (moving && chosen) {
      const from = chosen.songs.findIndex((s) => s.path === moving!.path);
      // the gap is counted with the song still in its old place
      const to = moving.to > from ? moving.to - 1 : moving.to;
      if (from >= 0 && to !== from) {
        chosen.songs.splice(to, 0, ...chosen.songs.splice(from, 1));
        send("playlist_move", { name: chosen.name, path: moving.path, to });
      }
    }
    held = null;
    moving = null;
  }

  function at(e: MouseEvent, what: { song?: string; list?: string }) {
    e.preventDefault();
    sure = false;
    menu = { x: e.clientX, y: e.clientY, ...what };
  }

  function ask(old: string | null, song: string | null = null) {
    menu = null;
    problem = "";
    name = old ?? "";
    naming = { old, song };
  }

  async function named() {
    if (!naming) return;
    const { old, song } = naming;
    try {
      const made = (await (old ? send("playlist_rename", { old, new: name }) : send("playlist_create", { name }))) as string;
      if (song) await send("playlist_add", { name: made, paths: [song] });
      else if (!old || playlists.tab === old) playlists.tab = made;
      naming = null;
      problem = "";
    } catch (e) {
      problem = String(e);
    }
  }

  function typed(e: KeyboardEvent) {
    e.stopPropagation();
    if (e.key === "Enter") named();
    else if (e.key === "Escape") (naming = null), (problem = "");
  }

  const focus = (box: HTMLInputElement) => { box.focus(); box.select(); };
</script>

<div class="songlist">
  <div class="heading" role="presentation" onpointerdown={down} onpointermove={move}
       ondblclick={(e) => { if (!(e.target as HTMLElement).closest("button, input")) swap(); }}>
    <span class="grip" title={t(hint)}>⠿</span>
    <div class="tabs" role="tablist" onwheel={sideways}>
      <button class="tab" role="tab" aria-selected={!chosen} onclick={() => (playlists.tab = "")}>{t("คิวตอนนี้")}</button>
      {#each playlists.all as one (one.name)}
        {#if naming?.old === one.name}
          <input bind:value={name} maxlength="40" aria-label={t("ชื่อเพลย์ลิสต์")} {@attach focus} onkeydown={typed} onblur={() => (naming = null)} />
        {:else}
          <button class="tab" role="tab" aria-selected={tab === one.name} title={t("คลิกขวาเพื่อเปลี่ยนชื่อหรือลบ")}
                  onclick={() => (playlists.tab = one.name)} oncontextmenu={(e) => at(e, { list: one.name })}>{one.name}</button>
        {/if}
      {/each}
      {#if naming && !naming.old}
        <input bind:value={name} maxlength="40" placeholder={t("ชื่อเพลย์ลิสต์")} aria-label={t("ชื่อเพลย์ลิสต์")} {@attach focus}
               onkeydown={typed} onblur={() => (naming = null)} />
      {:else}
        <button class="tab new" title={t("สร้างเพลย์ลิสต์")} onclick={() => ask(null)}>{t("+ ใหม่")}</button>
      {/if}
    </div>
    {#if !wide}
    <button class="pop" title={t(apart ? "เก็บรายการกลับเข้าเครื่องเล่น" : "วางรายการไว้ด้านข้าง")}
            aria-label={t(apart ? "เก็บรายการกลับเข้าเครื่องเล่น" : "วางรายการไว้ด้านข้าง")}
            onclick={(e) => { swap(); e.currentTarget.blur(); }}><Icon name={apart ? "shrink" : "expand"} size={16} /></button>
    {/if}
  </div>
  {#if problem}<div class="problem">{t(problem)}</div>{/if}
  <div class="songs" role="presentation" bind:this={list} onpointermove={carry} onpointerup={drop} onpointercancel={() => ((held = null), (moving = null))}>
    {#each rows as row, index}
      <!-- a click from the keyboard has no count: Enter plays as a double click does -->
      <button class={["song", { current: row.current, lifted: moving?.path === row.path, above: moving?.to === index, below: moving?.to === rows.length && index === rows.length - 1 }]}
              title={t(chosen ? "ดับเบิลคลิกเพื่อเล่น · ลากเพื่อจัดลำดับ" : "ดับเบิลคลิกเพื่อเล่น")} ondblclick={() => play(index)} onpointerdown={(e) => lift(e, row.path)}
              onclick={(e) => { if (e.detail === 0) play(index); else e.currentTarget.blur(); }}
              oncontextmenu={(e) => at(e, { song: row.path })} {@attach covers.wanted(row.path)} {@attach outlines.wanted(row.path)}>
        <span class="tile">
          {#if covers.known.get(row.path)}<img src={covers.known.get(row.path)} alt="" />{:else if !(row.current && playing)}<Icon name="notes" size={16} />{/if}
          {#if row.current && playing}<span class="beat"><i></i><i></i><i></i></span>{/if}
        </span>
        <span class="words">
          <span class="name">{row.name}</span>
          <!-- the waveform has the rest of the second line to itself, clear of the words -->
          <span class="second">
            {#if artists[index]}<span class="artist">{artists[index]}</span>{/if}
            {#if outlines.known.get(row.path)}
              <svg class="outline" viewBox="0 0 80 100" preserveAspectRatio="none" aria-hidden="true">
                <path d={shape(row.path)} />
                {#if row.current}<path class="done" d={shape(row.path)} style:clip-path="inset(0 {100 - played * 100}% 0 0)" />{/if}
              </svg>
            {/if}
          </span>
        </span>
        <span class="length">{lengths[index] ? clock(lengths[index]!) : ""}</span>
      </button>
    {/each}
  </div>
  <div class="foot">
    <button class="tool" title={t("เปิดไฟล์")} aria-label={t("เปิดไฟล์")} onclick={(e) => { e.currentTarget.blur(); onOpen(); }}><Icon name="folder-open" size={18} /></button>
    {#if chosen}
      <button class="add" title={t("หรือลากไฟล์มาวาง")} onclick={(e) => { e.currentTarget.blur(); chooseSongs(chosen.name); }}>{t("+ เพิ่มเพลง")}</button>
    {:else}
      <span class="space"></span>
    {/if}
    <button class="tool" title={`${t("ตั้งค่า")} (Ctrl + ,)`} aria-label={t("ตั้งค่า")} onclick={(e) => { e.currentTarget.blur(); onSettings(); }}><Icon name="settings" size={18} /></button>
  </div>
</div>

{#if menu}
  <div class="shade" role="presentation" onpointerdown={() => (menu = null)}></div>
  <div class="menu" role="menu" bind:offsetWidth={menuWidth} bind:offsetHeight={menuHeight}
       style:left="{Math.max(4, Math.min(menu.x, window.innerWidth - menuWidth - 4))}px"
       style:top="{Math.max(4, Math.min(menu.y, window.innerHeight - menuHeight - 4))}px">
    {#if menu.list}
      <button role="menuitem" onclick={() => { send("playlist_sort", { name: menu!.list }); menu = null; }}>{t("เรียงตามชื่อ")}</button>
      <button role="menuitem" onclick={() => ask(menu!.list!)}>{t("เปลี่ยนชื่อ")}</button>
      <!-- a list takes work to make: it is asked for twice -->
      <button role="menuitem" class="danger" onclick={() => { if (!sure) sure = true; else { send("playlist_delete", { name: menu!.list }); menu = null; } }}>
        {t(sure ? "กดอีกครั้งเพื่อลบ (ไฟล์เพลงยังอยู่)" : "ลบเพลย์ลิสต์")}
      </button>
    {:else if menu.song}
      {#each playlists.all.filter((l) => l.name !== tab) as one (one.name)}
        <button role="menuitem" onclick={() => { send("playlist_add", { name: one.name, paths: [menu!.song] }); menu = null; }}>
          {t("เพิ่มใน {list}", { list: one.name })}
        </button>
      {/each}
      <button role="menuitem" onclick={() => ask(null, menu!.song)}>{t("เพิ่มในเพลย์ลิสต์ใหม่…")}</button>
      {#if chosen}
        <button role="menuitem" class="danger" onclick={() => { send("playlist_remove", { name: chosen.name, path: menu!.song }); menu = null; }}>
          {t("เอาออกจากเพลย์ลิสต์นี้")}
        </button>
      {/if}
    {/if}
  </div>
{/if}

<style>
  .songlist { display: flex; flex: 1; min-height: 0; flex-direction: column; --accent: var(--a, #a78bfa); }
  .heading { display: flex; flex: none; align-items: center; gap: 6px; padding: 10px 10px 8px; cursor: grab; }
  .grip { flex: none; opacity: 0.45; }
  .tabs { display: flex; flex: 1; min-width: 0; gap: 6px; overflow-x: auto; }
  .tabs::-webkit-scrollbar { display: none; }
  button { border: 0; color: #fff; background: transparent; cursor: pointer; }
  .tab { flex: none; max-width: 160px; height: 28px; overflow: hidden; padding: 0 12px; border-radius: 14px; white-space: nowrap; text-overflow: ellipsis; font-size: 13px;
         background: rgba(255, 255, 255, 0.09); }
  .tab:hover { background: rgba(255, 255, 255, 0.17); }
  .tab[aria-selected="true"] { color: #14101f; font-weight: 700; background: var(--accent); }
  input { flex: none; width: 130px; height: 28px; box-sizing: border-box; padding: 0 12px; border: 1px solid var(--accent); border-radius: 14px; outline: 0; color: #fff; background: #1d1a36; font-size: 13px; }
  .pop { display: grid; place-items: center; flex: none; width: 28px; height: 28px; border-radius: 14px; opacity: 0.7; }
  .pop:hover { background: rgba(255, 255, 255, 0.12); }
  .problem { flex: none; padding: 0 16px 4px; color: #ffb4a8; font-size: 12px; }
  .songs { flex: 1; min-height: 0; overflow-y: auto; padding: 0 8px 4px; }
  .song { display: flex; width: 100%; height: 46px; gap: 12px; align-items: center; padding: 0 10px; border-radius: 12px; text-align: left; }
  .second { display: flex; align-items: center; gap: 8px; height: 16px; min-width: 0; }
  .outline { flex: 1; min-width: 0; height: 14px; fill: rgba(255, 255, 255, 0.28); }
  /* the playing one fills as it goes */
  .outline .done { fill: var(--accent); }
  .song:hover { background: rgba(255, 255, 255, 0.08); }
  .song.current { background: color-mix(in srgb, var(--accent) 18%, transparent); }
  .lifted { opacity: 0.4; }
  /* where the dragged song would land */
  .above { box-shadow: 0 -2px 0 var(--accent); }
  .below { box-shadow: 0 2px 0 var(--accent); }
  .tile { position: relative; display: grid; place-items: center; flex: none; width: 34px; height: 34px; overflow: hidden; border-radius: 9px;
          background: linear-gradient(145deg, color-mix(in srgb, var(--accent) 45%, #1c1a30), #1c1a30); }
  .tile img { width: 100%; height: 100%; object-fit: cover; }
  /* over the cover, darkened so that the beat shows on any picture */
  .tile img + .beat { position: absolute; inset: 0; height: auto; justify-content: center; padding: 10px 0; background: rgba(0, 0, 0, 0.5); }
  .beat { display: flex; align-items: flex-end; gap: 2px; height: 14px; }
  .beat i { width: 3px; height: 100%; border-radius: 2px; background: #fff; transform-origin: bottom; animation: beat 0.9s ease-in-out infinite alternate; }
  .beat i:nth-child(2) { animation-delay: -0.5s; }
  .beat i:nth-child(3) { animation-delay: -0.2s; }
  @keyframes beat { from { transform: scaleY(0.25); } }
  .words { display: flex; flex: 1; min-width: 0; flex-direction: column; line-height: 1.3; }
  .name, .artist { overflow: hidden; white-space: nowrap; text-overflow: ellipsis; }
  .current .name { color: var(--accent); font-weight: 700; }
  .artist { flex: none; max-width: 55%; opacity: 0.55; font-size: 12px; }
  .length { opacity: 0.6; font-variant-numeric: tabular-nums; font-size: 12px; }
  .foot { display: flex; flex: none; align-items: center; gap: 8px; padding: 6px 10px 8px; border-top: 1px solid rgba(255, 255, 255, 0.09); }
  .tool { display: grid; place-items: center; flex: none; width: 34px; height: 34px; border-radius: 17px; }
  .tool:hover { background: rgba(255, 255, 255, 0.12); }
  .space { flex: 1; }
  .add { flex: 1; padding: 6px; border: 1px dashed rgba(255, 255, 255, 0.25); border-radius: 12px; font-size: 13px; }
  .add:hover { border-color: var(--accent); }
  .shade { position: fixed; inset: 0; z-index: 12; }
  .menu { position: fixed; z-index: 13; display: flex; flex-direction: column; min-width: 190px; max-width: 300px; max-height: calc(100vh - 8px); overflow-y: auto; padding: 6px; border: 1px solid #3a365a; border-radius: 14px; background: #1d1a36; }
  .menu button { padding: 6px 12px; border-radius: 8px; text-align: left; }
  .menu button:hover { background: rgba(255, 255, 255, 0.12); }
  .menu .danger { color: #ffb4a8; }
</style>
