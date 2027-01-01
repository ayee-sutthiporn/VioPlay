<script lang="ts">
  import { t } from "./i18n.svelte";
  import { aspects, audioModes, pictureModes, rates, send, type Snapshot } from "./api";

  let { view, x, y, onClose, onPicture, onSound, onPlaylist, onOpen, onSettings, onHome }:
    { view: Snapshot; x: number; y: number; onClose: () => void; onPicture: () => void; onSound: () => void; onPlaylist: () => void;
      onOpen: () => void; onSettings: () => void; onHome: () => void } = $props();

  interface Row { label: string; key?: string; checked?: boolean; rows?: Row[]; pick?: () => void }
  let width = $state(0);
  let height = $state(0);
  // the list that is open beside the menu, level with its row
  let open = $state<{ label: string; top: number } | null>(null);
  let subWidth = $state(0);
  let subHeight = $state(0);
  const left = $derived(Math.max(4, Math.min(x, window.innerWidth - width - 4)));
  const top = $derived(Math.max(4, Math.min(y, window.innerHeight - height - 4)));
  // to the right when it fits there, else to the left
  const subLeft = $derived(left + width + subWidth + 4 <= window.innerWidth ? left + width - 2 : Math.max(4, left - subWidth + 2));
  const subTop = $derived(Math.max(4, Math.min((open?.top ?? 0) - 6, window.innerHeight - subHeight - 4)));

  const act = (command: string, args: Record<string, unknown> = {}) => () => send(command, args);
  const choices = (command: string, key: string, list: [string, string][], chosen: string): Row[] =>
    list.map(([value, label]) => ({ label: t(label), checked: value === chosen, pick: act(command, { [key]: value }) }));

  const rows = $derived<Row[]>([
    { label: t(view.state === "playing" ? "หยุดชั่วคราว" : "เล่น"), pick: act("toggle"), key: "Space" },
    { label: t("เต็มจอ"), checked: view.fullscreen, pick: act("toggle_fullscreen"), key: "Enter" },
    { label: t("ปิดเสียง"), checked: view.muted, pick: act("toggle_mute"), key: "M" },
    { label: t("ตอนถัดไป"), pick: act("step", { offset: 1 }), key: "PageDown" },
    { label: t("ตอนก่อนหน้า"), pick: act("step", { offset: -1 }), key: "PageUp" },
    { label: t("แทร็กเสียง"), key: "A", rows: view.audio.map((track) => ({ label: t(track.label), checked: track.id === view.audio_id, pick: act("select_audio", { id: track.id }) })) },
    { label: t("คำบรรยาย"), key: "S", rows: [{ id: -1, label: t("ปิดซับ") }, ...view.subtitles].map((track) => ({ label: t(track.label), checked: track.id === view.subtitle_id, pick: act("select_subtitle", { id: track.id }) })) },
    { label: t("ความเร็ว"), key: "[ ]", rows: rates.map((r) => ({ label: `${r}×`, checked: r === view.rate, pick: act("set_rate", { rate: r }) })) },
    { label: t("อัตราส่วนภาพ"), key: "V", rows: choices("set_aspect", "aspect", aspects, view.aspect) },
    { label: t("โหมดภาพ"), rows: choices("set_picture_mode", "mode", pictureModes, view.picture_mode) },
    { label: t("โหมดเสียง"), rows: choices("set_audio_mode", "mode", audioModes, view.audio_mode) },
    { label: t("ปรับแต่งเสียง…"), pick: onSound },
    { label: t("ปรับภาพและเสียง…"), pick: onPicture, key: "P" },
    { label: t("รายการเล่น"), checked: view.playlist_open, pick: onPlaylist, key: "L" },
    { label: t("เปิดไฟล์"), pick: onOpen, key: "Ctrl+O" },
    { label: t("ตั้งค่า"), pick: onSettings, key: "Ctrl+," },
    { label: t("กลับหน้าหลัก"), pick: onHome, key: view.fullscreen ? undefined : "Esc" },
  ]);
  const sub = $derived(rows.find((r) => r.label === open?.label)?.rows);

  function point(row: Row, e: Event) {
    open = row.rows ? { label: row.label, top: (e.currentTarget as HTMLElement).getBoundingClientRect().top } : null;
  }
  function choose(row: Row, e: Event) {
    if (row.rows) point(row, e); // a tap or the keyboard has no pointing
    else { onClose(); row.pick?.(); }
  }
</script>

{#snippet line(row: Row)}
  <span class="check">{row.checked ? "✓" : ""}</span><span class="label">{row.label}</span>{#if row.key}<span class="key">{row.key}</span>{/if}<span class="arrow">{row.rows ? "›" : ""}</span>
{/snippet}

<div class="shade" role="presentation" onpointerdown={onClose} oncontextmenu={(e) => { e.preventDefault(); onClose(); }}></div>
<div class="menu" role="menu" bind:offsetWidth={width} bind:offsetHeight={height} style:left="{left}px" style:top="{top}px"
     onscroll={() => (open = null)}>
  {#each rows as row}
    <button role="menuitem" class={{ opened: open?.label === row.label }} onpointerenter={(e) => point(row, e)}
            onclick={(e) => choose(row, e)}>{@render line(row)}</button>
  {/each}
</div>
{#if sub}
  <div class="menu sub" role="menu" bind:offsetWidth={subWidth} bind:offsetHeight={subHeight} style:left="{subLeft}px" style:top="{subTop}px">
    {#each sub as row}
      <button role="menuitem" onclick={(e) => choose(row, e)}>{@render line(row)}</button>
    {:else}<p>{t("ไม่มีแทร็ก")}</p>{/each}
  </div>
{/if}

<style>
  .shade { position: fixed; z-index: 3; inset: 0; }
  .menu { position: fixed; z-index: 3; box-sizing: border-box; width: 260px; max-height: calc(100vh - 8px); overflow-y: auto; padding: 6px; border-radius: 14px;
          background: rgba(20, 18, 40, 0.97); color-scheme: dark; box-shadow: 0 8px 24px #0008; }
  button { display: flex; width: 100%; gap: 6px; padding: 4px 8px; border: 0; border-radius: 8px; color: #fff; background: transparent;
           text-align: left; cursor: pointer; }
  .sub { width: 190px; }
  button:hover, button.opened { background: rgba(124, 92, 255, 0.45); }
  .check { width: 14px; flex: none; }
  .label { flex: 1; overflow-wrap: anywhere; }
  .key { align-self: center; font-size: 12px; opacity: 0.55; white-space: nowrap; }
  /* kept even when empty, so the keys line up */
  .arrow { width: 8px; flex: none; text-align: right; }
  p { margin: 4px 8px; opacity: 0.7; }
</style>
