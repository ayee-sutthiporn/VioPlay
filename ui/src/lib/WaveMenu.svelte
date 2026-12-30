<script lang="ts">
  // Right click on the waves: how they are drawn and in what colour.
  import { t } from "./i18n.svelte";
  import { colours, styles, type Colour, type Style } from "./visualizer";

  let { x, y, style, colour, onStyle, onColour, onClose }:
    { x: number; y: number; style: Style; colour: Colour; onStyle: (style: Style) => void; onColour: (colour: Colour) => void; onClose: () => void } = $props();
  let width = $state(0);
  let height = $state(0);

  // Escape closes the menu only, before it reaches the player and leaves the song
  $effect(() => {
    const key = (e: KeyboardEvent) => {
      if (e.code !== "Escape") return;
      e.stopImmediatePropagation();
      onClose();
    };
    window.addEventListener("keydown", key, true);
    return () => window.removeEventListener("keydown", key, true);
  });
</script>

<div class="shade" role="presentation" onpointerdown={onClose}></div>
<div class="menu" bind:offsetWidth={width} bind:offsetHeight={height}
     style:left="{Math.max(4, Math.min(x, window.innerWidth - width - 4))}px"
     style:top="{Math.max(36, Math.min(y, window.innerHeight - height - 4))}px">
  <div class="heading">{t("แบบคลื่น")}</div>
  {#each styles as [id, name]}
    <button role="menuitemradio" aria-checked={style === id} onclick={() => { onStyle(id); onClose(); }}>
      <span class="mark">{style === id ? "●" : ""}</span>{t(name)}
    </button>
  {/each}
  <div class="heading">{t("สีคลื่น")}</div>
  <div class="colours">
    {#each colours as choice}
      <button class={["swatch", { on: colour === choice.id }]} title={t(choice.name)} aria-label={t(choice.name)} aria-pressed={colour === choice.id}
              style:background="linear-gradient(135deg, {choice.stops.join(", ")})" onclick={() => onColour(choice.id)}></button>
    {/each}
  </div>
</div>

<style>
  .shade { position: fixed; inset: var(--top, 32px) 0 0; z-index: 3; }
  .menu { position: fixed; z-index: 4; display: flex; flex-direction: column; min-width: 190px; padding: 6px; border: 1px solid #3a365a; border-radius: 14px; background: #1d1a36; }
  .heading { padding: 4px 10px; font-size: 12px; opacity: 0.6; }
  button { border: 0; color: #fff; background: transparent; cursor: pointer; }
  [role="menuitemradio"] { display: flex; gap: 6px; padding: 5px 10px; border-radius: 8px; text-align: left; }
  [role="menuitemradio"]:hover { background: rgba(255, 255, 255, 0.12); }
  .mark { width: 12px; font-size: 10px; line-height: 21px; color: #b98cff; }
  .colours { display: flex; gap: 6px; padding: 4px 10px 6px; }
  .swatch { width: 22px; height: 22px; padding: 0; border-radius: 50%; border: 2px solid transparent; }
  .swatch.on { border-color: #fff; }
</style>
