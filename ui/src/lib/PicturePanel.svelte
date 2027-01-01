<script lang="ts">
  import { t } from "./i18n.svelte";
  import { aspects, audioModes, pictureModes, send, type Snapshot } from "./api";

  let { view, onClose, onSound }: { view: Snapshot; onClose: () => void; onSound: () => void } = $props();
  const sliders: [string, number, number][] = [["ความสว่าง", 0.5, 1.5], ["คอนทราสต์", 0.5, 1.5], ["ความสดของสี", 0, 2], ["แกมมา", 0.5, 2]];

  function slide(index: number, e: Event) {
    const adjust = [...view.adjust];
    adjust[index] = Number((e.currentTarget as HTMLInputElement).value);
    send("set_adjust", { adjust });
  }
  function reset() {
    send("set_picture_mode", { mode: "standard" });
    send("set_audio_mode", { mode: "normal" });
    send("set_aspect", { aspect: "auto" });
    if (view.hdr_to_sdr) send("set_hdr_to_sdr", { on: false });
  }
  const release = (e: Event) => (e.currentTarget as HTMLElement).blur();
</script>

{#snippet group(title: string, list: [string, string][], chosen: string, command: string, key: string)}
  <h3>{t(title)}</h3>
  <div class="chips">
    {#each list as [value, label]}
      <button class={{ chosen: value === chosen }} onclick={(e) => { send(command, { [key]: value }); release(e); }}>{t(label)}</button>
    {/each}
  </div>
{/snippet}

<div class="panel">
  <header><b>{t("ปรับภาพและเสียง")}</b><button onclick={onClose}>{t("ปิด")}</button></header>
  {@render group("โหมดภาพ", pictureModes, view.picture_mode, "set_picture_mode", "mode")}
  {#each sliders as [label, min, max], i}
    <label><span>{t(label)}</span><input type="range" {min} {max} step="0.01" value={view.adjust[i]} oninput={(e) => slide(i, e)} onchange={release} />
      <span class="value">{view.adjust[i].toFixed(2)}</span></label>
  {/each}
  <label class="check"><input type="checkbox" checked={view.hdr_to_sdr}
    onchange={(e) => { send("set_hdr_to_sdr", { on: e.currentTarget.checked }); release(e); }} />{t("แปลง HDR เป็น SDR")}</label>
  {@render group("อัตราส่วนภาพ", aspects, view.aspect, "set_aspect", "aspect")}
  {@render group("โหมดเสียง", audioModes, view.audio_mode, "set_audio_mode", "mode")}
  <button class="more" onclick={onSound}>{t("ปรับแต่งเสียง…")}</button>
  <button class="reset" onclick={reset}>{t("คืนค่าเริ่มต้น")}</button>
</div>

<style>
  .panel { position: fixed; z-index: 2; top: var(--top, 32px); right: 0; bottom: 0; width: 300px; overflow-y: auto; padding: 14px 16px; color-scheme: dark;
           background: rgba(20, 18, 40, 0.96); }
  header { display: flex; justify-content: space-between; align-items: center; }
  h3 { margin: 12px 0 6px; font-size: 13px; font-weight: 600; opacity: 0.8; }
  .chips { display: flex; flex-wrap: wrap; gap: 6px; }
  button { border: 0; border-radius: 12px; padding: 3px 12px; color: #fff; background: #26223f; cursor: pointer; }
  button.chosen { background: #7c5cff; }
  label { display: flex; align-items: center; gap: 8px; margin-top: 6px; }
  label span:first-child { width: 80px; }
  label input[type="range"] { flex: 1; min-width: 0; accent-color: #7c5cff; }
  label.check input { width: auto; accent-color: #7c5cff; }
  .value { width: 32px; font-variant-numeric: tabular-nums; }
  .reset { margin-top: 16px; }
  .more { display: block; margin-top: 8px; }
</style>
