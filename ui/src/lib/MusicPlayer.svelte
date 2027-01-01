<script lang="ts">
  // The face of the app while a song plays: tall, in the colours of the song's cover, the song on top with the waves
  // moving to it and the song lists below. With the list pulled out into its own window, only the top is left.
  import { onMount } from "svelte";
  import { t } from "./i18n.svelte";
  import { clock, send, type Snapshot, type TrackInfo, hear } from "./api";
  import { decode, type Waves } from "./bars";
  import { colours, known, styles, type Colour, type Style } from "./visualizer";
  import Visualizer from "./Visualizer.svelte";
  import WaveMenu from "./WaveMenu.svelte";
  import Icon from "./Icon.svelte";
  import SongList from "./SongList.svelte";
  import SoundPanel from "./SoundPanel.svelte";
  import { plain, tintOf, type Tint } from "./tint";

  let { view, step, onOpen, onSettings }: { view: Snapshot; step: number; onOpen: () => void; onSettings: () => void } = $props();

  // read from the snapshot through these, so that the work below runs only when the song changes
  const path = $derived(view.path);
  const playing = $derived(view.state === "playing");

  let info = $state<TrackInfo | null>(null);
  let waves = $state.raw<Waves | null>(null);
  let style = $state<Style>(known(localStorage.getItem("vioplay.music.wave"), styles.map(([id]) => id), "mirror"));
  let colour = $state<Colour>(known(localStorage.getItem("vioplay.music.colour"), colours.map((c) => c.id), "cover"));
  let choosing = $state<{ x: number; y: number } | null>(null);
  $effect(() => {
    localStorage.setItem("vioplay.music.wave", style);
    localStorage.setItem("vioplay.music.colour", colour);
  });
  let loud = $state(false); // the volume slider is out
  let tuning = $state(false); // the sound panel is open
  let apart = $state(false);
  let wide = $state(false); // the list beside the song instead of under it
  let left = $state(false); // and on its left
  type Layout = { apart: boolean; wide: boolean; left: boolean };
  const lay = (found: Layout) => ({ apart, wide, left } = found);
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
  const cover = $derived(info?.cover ?? null);
  let tint = $state.raw<Tint>(plain);
  $effect(() => {
    const picture = cover;
    if (!picture) return void (tint = plain);
    tintOf(picture).then((found) => { if (picture === cover) tint = found; });
  });
  // Escape puts the volume slider away only, before it reaches the player and leaves the song
  $effect(() => {
    if (!loud) return;
    const key = (e: KeyboardEvent) => {
      if (e.code !== "Escape") return;
      e.stopImmediatePropagation();
      loud = false;
    };
    window.addEventListener("keydown", key, true);
    return () => window.removeEventListener("keydown", key, true);
  });
  onMount(() => {
    const stop = hear<Layout>("player-layout", lay);
    send("player_layout").then((found) => lay(found as Layout));
    return () => stop.then((off) => off());
  });
  // the window is as high as this when the list is not in it (title bar and a little room below included)
  $effect(() => {
    if (headHeight && !wide) send("fit_player", { height: 32 + headHeight + 10 });
  });

  /** Only the whole track's outline answers a click: it moves through the song. Styles are chosen from the right-click menu. */
  function touch(at: number) {
    if (style === "track") send("seek_to", { ms: Math.round(Math.min(1, Math.max(0, at)) * view.length_ms) });
  }

  const repeats = { off: ["all", "เล่นซ้ำ: ปิด"], all: ["one", "เล่นซ้ำ: ทั้งหมด"], one: ["off", "เล่นซ้ำ: เพลงเดียว"] } as const;
</script>

<div class={["music", { wide, flip: left }]} style:--a={tint[0]} style:--b={tint[1]} style:--c={tint[2]}>
  <div class="glow"></div>
  <div class="head" bind:offsetHeight={headHeight}>
  <div class="top">
    <!-- the volume keeps out of the way, so that it is not taken for the song's own bar -->
    <button class={{ open: loud }} title={`${t("ระดับเสียง")} ${view.volume}`} aria-label={t("ระดับเสียง")} aria-expanded={loud}
            onclick={(e) => { loud = !loud; release(e); }}><Icon name={view.muted ? "speaker-off" : "speaker"} /></button>
    <button class={{ open: tuning }} title={t("ปรับแต่งเสียง")} aria-label={t("ปรับแต่งเสียง")} aria-expanded={tuning}
            onclick={(e) => { tuning = !tuning; loud = false; release(e); }}><Icon name="sliders" /></button>
    <button class="turn" title={t(wide ? "แบบแนวตั้ง" : "แบบแนวนอน")} aria-label={t(wide ? "แบบแนวตั้ง" : "แบบแนวนอน")}
            onclick={(e) => { send("set_player_wide", { on: !wide }); release(e); }}><Icon name={wide ? "rows" : "columns"} /></button>
  </div>

  {#snippet waveform()}
    <Visualizer {style} {colour} {tint} data={waves} {playing} time={view.time_ms} length={view.length_ms} onClick={touch}
                onMenu={(x, y) => (choosing = { x, y })} />
  {/snippet}

  {#if loud}
    <div class="shade" role="presentation" onpointerdown={() => (loud = false)}></div>
    <div class="loud">
      <span class="number">{view.volume}</span>
      <div class="upright">
        <input type="range" min="0" max={view.max_volume} value={view.volume} aria-label={t("ระดับเสียง")}
               style:--fill="{(view.volume / view.max_volume) * 100}%" oninput={(e) => send("set_volume", { percent: value(e) })} onchange={release} />
      </div>
      <button title={t("ปิดเสียง")} aria-label={t("ปิดเสียง")} aria-pressed={view.muted}
              onclick={(e) => { send("toggle_mute"); release(e); }}><Icon name={view.muted ? "speaker-off" : "speaker"} size={18} /></button>
    </div>
  {/if}

  <div class="song">
    <div class={["art", { round: style === "circle" }]}>
      <div class="cover">
        {#if info?.cover}<img src={info.cover} alt="" />{:else}<Icon name="notes" size={style === "circle" ? 44 : 64} />{/if}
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

  </div>

  {#if !apart}<div class="panel-list"><SongList {view} {apart} {wide} {onOpen} {onSettings} /></div>{/if}
</div>

{#if tuning}<SoundPanel {view} onClose={() => (tuning = false)} />{/if}

{#if choosing}
  <WaveMenu x={choosing.x} y={choosing.y} {style} {colour} onStyle={(s) => (style = s)} onColour={(c) => (colour = c)}
            onClose={() => (choosing = null)} />
{/if}

<style>
  .music { position: fixed; inset: var(--top, 32px) 0 0; display: flex; flex-direction: column; overflow: hidden; background: #120f1e; color-scheme: dark; }
  /* the cover's colours, soft behind the upper half */
  .glow { position: absolute; top: -80px; right: -80px; left: -80px; height: 580px; opacity: 0.5; filter: blur(36px); pointer-events: none;
          background: radial-gradient(circle at 28% 34%, var(--a), transparent 52%), radial-gradient(circle at 76% 46%, var(--b), transparent 55%),
                      radial-gradient(circle at 50% 78%, var(--c), transparent 50%); }
  .head { position: relative; display: flex; flex: none; flex-direction: column; width: 100%; max-width: 460px; align-self: center; padding-bottom: 8px; }
  .top, .seek, .controls { display: flex; flex: none; align-items: center; gap: 10px; padding: 0 20px; }
  .top { position: absolute; z-index: 1; top: 6px; right: 0; left: 0; gap: 2px; padding: 0 8px; }
  .top .open { background: rgba(255, 255, 255, 0.18); }
  button { display: grid; place-items: center; border: 0; border-radius: 17px; min-width: 34px; height: 34px; padding: 0 6px; color: #fff; background: transparent; cursor: pointer; }
  button:hover { background: rgba(255, 255, 255, 0.14); }
  .song { display: flex; flex: none; flex-direction: column; align-items: center; gap: 10px; padding: 18px 20px 0; }
  .cover { display: grid; place-items: center; flex: none; width: 160px; height: 160px; border-radius: 24px; overflow: hidden; color: #fff;
           background: linear-gradient(160deg, var(--a), var(--b)); box-shadow: 0 20px 44px rgba(0, 0, 0, 0.55); }
  .cover img { width: 100%; height: 100%; object-fit: cover; }
  .art { position: relative; flex: none; }
  .art.round { display: grid; place-items: center; width: 184px; height: 184px; margin: -8px 0; }
  .round .cover { width: 112px; height: 112px; border-radius: 50%; }
  .ring { position: absolute; inset: 0; }
  .about { width: 100%; min-width: 0; text-align: center; }
  .title { overflow: hidden; white-space: nowrap; text-overflow: ellipsis; font-size: 21px; font-weight: 700; }
  .under { min-height: 20px; overflow: hidden; white-space: nowrap; text-overflow: ellipsis; opacity: 0.7; font-size: 13px; }
  .waves { flex: none; height: 50px; margin: 6px 24px 4px; }
  .silent { align-self: center; height: 22px; margin: 6px 0 2px; font-size: 12px; opacity: 0.5; }
  .time { font-variant-numeric: tabular-nums; font-size: 12px; opacity: 0.75; }
  .controls { justify-content: center; gap: 16px; padding-top: 4px; }
  .controls button { min-width: 42px; height: 42px; border-radius: 21px; }
  .controls .on { color: var(--a); background: color-mix(in srgb, var(--a) 22%, transparent); }
  .controls .main { width: 56px; height: 56px; border-radius: 28px; color: #14101f; background: #fff; box-shadow: 0 6px 24px color-mix(in srgb, var(--a) 55%, transparent); }
  .shade { position: fixed; inset: var(--top, 32px) 0 0; z-index: 2; }
  .loud { position: absolute; z-index: 3; top: 44px; left: 8px; display: flex; flex-direction: column; align-items: center; gap: 6px; width: 40px; padding: 8px 0 4px;
          border: 1px solid rgba(255, 255, 255, 0.14); border-radius: 20px; background: rgba(20, 17, 31, 0.96); box-shadow: 0 12px 28px rgba(0, 0, 0, 0.5); }
  /* the slider is a flat one stood on its end */
  .upright { position: relative; width: 16px; height: 110px; }
  .upright input { position: absolute; top: 47px; left: -47px; width: 110px; transform: rotate(-90deg); }
  .number { font-variant-numeric: tabular-nums; font-size: 12px; opacity: 0.75; }
  input { flex: 1; min-width: 0; appearance: none; height: 16px; margin: 0; background: transparent; cursor: pointer; }
  input::-webkit-slider-runnable-track { height: 5px; border-radius: 3px;
    background: linear-gradient(90deg, var(--a), var(--b)) 0 / var(--fill) 100% no-repeat, rgba(255, 255, 255, 0.18); }
  input::-webkit-slider-thumb { appearance: none; width: 13px; height: 13px; margin-top: -4px; border-radius: 50%; background: #fff; }
  .top .turn { margin-left: auto; }
  /* across: the song on the left, the lists taking the rest */
  .wide { flex-direction: row; }
  .wide.flip { flex-direction: row-reverse; }
  .wide .glow { bottom: 0; height: auto; }
  .wide .head { justify-content: center; align-self: stretch; width: clamp(340px, 40%, 440px); }
  .wide .cover { width: clamp(130px, calc(100vh - 350px), 220px); height: auto; aspect-ratio: 1; }
  .wide .round .cover { width: 112px; }
  .wide .panel-list { border-radius: 0; }
  .panel-list { position: relative; display: flex; flex: 1; min-width: 0; min-height: 0; flex-direction: column; border-radius: 22px 22px 0 0; background: rgba(12, 10, 21, 0.86); }
</style>
