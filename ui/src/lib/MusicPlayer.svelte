<script lang="ts">
  // The face of the app while a song plays: tall, the song on top with the bars moving to it, the folder's songs below.
  // With the list pulled out into its own window, only the top is left.
  import { onMount } from "svelte";
  import { listen } from "@tauri-apps/api/event";
  import { t } from "./i18n.svelte";
  import { clock, send, type Snapshot, type TrackInfo } from "./api";
  import { decode, type Waves } from "./bars";
  import { after, colours, known, styles, type Colour, type Style } from "./visualizer";
  import Visualizer from "./Visualizer.svelte";
  import WaveMenu from "./WaveMenu.svelte";
  import Icon from "./Icon.svelte";
  import SongList from "./SongList.svelte";

  let { view, step, onHome, onOpen, onSettings }:
    { view: Snapshot; step: number; onHome: () => void; onOpen: () => void; onSettings: () => void } = $props();

  // read from the snapshot through these, so that the work below runs only when the song changes
  const path = $derived(view.path);
  const playing = $derived(view.state === "playing");

  let info = $state<TrackInfo | null>(null);
  let waves = $state.raw<Waves | null>(null);
  let style = $state<Style>(known(localStorage.getItem("vioplay.wave.style"), styles.map(([id]) => id), "bars"));
  let colour = $state<Colour>(known(localStorage.getItem("vioplay.wave.colour"), colours.map((c) => c.id), "purple"));
  let choosing = $state<{ x: number; y: number } | null>(null);
  $effect(() => {
    localStorage.setItem("vioplay.wave.style", style);
    localStorage.setItem("vioplay.wave.colour", colour);
  });
  let apart = $state(false);
  let headHeight = $state(0);
  let dragged = $state<number | null>(null);
  const position = $derived(dragged ?? view.time_ms);
  const title = $derived(info?.title ?? view.title);
  const under = $derived([info?.artist, info?.album].filter(Boolean).join(" · "));
  const value = (e: Event) => Number((e.currentTarget as HTMLInputElement).value);
  // a focused control must not take the arrows and Space away from the player
  const release = (e: Event) => (e.currentTarget as HTMLElement).blur();

  $effect(() => {
    const song = path;
    info = null;
    waves = null;
    if (!song) return;
    send("track_info", { path: song }).then((found) => { if (song === path) info = found as TrackInfo; });
    send("track_waves", { path: song }).then((found) => {
      const sent = found as { bars: string; wave: string; peaks: string } | null;
      if (song === path && sent) waves = { bars: decode(sent.bars), wave: decode(sent.wave), peaks: decode(sent.peaks) };
    });
  });
  onMount(() => {
    const stop = listen<boolean>("songs-apart", (e) => (apart = e.payload));
    send("songs_apart").then((found) => (apart = found as boolean));
    return () => stop.then((off) => off());
  });
  // the window is as high as this when the list is not in it (title bar and a little room below included)
  $effect(() => {
    if (headHeight) send("fit_player", { height: 32 + headHeight + 10 });
  });

  /** A click goes on to the next style, except on the whole track's outline, where it moves through the song. */
  function touch(at: number) {
    if (style === "track") send("seek_to", { ms: Math.round(Math.min(1, Math.max(0, at)) * view.length_ms) });
    else style = after(style);
  }

  const repeats = { off: ["all", "เล่นซ้ำ: ปิด"], all: ["one", "เล่นซ้ำ: ทั้งหมด"], one: ["off", "เล่นซ้ำ: เพลงเดียว"] } as const;
</script>

<div class="music">
  <div class="head" bind:offsetHeight={headHeight}>
  <div class="top">
    <button class="home" onclick={onHome}><Icon name="left" size={18} />{t("หน้าหลัก")}</button>
    <span class="space"></span>
    <button title={t("เปิดไฟล์")} onclick={(e) => { onOpen(); release(e); }}><Icon name="folder-open" /></button>
    <button title={`${t("ตั้งค่า")} (Ctrl + ,)`} onclick={(e) => { onSettings(); release(e); }}><Icon name="settings" /></button>
  </div>

  {#snippet waveform()}
    <Visualizer {style} {colour} data={waves} {playing} time={view.time_ms} length={view.length_ms} onClick={touch}
                onMenu={(x, y) => (choosing = { x, y })} />
  {/snippet}

  <div class="song">
    <div class={["art", { round: style === "circle" }]}>
      <div class="cover">
        {#if info?.cover}<img src={info.cover} alt="" />{:else}<Icon name="notes" size={style === "circle" ? 36 : 44} />{/if}
      </div>
      {#if style === "circle"}<div class="ring">{@render waveform()}</div>{/if}
    </div>
    <div class="about">
      <div class="title" title={title}>{title}</div>
      <div class="under" title={under}>{under}</div>
    </div>
  </div>

  {#if style === "off"}
    <button class="silent" onclick={() => (style = "bars")} oncontextmenu={(e) => { e.preventDefault(); choosing = { x: e.clientX, y: e.clientY }; }}>
      {t("เปิดคลื่นเพลง")}
    </button>
  {:else if style !== "circle"}
    <div class="waves">{@render waveform()}</div>
  {/if}

  <div class="seek">
    <span class="time">{clock(position)}</span>
    <input type="range" min="0" max={Math.max(1, view.length_ms)} value={position}
           style:--fill="{view.length_ms ? (position / view.length_ms) * 100 : 0}%"
           step={step * 1000 > view.length_ms ? 1 : 100}
           oninput={(e) => (dragged = value(e))}
           onchange={(e) => { send("seek_to", { ms: value(e) }); release(e); setTimeout(() => (dragged = null), 400); }} />
    <span class="time">{clock(view.length_ms)}</span>
  </div>

  <div class="controls">
    <button class={{ on: view.shuffle }} title={t("สุ่มเพลง")} aria-pressed={view.shuffle}
            onclick={(e) => { send("set_shuffle", { on: !view.shuffle }); release(e); }}><Icon name="shuffle" /></button>
    <button title={t("ก่อนหน้า")} onclick={(e) => { send("step", { offset: -1 }); release(e); }}><Icon name="backward" size={24} /></button>
    <button class="main" title={t("เล่น / หยุด")} onclick={(e) => { send("toggle"); release(e); }}>
      <Icon name={playing ? "pause" : "play"} size={26} />
    </button>
    <button title={t("ถัดไป")} onclick={(e) => { send("step", { offset: 1 }); release(e); }}><Icon name="forward" size={24} /></button>
    <button class={{ on: view.repeat !== "off" }} title={t(repeats[view.repeat][1])}
            onclick={(e) => { send("set_repeat", { mode: repeats[view.repeat][0] }); release(e); }}>
      <Icon name={view.repeat === "one" ? "repeat-once" : "repeat"} />
    </button>
  </div>

  <div class="loud">
    <button title={t("ปิดเสียง")} onclick={(e) => { send("toggle_mute"); release(e); }}><Icon name={view.muted ? "speaker-off" : "speaker"} /></button>
    <input type="range" min="0" max={view.max_volume} value={view.volume} style:--fill="{(view.volume / view.max_volume) * 100}%"
           oninput={(e) => send("set_volume", { percent: value(e) })} onchange={release} />
    <span class="number">{view.volume}</span>
  </div>

  </div>

  {#if !apart}<SongList {view} {apart} />{/if}
</div>

{#if choosing}
  <WaveMenu x={choosing.x} y={choosing.y} {style} {colour} onStyle={(s) => (style = s)} onColour={(c) => (colour = c)}
            onClose={() => (choosing = null)} />
{/if}

<style>
  .music { position: fixed; inset: var(--top, 32px) 0 0; display: flex; flex-direction: column; background: #14122a; color-scheme: dark; }
  .head { display: flex; flex: none; flex-direction: column; }
  .top, .song, .seek, .controls, .loud { display: flex; flex: none; align-items: center; gap: 10px; padding: 0 16px; }
  .top { gap: 4px; padding: 8px 8px 0; }
  .space { flex: 1; }
  button { display: grid; place-items: center; border: 0; border-radius: 17px; min-width: 34px; height: 34px; padding: 0 6px; color: #fff; background: transparent; cursor: pointer; }
  button:hover { background: rgba(255, 255, 255, 0.12); }
  .home { display: inline-flex; align-items: center; gap: 6px; padding: 0 12px 0 8px; }
  .song { gap: 14px; padding-top: 4px; }
  .cover { display: grid; place-items: center; flex: none; width: 84px; height: 84px; border-radius: 14px; overflow: hidden; background: #26223f; color: #b98cff; }
  .cover img { width: 100%; height: 100%; object-fit: cover; }
  .art { position: relative; flex: none; }
  .art.round { display: grid; place-items: center; width: 128px; height: 128px; margin: -4px 0; }
  .round .cover { width: 76px; height: 76px; border-radius: 50%; }
  .ring { position: absolute; inset: 0; }
  .about { min-width: 0; }
  .title { display: -webkit-box; -webkit-box-orient: vertical; -webkit-line-clamp: 3; line-clamp: 3; overflow: hidden; overflow-wrap: anywhere; font-size: 17px; font-weight: 700; }
  .under { margin-top: 4px; overflow: hidden; white-space: nowrap; text-overflow: ellipsis; opacity: 0.7; }
  .waves { flex: none; height: 54px; margin: 8px 16px 2px; }
  .silent { align-self: center; height: 22px; margin: 6px 0 2px; font-size: 12px; opacity: 0.5; }
  .time { font-variant-numeric: tabular-nums; font-size: 13px; }
  .controls { justify-content: center; gap: 14px; padding-top: 4px; }
  .controls button { min-width: 40px; height: 40px; border-radius: 20px; }
  .controls .on { color: #b98cff; background: rgba(124, 92, 255, 0.22); }
  .controls .main { width: 50px; height: 50px; border-radius: 25px; background: linear-gradient(90deg, #7c5cff, #4f8cff); }
  .loud { padding-top: 2px; }
  .number { width: 26px; text-align: right; font-size: 13px; }
  input { flex: 1; min-width: 0; appearance: none; height: 16px; margin: 0; background: transparent; cursor: pointer; }
  input::-webkit-slider-runnable-track { height: 5px; border-radius: 3px;
    background: linear-gradient(90deg, #7c5cff, #4f8cff) 0 / var(--fill) 100% no-repeat, rgba(255, 255, 255, 0.18); }
  input::-webkit-slider-thumb { appearance: none; width: 13px; height: 13px; margin-top: -4px; border-radius: 50%; background: #fff; }
</style>
