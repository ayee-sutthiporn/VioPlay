<script lang="ts">
  // The window has no frame of its own from Windows: this is its title bar, and its edges to resize it by.
  import { getCurrentWindow, Window } from "@tauri-apps/api/window";
  import { t } from "./i18n.svelte";
  import { send } from "./api";
  import logo from "./logo.svg?raw";

  let { title, maximized, onHome, onMinimize = null, fixed = false, home }:
    { title: string; maximized: boolean; onHome: () => void; onMinimize?: (() => void) | null; fixed?: boolean; home?: string } = $props();
  // the film's controls lie over its window, which is the one meant; any other page means its own
  const own = async (action: (window: Window) => Promise<void>) => {
    const here = getCurrentWindow();
    await action((here.label === "controls" ? await Window.getByLabel("main") : null) ?? here);
  };
  let pressed: { x: number; y: number } | null = null;
  function down(e: PointerEvent) {
    pressed = e.button === 0 ? { x: e.clientX, y: e.clientY } : null;
  }
  // only a real move drags, so that a double click still reaches us
  function move(e: PointerEvent) {
    if (pressed && e.buttons === 1 && Math.hypot(e.clientX - pressed.x, e.clientY - pressed.y) > 4) {
      pressed = null;
      send("drag_window");
    }
  }
  const edges = ["North", "South", "East", "West", "NorthEast", "NorthWest", "SouthEast", "SouthWest"] as const;
</script>

<div class="titlebar">
  <button class="logo" title={home ?? t("กลับหน้าหลัก")} onclick={(e) => { e.currentTarget.blur(); onHome(); }}>
    <span class="mark">{@html logo}</span>VioPlay
  </button>
  <div class="drag" role="presentation" onpointerdown={down} onpointermove={move} ondblclick={() => { if (!fixed) own((w) => w.toggleMaximize()); }}>
    <span>{title}</span>
  </div>
  <button class="control" title={t(onMinimize ? "ย่อเป็นมินิเพลเยอร์" : "ย่อหน้าต่าง")} aria-label={t("ย่อหน้าต่าง")}
          onclick={(e) => { e.currentTarget.blur(); if (onMinimize) onMinimize(); else own((w) => w.minimize()); }}>
    <svg viewBox="0 0 10 10"><path d="M0 5h10" /></svg>
  </button>
  {#if !fixed}
  <button class="control" title={t(maximized ? "คืนขนาดหน้าต่าง" : "ขยายหน้าต่าง")} aria-label={t("ขยายหน้าต่าง")}
          onclick={(e) => { e.currentTarget.blur(); own((w) => w.toggleMaximize()); }}>
    <svg viewBox="0 0 10 10">
      {#if maximized}<path d="M.5 2.5h7v7h-7zM2.5 2.5v-2h7v7h-2" />{:else}<path d="M.5.5h9v9h-9z" />{/if}
    </svg>
  </button>
  {/if}
  <button class="control close" title={t("ปิด")} aria-label={t("ปิด")} onclick={() => own((w) => w.close())}>
    <svg viewBox="0 0 10 10"><path d="M0 0l10 10M10 0L0 10" /></svg>
  </button>
</div>

{#if !maximized}
  {#each edges as edge}
    <div class="edge {edge}" role="presentation"
         onpointerdown={(e) => { if (e.button === 0) { e.preventDefault(); own((w) => w.startResizeDragging(edge)); } }}></div>
  {/each}
{/if}

<style>
  .titlebar { position: fixed; z-index: 10; top: 0; left: 0; right: 0; height: 32px; display: flex; align-items: stretch; background: #0d0b17; }
  button { display: inline-flex; align-items: center; justify-content: center; border: 0; padding: 0; color: #fff; background: transparent; cursor: pointer; }
  .logo { gap: 8px; padding: 0 12px; font-size: 13px; font-weight: 700; }
  .mark { width: 16px; height: 16px; }
  .mark :global(svg) { display: block; width: 100%; height: 100%; }
  .drag { flex: 1; min-width: 0; display: flex; align-items: center; justify-content: center; padding: 0 12px; }
  .drag span { overflow: hidden; white-space: nowrap; text-overflow: ellipsis; font-size: 13px; opacity: 0.9; }
  .control { width: 46px; }
  .control:hover { background: rgba(255, 255, 255, 0.12); }
  .close:hover { background: #c42b1c; }
  svg { width: 10px; height: 10px; fill: none; stroke: currentColor; stroke-width: 1; }
  .edge { position: fixed; z-index: 11; }
  .North, .South { left: 8px; right: 8px; height: 4px; cursor: ns-resize; }
  .East, .West { top: 8px; bottom: 8px; width: 4px; cursor: ew-resize; }
  .North { top: 0; }
  .South { bottom: 0; }
  .East { right: 0; }
  .West { left: 0; }
  .NorthEast, .NorthWest, .SouthEast, .SouthWest { width: 8px; height: 8px; }
  .NorthEast { top: 0; right: 0; cursor: nesw-resize; }
  .NorthWest { top: 0; left: 0; cursor: nwse-resize; }
  .SouthEast { bottom: 0; right: 0; cursor: nwse-resize; }
  .SouthWest { bottom: 0; left: 0; cursor: nesw-resize; }
</style>
