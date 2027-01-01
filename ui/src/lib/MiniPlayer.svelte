<script lang="ts">
  // The page of the small floating window: a bar with the cover, the waves and the buttons, or a round bubble whose
  // buttons come up under the pointer. Dragged anywhere that is not a button.
  import { onMount } from "svelte";
  import { getCurrentWindow } from "@tauri-apps/api/window";
  import { empty, send, type Settings, type Snapshot, type TrackInfo, hear } from "./api";
  import { decode, type Waves } from "./bars";
  import { setLanguage, t } from "./i18n.svelte";
  import { action } from "./keys";
  import { plain, tintOf, type Tint } from "./tint";
  import Visualizer from "./Visualizer.svelte";
  import Icon from "./Icon.svelte";

  let view = $state<Snapshot>(empty);
  let bubble = $state(false);
  let pinned = $state(true);
  let info = $state<TrackInfo | null>(null);
  let waves = $state.raw<Waves | null>(null);
  let tint = $state.raw<Tint>(plain);
  let step = 5;
  let pressed: { x: number; y: number } | null = null;

  const path = $derived(view.path);
  const playing = $derived(view.state === "playing");
  const title = $derived(info?.title ?? view.title);
  const played = $derived(view.length_ms ? Math.min(1, view.time_ms / view.length_ms) : 0);
  const ring = 2 * Math.PI * 47;

  $effect(() => {
    const song = path;
    info = null;
    waves = null;
    if (!song) return;
    send("track_info", { path: song }).then(async (found) => {
      if (song !== path) return;
      info = found as TrackInfo;
      const next = info.cover ? await tintOf(info.cover) : plain;
      if (song === path) tint = next;
    });
    send("track_waves", { path: song }).then((found) => {
      const sent = found as { bars: string; wave: string; peaks: string } | null;
      if (song === path && sent) waves = { bars: decode(sent.bars), wave: decode(sent.wave), peaks: decode(sent.peaks) };
    });
  });

  // the shape and the language may have changed since this window was last up
  function read() {
    send("mini_shape").then((found) => ({ bubble, pinned } = found as { bubble: boolean; pinned: boolean }));
    send("get_settings").then((found) => {
      const settings = found as Settings;
      step = settings.seek_step_seconds;
      setLanguage(settings.language);
    });
  }

  const expand = () => send("mini_close");
  const shut = () => getCurrentWindow().close();
  const swap = () => send("mini_switch").then((found) => (bubble = found as boolean));
  const pin = () => send("mini_pin").then((found) => (pinned = found as boolean));
  const release = (e: Event) => (e.currentTarget as HTMLElement).blur();
  const onButton = (e: Event) => !!(e.target as HTMLElement).closest(".control");

  function down(e: PointerEvent) {
    pressed = e.button === 0 && !onButton(e) ? { x: e.clientX, y: e.clientY } : null;
  }
  // only a real move drags, so that a double click still reaches us
  function move(e: PointerEvent) {
    if (pressed && e.buttons === 1 && Math.hypot(e.clientX - pressed.x, e.clientY - pressed.y) > 4) {
      pressed = null;
      getCurrentWindow().startDragging();
    }
  }

  function keydown(e: KeyboardEvent) {
    if (e.altKey) return;
    if (e.code === "Escape") return void expand();
    const found = action(e.code, e.ctrlKey, step);
    if (!found || (e.code.endsWith("Enter") && (e.target as HTMLElement).closest?.("button"))) return;
    const [command, args] = found;
    if (command === "volume_by") send("set_volume", { percent: view.volume + (args.step as number) });
    else if (["toggle", "toggle_mute", "seek_by", "seek_to", "step"].includes(command)) send(command, args);
    else return;
    e.preventDefault();
  }

  onMount(() => {
    read();
    const stop = hear<Snapshot>("snapshot", (found) => (view = found));
    return () => stop.then((off) => off());
  });
</script>

<svelte:window onkeydown={keydown} onfocus={read} oncontextmenu={(e) => e.preventDefault()}
               onwheel={(e) => send("set_volume", { percent: view.volume + (e.deltaY < 0 ? 5 : -5) })} />

{#snippet button(name: string, icon: "backward" | "forward" | "play" | "pause" | "expand" | "swap" | "close" | "pin" | "unpin", size: number, run: () => void, extra = "")}
  <button class="control {extra}" title={t(name)} aria-label={t(name)} onclick={(e) => { run(); release(e); }}><Icon name={icon} {size} /></button>
{/snippet}
{#snippet pinning()}{@render button(pinned ? "เลิกอยู่บนสุด" : "อยู่บนสุดเสมอ", pinned ? "pin" : "unpin", 13, pin, pinned ? "" : "off")}{/snippet}
{#snippet previous()}{@render button("ก่อนหน้า", "backward", bubble ? 14 : 16, () => send("step", { offset: -1 }))}{/snippet}
{#snippet next()}{@render button("ถัดไป", "forward", bubble ? 14 : 16, () => send("step", { offset: 1 }))}{/snippet}
{#snippet cover()}
  {#if info?.cover}<img src={info.cover} alt="" draggable="false" />{:else}<Icon name="notes" size={34} />{/if}
{/snippet}
{#snippet wave(style: "mirror" | "circle")}
  <div class="wave"><Visualizer {style} colour="cover" {tint} data={waves} {playing} time={view.time_ms} length={view.length_ms} onClick={() => {}} onMenu={() => {}} /></div>
{/snippet}

<div class={["mini", bubble ? "bubble" : "bar"]} role="presentation" title={bubble ? title : ""} style:--a={tint[0]} style:--b={tint[1]}
     onpointerdown={down} onpointermove={move} ondblclick={(e) => { if (!onButton(e)) expand(); }}>
  {#if bubble}
    {@render wave("circle")}
    <div class="disc">{@render cover()}</div>
    <svg class="ring" viewBox="0 0 150 150">
      <circle cx="75" cy="75" r="47" />
      <circle class="done" cx="75" cy="75" r="47" stroke-dasharray="{ring * played} {ring}" transform="rotate(-90 75 75)" />
    </svg>
    <div class="over">
      {@render button("ขยาย", "expand", 14, expand)}
      <div class="row">
        {@render previous()}
        {@render button("เล่น / หยุด", playing ? "pause" : "play", 24, () => send("toggle"))}
        {@render next()}
      </div>
      <div class="row">
        {@render button("สลับรูปแบบ", "swap", 13, swap)}
        {@render pinning()}
        {@render button("ปิดโปรแกรม", "close", 13, shut)}
      </div>
    </div>
  {:else}
    <div class="art">{@render cover()}</div>
    <div class="about">
      <div class="title" {title}>{title}</div>
      <div class="artist">{info?.artist ?? ""}</div>
      {@render wave("mirror")}
    </div>
    <div class="side">
      <div class="row small">
        {@render pinning()}
        {@render button("สลับรูปแบบ", "swap", 13, swap)}
        {@render button("ขยาย", "expand", 13, expand)}
        {@render button("ปิดโปรแกรม", "close", 13, shut)}
      </div>
      <div class="row">
        {@render previous()}
        {@render button("เล่น / หยุด", playing ? "pause" : "play", 14, () => send("toggle"), "main")}
        {@render next()}
      </div>
    </div>
    <div class="progress" style:width="{played * 100}%"></div>
  {/if}
</div>

<style>
  :global(html), :global(body) { margin: 0; overflow: hidden; background: transparent; }
  :global(body) { color: #fff; font: 13px/1.4 "Noto Sans Thai Variable", "Segoe UI", "Microsoft YaHei UI", sans-serif; user-select: none; -webkit-font-smoothing: antialiased; }
  .mini { position: fixed; inset: 0; cursor: grab; }
  button { display: grid; place-items: center; width: 28px; height: 28px; padding: 0; border: 0; border-radius: 50%; color: #fff; background: transparent; cursor: pointer; }
  button:hover { background: rgba(255, 255, 255, 0.18); }
  .row { display: flex; align-items: center; justify-content: center; gap: 4px; }
  img { width: 100%; height: 100%; object-fit: cover; }
  .wave { pointer-events: none; }

  .bar { display: flex; align-items: center; gap: 10px; box-sizing: border-box; overflow: hidden; padding: 10px; border: 1px solid rgba(255, 255, 255, 0.14); border-radius: 18px;
         background: radial-gradient(circle at 12% 40%, color-mix(in srgb, var(--a) 40%, transparent), transparent 55%),
                     radial-gradient(circle at 90% 60%, color-mix(in srgb, var(--b) 36%, transparent), transparent 55%), #14111f; }
  .art { display: grid; place-items: center; flex: none; width: 74px; height: 74px; overflow: hidden; border-radius: 13px; background: linear-gradient(160deg, var(--a), var(--b)); }
  .about { flex: 1; min-width: 0; }
  .title, .artist { overflow: hidden; white-space: nowrap; text-overflow: ellipsis; }
  .title { font-size: 14px; font-weight: 700; }
  .artist { height: 17px; font-size: 11px; opacity: 0.65; }
  .bar .wave { height: 24px; margin-top: 2px; }
  .side { display: flex; flex: none; flex-direction: column; align-items: flex-end; gap: 8px; }
  .small { gap: 0; opacity: 0.75; }
  .small button { width: 24px; height: 24px; }
  .mini :global(.off) { opacity: 0.5; }
  .bar .main { width: 32px; height: 32px; color: #14101f; background: #fff; }
  .progress { position: absolute; bottom: 0; left: 0; height: 3px; background: linear-gradient(90deg, var(--a), var(--b)); }

  .bubble .wave { position: absolute; inset: 0; }
  .disc { display: grid; place-items: center; position: absolute; top: 30px; left: 30px; width: 90px; height: 90px; overflow: hidden; border-radius: 50%;
          background: linear-gradient(160deg, var(--a), var(--b));
          /* a dark rim, so that the ring of the song's time shows on any desktop */
          box-shadow: 0 0 0 5px rgba(20, 17, 31, 0.88); }
  .ring { position: absolute; inset: 0; pointer-events: none; }
  .ring circle { fill: none; stroke: rgba(255, 255, 255, 0.25); stroke-width: 3; }
  .ring .done { stroke: #fff; }
  .over { position: absolute; top: 30px; left: 30px; display: flex; flex-direction: column; align-items: center; justify-content: center; width: 90px; height: 90px;
          border-radius: 50%; background: rgba(13, 10, 22, 0.76); opacity: 0; }
  .over .row { gap: 1px; }
  .over button { width: 26px; height: 24px; }
  .over .row button:nth-child(2):nth-last-child(2) { width: 32px; height: 32px; }
  .bubble:hover .over, .over:focus-within { opacity: 1; }
</style>
