<script lang="ts">
  // The sound of one player: ready-made ones, the viewer's own saved under names, and ten bands to move by hand.
  import { onMount } from "svelte";
  import { t } from "./i18n.svelte";
  import { audioModes, hear, send, type Saved, type Snapshot, type Sound } from "./api";

  let { view, onClose }: { view: Snapshot; onClose: () => void } = $props();
  const bands = ["60", "170", "310", "600", "1k", "3k", "6k", "12k", "14k", "16k"];

  let saved = $state.raw<Saved[]>([]);
  let moving = $state.raw<Sound | null>(null); // what the sliders show while one is held
  let naming = $state<"save" | "rename" | null>(null);
  let name = $state("");
  let sure = $state(false); // the delete button was pressed once
  let taken = $state(false);
  let settle: ReturnType<typeof setTimeout> | undefined;

  const sound = $derived(moving ?? view.sound);
  const mine = $derived(view.audio_mode.startsWith("mine:") ? view.audio_mode.slice(5) : null);

  const load = () => send("sound_list").then((found) => (saved = found as Saved[]));
  onMount(() => {
    load();
    const stop = hear("sounds-changed", load);
    return () => stop.then((off) => off());
  });
  // Escape closes the name box, then the panel, before it reaches the player
  $effect(() => {
    const key = (e: KeyboardEvent) => {
      if (e.code !== "Escape") return;
      e.stopImmediatePropagation();
      if (naming) naming = null;
      else onClose();
    };
    window.addEventListener("keydown", key, true);
    return () => window.removeEventListener("keydown", key, true);
  });

  const release = (e: Event) => (e.currentTarget as HTMLElement).blur();
  function pick(e: Event, command: string, args: Record<string, unknown>) {
    sure = false;
    naming = null;
    send(command, args);
    release(e);
  }

  function move(band: number | null, e: Event, keep: boolean) {
    const to = Number((e.currentTarget as HTMLInputElement).value);
    const next = { preamp: sound.preamp, bands: [...sound.bands] };
    if (band === null) next.preamp = to;
    else next.bands[band] = to;
    moving = next;
    sure = false;
    send("set_sound", { sound: next, keep });
    clearTimeout(settle);
    // the player's word arrives a little later: until then the slider stays where it was left
    if (keep) {
      settle = setTimeout(() => (moving = null), 500);
      release(e);
    }
  }

  function ask(what: "save" | "rename") {
    naming = what;
    name = mine ?? "";
    taken = false;
    sure = false;
  }
  async function done() {
    if (!name.trim()) return;
    if (naming === "save") await send("sound_save", { name, sound: $state.snapshot(sound) });
    else if (!(await send("sound_rename", { name: mine, to: name }))) return void (taken = true);
    naming = null;
  }
  function remove(e: Event) {
    release(e);
    if (!sure) return void (sure = true);
    sure = false;
    send("sound_delete", { name: mine });
  }
  const focus = (box: HTMLInputElement) => { box.focus(); box.select(); };
  const shown = (v: number) => (v > 0 ? "+" : "") + Math.round(v);
</script>

<div class="panel sound">
  <header><b>{t("ปรับแต่งเสียง")}</b><button onclick={onClose}>{t("ปิด")}</button></header>

  <div class="chips">
    {#each audioModes as [mode, label]}
      <button class={{ chosen: view.audio_mode === mode }} onclick={(e) => pick(e, "set_audio_mode", { mode })}>{t(label)}</button>
    {/each}
    {#each saved as own (own.name)}
      <button class={["mine", { chosen: mine === own.name }]} onclick={(e) => pick(e, "sound_pick", { name: own.name })}>★ {own.name}</button>
    {/each}
    {#if view.audio_mode === "custom"}<button class="chosen">{t("ปรับเอง")}</button>{/if}
  </div>

  <div class="bands">
    {#each bands as hertz, i}
      <label>
        <span class="value">{shown(sound.bands[i])}</span>
        <input type="range" min="-12" max="12" step="1" value={sound.bands[i]} aria-label={`${hertz} Hz`}
               oninput={(e) => move(i, e, false)} onchange={(e) => move(i, e, true)} />
        <span>{hertz}</span>
      </label>
    {/each}
  </div>

  <label class="overall"><span>{t("ความดังรวม")}</span>
    <input type="range" min="-12" max="8" step="1" value={sound.preamp} oninput={(e) => move(null, e, false)} onchange={(e) => move(null, e, true)} />
    <span class="value">{shown(sound.preamp)}</span></label>

  {#if naming}
    <form onsubmit={(e) => { e.preventDefault(); done(); }}>
      <input type="text" maxlength="30" placeholder={t("ชื่อชุดเสียง")} aria-label={t("ชื่อชุดเสียง")} bind:value={name} {@attach focus} />
      <button type="submit" class="chosen">{t("ตกลง")}</button>
      <button type="button" onclick={() => (naming = null)}>{t("ยกเลิก")}</button>
    </form>
    {#if taken}<p>{t("มีชื่อนี้แล้ว")}</p>{/if}
  {:else}
    <div class="foot">
      <button class="save" onclick={() => ask("save")}>{t("＋ บันทึก")}</button>
      {#if mine}
        <button onclick={() => ask("rename")}>{t("เปลี่ยนชื่อ")}</button>
        <button class={{ danger: sure }} onclick={remove}>{t(sure ? "ยืนยันลบ" : "ลบ")}</button>
      {/if}
      <button class="reset" onclick={(e) => pick(e, "set_audio_mode", { mode: "normal" })}>{t("คืนค่า")}</button>
    </div>
  {/if}
</div>

<style>
  .panel { position: fixed; z-index: 5; top: var(--top, 32px); right: 0; bottom: 0; box-sizing: border-box; width: min(390px, 100%); overflow-y: auto;
           padding: 14px 16px; color: #fff; color-scheme: dark; background: rgba(20, 18, 40, 0.98); }
  @media (max-width: 480px) { .panel { width: 100%; } }
  header { display: flex; justify-content: space-between; align-items: center; margin-bottom: 12px; }
  button { border: 0; border-radius: 12px; padding: 3px 12px; color: #fff; background: #26223f; cursor: pointer; }
  button.chosen { background: #7c5cff; }
  button.mine { color: #ffc857; }
  button.mine.chosen { color: #fff; }
  button.danger { background: #b3374a; }
  .chips, .foot { display: flex; flex-wrap: wrap; gap: 6px; }
  .bands { display: flex; justify-content: space-between; margin: 18px 0 14px; }
  .bands label { display: flex; flex-direction: column; align-items: center; gap: 6px; width: 30px; font-size: 11px; opacity: 0.9; }
  .bands input { writing-mode: vertical-lr; direction: rtl; width: 18px; height: clamp(100px, 32vh, 240px); margin: 0; accent-color: #7c5cff; cursor: pointer; }
  .value { font-variant-numeric: tabular-nums; }
  .overall { display: flex; align-items: center; gap: 10px; margin-bottom: 16px; }
  .overall input { flex: 1; min-width: 0; accent-color: #7c5cff; }
  .overall .value { width: 28px; text-align: right; }
  .reset { margin-left: auto; }
  form { display: flex; gap: 6px; }
  form input { flex: 1; min-width: 0; padding: 3px 10px; border: 1px solid #4a4570; border-radius: 12px; color: #fff; background: #17142b; }
  p { margin: 6px 0 0; color: #ff8fa0; font-size: 12px; }
</style>
