<script lang="ts">
  // The canvas the sound is drawn on. It fills whatever it is put in.
  import { t } from "./i18n.svelte";
  import type { Waves } from "./bars";
  import { advance, atRest, moving, paint, type Colour, type Style } from "./visualizer";

  let { style, colour, tint, data, playing, time, length, onClick, onMenu }:
    { style: Style; colour: Colour; tint: readonly string[]; data: Waves | null; playing: boolean; time: number; length: number;
      onClick: (at: number) => void; onMenu: (x: number, y: number) => void } = $props();

  let canvas: HTMLCanvasElement;
  let width = $state(0);
  let height = $state(0);
  let motion = atRest();
  // the player reports five times a second; between reports the clock is carried on here
  let reported = { ms: 0, at: 0 };
  $effect(() => { reported = { ms: time, at: performance.now() }; });
  // paused, only a seek changes the picture
  const still = $derived(playing ? -1 : time);

  $effect(() => {
    const scene = { style, colour, tint, data, playing, total: length };
    still; width; height; // drawn again when any of these change
    let last = performance.now(), frame = 0;
    const draw = (now: number) => {
      const ms = reported.ms + (scene.playing ? Math.min(now - reported.at, 500) : 0);
      motion = advance(motion, scene.data, ms, scene.playing, Math.min(0.1, (now - last) / 1000));
      last = now;
      paint(canvas, { style: scene.style, colour: scene.colour, tint: scene.tint, motion, peaks: scene.data?.peaks ?? null,
                      played: scene.total ? Math.min(1, ms / scene.total) : 0 });
      // paused, the waves sink and then nothing is drawn any more
      if (scene.playing || (scene.style !== "track" && moving(motion))) frame = requestAnimationFrame(draw);
    };
    frame = requestAnimationFrame(draw);
    return () => cancelAnimationFrame(frame);
  });

  function click(e: MouseEvent) {
    onClick(e.offsetX / canvas.clientWidth);
    canvas.blur();
  }
  function menu(e: MouseEvent) {
    e.preventDefault();
    onMenu(e.clientX, e.clientY);
  }
  const hint = $derived(style === "track" ? "คลิกเพื่อเลื่อนไปยังจุดนั้น · คลิกขวาเลือกแบบและสี" : "คลิกขวาเลือกแบบและสี");
</script>

<button class={["visualizer", { track: style === "track" }]} title={t(hint)} aria-label={t(hint)} onclick={click} oncontextmenu={menu}
        bind:clientWidth={width} bind:clientHeight={height}>
  <canvas bind:this={canvas}></canvas>
</button>

<style>
  .visualizer:not(.track) { cursor: default; }
  .visualizer { display: block; width: 100%; height: 100%; margin: 0; padding: 0; border: 0; background: transparent; cursor: pointer; }
  canvas { display: block; width: 100%; height: 100%; pointer-events: none; }
</style>
