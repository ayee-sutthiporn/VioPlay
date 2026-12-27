<script lang="ts">
  import { clock, send, type Snapshot } from "./api";

  let { view, onPlaylist, onOpen, onSettings }:
    { view: Snapshot; onPlaylist: () => void; onOpen: () => void; onSettings: () => void } = $props();
  let dragged = $state<number | null>(null);
  const position = $derived(dragged ?? view.time_ms);
  const rates = [0.25, 0.5, 0.75, 1, 1.25, 1.5, 2];
  const value = (e: Event) => Number((e.currentTarget as HTMLInputElement | HTMLSelectElement).value);
  // a focused control must not take the arrows and Space away from the player
  const release = (e: Event) => (e.currentTarget as HTMLElement).blur();

  function seek(e: Event) {
    send("seek_to", { ms: value(e) });
    dragged = null;
    release(e);
  }
</script>

<div class="bar">
  <div class="row">
    <span class="time">{clock(position)}</span>
    <input class="seek" type="range" min="0" max={Math.max(1, view.length_ms)} value={position}
           oninput={(e) => (dragged = value(e))} onchange={seek} />
    <span class="time">{clock(view.length_ms)}</span>
  </div>
  <div class="row">
    <button title="ก่อนหน้า" onclick={(e) => { send("step", { offset: -1 }); release(e); }}>⏮</button>
    <button class="main" title="เล่น / หยุด" onclick={(e) => { send("toggle"); release(e); }}>
      {view.state === "playing" ? "❚❚" : "▶"}
    </button>
    <button title="ถัดไป" onclick={(e) => { send("step", { offset: 1 }); release(e); }}>⏭</button>
    <button title="ปิดเสียง" onclick={(e) => { send("toggle_mute"); release(e); }}>{view.muted ? "🔇" : "🔊"}</button>
    <input class="volume" type="range" min="0" max="100" value={view.volume}
           oninput={(e) => send("set_volume", { percent: value(e) })} onchange={release} />
    <span class="number">{view.volume}</span>
    <span class="title">{view.title}</span>
    <select title="ความเร็ว" value={view.rate} onchange={(e) => { send("set_rate", { rate: value(e) }); release(e); }}>
      {#each rates as rate}<option value={rate}>{rate}×</option>{/each}
    </select>
    {#if view.audio.length > 1}
      <select title="เสียง" value={view.audio_id} onchange={(e) => { send("select_audio", { id: value(e) }); release(e); }}>
        {#each view.audio as track}<option value={track.id}>{track.label}</option>{/each}
      </select>
    {/if}
    <select title="คำบรรยาย" value={view.subtitle_id} onchange={(e) => { send("select_subtitle", { id: value(e) }); release(e); }}>
      <option value={-1}>ปิดซับ</option>
      {#each view.subtitles as track}<option value={track.id}>{track.label}</option>{/each}
    </select>
    <button title="เปิดไฟล์" onclick={(e) => { onOpen(); release(e); }}>📂</button>
    <button title="รายการเล่น" onclick={(e) => { onPlaylist(); release(e); }}>☰</button>
    <button title="ตั้งค่า" onclick={(e) => { onSettings(); release(e); }}>⚙</button>
    <button title="เต็มจอ" onclick={(e) => { send("toggle_fullscreen"); release(e); }}>⛶</button>
  </div>
</div>

<style>
  .bar { position: fixed; left: 16px; right: 16px; bottom: 16px; padding: 10px 16px; border-radius: 20px;
         background: rgba(20, 18, 40, 0.78); }
  .row { display: flex; flex-wrap: wrap; align-items: center; gap: 8px; min-width: 0; }
  .row + .row { margin-top: 8px; }
  .seek { flex: 1; }
  .volume { width: 90px; flex: none; }
  .number { width: 26px; text-align: right; }
  .time { font-variant-numeric: tabular-nums; }
  .title { flex: 1; min-width: 0; overflow: hidden; white-space: nowrap; text-overflow: ellipsis; opacity: 0.85; }
  input[type="range"] { accent-color: #7c5cff; }
  button { border: 0; border-radius: 16px; min-width: 34px; height: 32px; color: #fff; background: transparent; cursor: pointer; }
  button:hover { background: rgba(255, 255, 255, 0.14); }
  button.main { min-width: 56px; background: linear-gradient(90deg, #7c5cff, #4f8cff); }
  select { max-width: 130px; border: 0; border-radius: 10px; padding: 4px 6px; color: #fff; background: #26223f; }
</style>
