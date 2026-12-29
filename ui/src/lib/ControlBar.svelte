<script lang="ts">
  import { t } from "./i18n.svelte";
  import { clock, rates, send, type Snapshot } from "./api";
  import Icon from "./Icon.svelte";
  import SeekBar from "./SeekBar.svelte";

  let { view, onPlaylist, onOpen, onSettings, onPicture, height = $bindable(0) }:
    { view: Snapshot; onPlaylist: () => void; onOpen: () => void; onSettings: () => void; onPicture: () => void; height?: number } = $props();
  const value = (e: Event) => Number((e.currentTarget as HTMLInputElement | HTMLSelectElement).value);
  // a focused control must not take the arrows and Space away from the player
  const release = (e: Event) => (e.currentTarget as HTMLElement).blur();
  // the exact height, fractions included: the playlist ends where the bar begins
  let box = $state<ResizeObserverSize[]>();
  $effect(() => { if (box) height = box[0].blockSize; });
</script>

<div class="bar" bind:borderBoxSize={box}>
  <div class="row">
    <span class="time">{clock(view.time_ms)}</span>
    <SeekBar time={view.time_ms} length={view.length_ms} title={view.title} chapters={view.chapters} />
    <span class="time">{clock(view.length_ms)}</span>
  </div>
  <div class="row">
    <button title={t("ก่อนหน้า")} onclick={(e) => { send("step", { offset: -1 }); release(e); }}><Icon name="backward" /></button>
    <button class="main" title={t("เล่น / หยุด")} onclick={(e) => { send("toggle"); release(e); }}>
      <Icon name={view.state === "playing" ? "pause" : "play"} />
    </button>
    <button title={t("ถัดไป")} onclick={(e) => { send("step", { offset: 1 }); release(e); }}><Icon name="forward" /></button>
    <button title={t("ปิดเสียง")} onclick={(e) => { send("toggle_mute"); release(e); }}><Icon name={view.muted ? "speaker-off" : "speaker"} /></button>
    <input class="volume" type="range" min="0" max={view.max_volume} value={view.volume} style:--fill="{(view.volume / view.max_volume) * 100}%"
           oninput={(e) => send("set_volume", { percent: value(e) })} onchange={release} />
    <span class="number">{view.volume}</span>
    {#if view.hdr}<span class="hdr" title={t("ชื่อไฟล์บอกว่าอาจเป็น HDR")}>HDR</span>{/if}
    <span class="title">{view.title}</span>
    <select title={t("ความเร็ว")} value={view.rate} onchange={(e) => { send("set_rate", { rate: value(e) }); release(e); }}>
      {#each rates as rate}<option value={rate}>{rate}×</option>{/each}
    </select>
    {#if view.audio.length > 1}
      <select title={t("เสียง")} value={view.audio_id} onchange={(e) => { send("select_audio", { id: value(e) }); release(e); }}>
        {#each view.audio as track}<option value={track.id}>{t(track.label)}</option>{/each}
      </select>
    {/if}
    <select title={t("คำบรรยาย")} value={view.subtitle_id} onchange={(e) => { send("select_subtitle", { id: value(e) }); release(e); }}>
      <option value={-1}>{t("ปิดซับ")}</option>
      {#each view.subtitles as track}<option value={track.id}>{t(track.label)}</option>{/each}
    </select>
    <button title={t("เปิดไฟล์")} onclick={(e) => { onOpen(); release(e); }}><Icon name="folder-open" /></button>
    <button title={t("ปรับภาพและเสียง")} onclick={(e) => { onPicture(); release(e); }}><Icon name="sliders" /></button>
    <button title={t("รายการเล่น")} onclick={(e) => { onPlaylist(); release(e); }}><Icon name="list" /></button>
    <button title={t("ตั้งค่า")} onclick={(e) => { onSettings(); release(e); }}><Icon name="settings" /></button>
    <button title={t("เต็มจอ")} onclick={(e) => { send("toggle_fullscreen"); release(e); }}><Icon name={view.fullscreen ? "shrink" : "expand"} /></button>
  </div>
</div>

<style>
  .bar { position: fixed; left: 0; right: 0; bottom: 0; padding: 10px 16px;
         background: rgba(20, 18, 40, 0.78); color-scheme: dark; }
  .row { display: flex; flex-wrap: wrap; align-items: center; gap: 8px; min-width: 0; }
  .row + .row { margin-top: 8px; }
  .volume { width: 90px; flex: none; }
  .number { width: 26px; text-align: right; }
  .hdr { border: 1px solid #fff; border-radius: 5px; padding: 0 5px; font-size: 11px; font-weight: 700; }
  .time { font-variant-numeric: tabular-nums; font-size: 13px; }
  .title { flex: 1; min-width: 0; overflow: hidden; white-space: nowrap; text-overflow: ellipsis; opacity: 0.85; }
  :global(.bar input[type="range"]) { appearance: none; height: 16px; margin: 0; background: transparent; cursor: pointer; }
  :global(.bar input[type="range"]::-webkit-slider-runnable-track) {
    height: 5px; border-radius: 3px;
    background: linear-gradient(90deg, #7c5cff, #4f8cff) 0 / var(--fill) 100% no-repeat, rgba(255, 255, 255, 0.18);
  }
  :global(.bar input[type="range"]::-webkit-slider-thumb) { appearance: none; width: 13px; height: 13px; margin-top: -4px; border-radius: 50%; background: #fff; }
  button { display: grid; place-items: center; border: 0; border-radius: 17px; min-width: 34px; height: 34px; padding: 0 6px; color: #fff; background: transparent; cursor: pointer; }
  button:hover { background: rgba(255, 255, 255, 0.14); }
  button.main { min-width: 56px; background: linear-gradient(90deg, #7c5cff, #4f8cff); }
  select { max-width: 130px; height: 30px; border: 0; border-radius: 10px; padding: 0 8px; font-size: 13px; color: #fff; background: #26223f; }
</style>
