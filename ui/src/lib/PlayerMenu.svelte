<script lang="ts">
  import { aspects, audioModes, pictureModes, rates, send, type Snapshot } from "./api";

  let { view, x, y, onClose, onPicture, onPlaylist, onOpen, onSettings, onHome }:
    { view: Snapshot; x: number; y: number; onClose: () => void; onPicture: () => void; onPlaylist: () => void;
      onOpen: () => void; onSettings: () => void; onHome: () => void } = $props();

  interface Row { label: string; checked?: boolean; rows?: Row[]; pick?: () => void }
  // a sub-list replaces the menu, so it always fits the smallest window
  let inside = $state<string | null>(null);
  let width = $state(0);
  let height = $state(0);

  const act = (command: string, args: Record<string, unknown> = {}) => () => send(command, args);
  const choices = (command: string, key: string, list: [string, string][], chosen: string): Row[] =>
    list.map(([value, label]) => ({ label, checked: value === chosen, pick: act(command, { [key]: value }) }));

  const rows = $derived<Row[]>([
    { label: view.state === "playing" ? "หยุดชั่วคราว" : "เล่น", pick: act("toggle") },
    { label: "เต็มจอ", checked: view.fullscreen, pick: act("toggle_fullscreen") },
    { label: "ปิดเสียง", checked: view.muted, pick: act("toggle_mute") },
    { label: "ตอนถัดไป", pick: act("step", { offset: 1 }) },
    { label: "ตอนก่อนหน้า", pick: act("step", { offset: -1 }) },
    { label: "แทร็กเสียง", rows: view.audio.map((t) => ({ label: t.label, checked: t.id === view.audio_id, pick: act("select_audio", { id: t.id }) })) },
    { label: "คำบรรยาย", rows: [{ id: -1, label: "ปิดซับ" }, ...view.subtitles].map((t) => ({ label: t.label, checked: t.id === view.subtitle_id, pick: act("select_subtitle", { id: t.id }) })) },
    { label: "ความเร็ว", rows: rates.map((r) => ({ label: `${r}×`, checked: r === view.rate, pick: act("set_rate", { rate: r }) })) },
    { label: "อัตราส่วนภาพ", rows: choices("set_aspect", "aspect", aspects, view.aspect) },
    { label: "โหมดภาพ", rows: choices("set_picture_mode", "mode", pictureModes, view.picture_mode) },
    { label: "โหมดเสียง", rows: choices("set_audio_mode", "mode", audioModes, view.audio_mode) },
    { label: "ปรับภาพและเสียง…", pick: onPicture },
    { label: "รายการเล่น", checked: view.playlist_open, pick: onPlaylist },
    { label: "เปิดไฟล์", pick: onOpen },
    { label: "ตั้งค่า", pick: onSettings },
    { label: "กลับหน้าหลัก", pick: onHome },
  ]);
  const shown = $derived(inside ? (rows.find((r) => r.label === inside)?.rows ?? []) : rows);

  function choose(row: Row) {
    if (row.rows) inside = row.label;
    else { onClose(); row.pick?.(); }
  }
</script>

<div class="shade" role="presentation" onpointerdown={onClose} oncontextmenu={(e) => { e.preventDefault(); onClose(); }}></div>
<div class="menu" role="menu" bind:offsetWidth={width} bind:offsetHeight={height}
     style:left="{Math.max(4, Math.min(x, window.innerWidth - width - 4))}px"
     style:top="{Math.max(4, Math.min(y, window.innerHeight - height - 4))}px">
  {#if inside}<button class="back" onclick={() => (inside = null)}>‹ {inside}</button>{/if}
  {#each shown as row}
    <button role="menuitem" onclick={() => choose(row)}>
      <span class="check">{row.checked ? "✓" : ""}</span><span class="label">{row.label}</span>{#if row.rows}<span>›</span>{/if}
    </button>
  {:else}<p>ไม่มีแทร็ก</p>{/each}
</div>

<style>
  .shade { position: fixed; inset: 0; }
  .menu { position: fixed; box-sizing: border-box; width: 232px; max-height: calc(100vh - 8px); overflow-y: auto; padding: 6px; border-radius: 14px;
          background: rgba(20, 18, 40, 0.97); color-scheme: dark; box-shadow: 0 8px 24px #0008; }
  button { display: flex; width: 100%; gap: 6px; padding: 4px 8px; border: 0; border-radius: 8px; color: #fff; background: transparent;
           text-align: left; cursor: pointer; }
  button:hover { background: rgba(124, 92, 255, 0.45); }
  .back { font-weight: 600; }
  .check { width: 14px; flex: none; }
  .label { flex: 1; overflow-wrap: anywhere; }
  p { margin: 4px 8px; opacity: 0.7; }
</style>
