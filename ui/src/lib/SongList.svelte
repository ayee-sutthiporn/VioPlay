<script lang="ts">
  // The songs of the folder, under the player or in the window the list was pulled out into. Its heading is the handle.
  import { t } from "./i18n.svelte";
  import { clock, send, type Snapshot } from "./api";
  import Icon from "./Icon.svelte";

  let { view, apart }: { view: Snapshot; apart: boolean } = $props();
  const names = $derived(view.playlist.map((i) => i.name).join("\n"));
  const current = $derived(view.playlist.findIndex((i) => i.current));
  const playing = $derived(view.state === "playing");
  let lengths = $state<(number | null)[]>([]);
  let list: HTMLElement;
  let pressed: { x: number; y: number } | null = null;

  // read lengths again only when the folder's files change, not on every snapshot
  $effect(() => {
    names;
    lengths = [];
    send("durations").then((found) => (lengths = found as (number | null)[]));
  });
  $effect(() => {
    if (current >= 0) list?.children[current]?.scrollIntoView({ block: "nearest" });
  });

  function down(e: PointerEvent) {
    pressed = e.button === 0 ? { x: e.clientX, y: e.clientY } : null;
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
  const jump = (index: number) => send("jump", { index });
</script>

<div class="heading">
  <div class="handle" role="presentation" title={t(hint)} onpointerdown={down} onpointermove={move} ondblclick={swap}>
    {t("รายการเพลง")} <span>({view.playlist.length})</span>
  </div>
  <button title={t(apart ? "เก็บรายการกลับเข้าเครื่องเล่น" : "แยกรายการเป็นหน้าต่าง")}
          aria-label={t(apart ? "เก็บรายการกลับเข้าเครื่องเล่น" : "แยกรายการเป็นหน้าต่าง")}
          onclick={(e) => { swap(); e.currentTarget.blur(); }}><Icon name={apart ? "shrink" : "expand"} size={16} /></button>
</div>
<div class="songs" bind:this={list}>
  {#each view.playlist as item, index}
    <!-- a click from the keyboard has no count: Enter plays as a double click does -->
    <button class={{ current: item.current }} title={t("ดับเบิลคลิกเพื่อเล่น")} ondblclick={() => jump(index)}
            onclick={(e) => { if (e.detail === 0) jump(index); else e.currentTarget.blur(); }}>
      <span class="order">{#if item.current && playing}<Icon name="play" size={12} />{:else}{index + 1}{/if}</span>
      <span class="name">{item.name}</span>
      <span class="length">{lengths[index] ? clock(lengths[index]!) : ""}</span>
    </button>
  {/each}
</div>

<style>
  .heading { display: flex; flex: none; align-items: center; margin-top: 4px; padding-right: 8px; border-top: 1px solid #2c2850; }
  .handle { flex: 1; padding: 5px 16px 4px; font-weight: 700; cursor: grab; }
  .handle span { font-weight: 400; opacity: 0.6; }
  .songs { flex: 1; min-height: 0; overflow-y: auto; padding: 0 8px 4px; }
  button { display: grid; place-items: center; border: 0; color: #fff; background: transparent; cursor: pointer; }
  button:hover { background: rgba(255, 255, 255, 0.1); }
  .heading button { width: 26px; height: 26px; border-radius: 13px; opacity: 0.7; }
  .songs button { display: flex; width: 100%; height: 30px; gap: 8px; align-items: center; padding: 0 8px; border-radius: 9px; text-align: left; }
  .songs button.current { background: rgba(124, 92, 255, 0.4); }
  .order { display: grid; justify-content: end; flex: none; width: 24px; opacity: 0.6; font-variant-numeric: tabular-nums; font-size: 13px; }
  .name { flex: 1; min-width: 0; overflow: hidden; white-space: nowrap; text-overflow: ellipsis; }
  .length { opacity: 0.7; font-variant-numeric: tabular-nums; font-size: 13px; }
</style>
