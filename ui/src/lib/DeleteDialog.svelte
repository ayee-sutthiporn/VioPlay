<script lang="ts">
  import { t } from "./i18n.svelte";
  import { onMount } from "svelte";
  import { send } from "./api";

  let { paths, title, onClose, onDone }:
    { paths: string[]; title: string; onClose: () => void; onDone: (problem: string | null) => void } = $props();
  let files = $state<string[] | null>(null);
  let busy = $state(false);

  // what would go is shown before anything does
  onMount(() => { send("delete_preview", { paths }).then((found) => (files = found as string[])); });
  async function confirm() {
    busy = true;
    try {
      await send("delete_films", { paths });
      onDone(null);
    } catch (e) {
      onDone(String(e));
    }
  }
  // Enter must not delete by itself: the safe button has the focus
  const focus = (button: HTMLButtonElement) => button.focus();
</script>

<svelte:window onkeydown={(e) => e.code === "Escape" && !busy && onClose()} />
<div class="shade" role="presentation" onpointerdown={() => !busy && onClose()}></div>
<div class="box" role="alertdialog">
  <b>{t("ลบ \"{title}\"", { title })}</b>
  {#if files}
    <span>{t("ย้าย {n} ไฟล์ไปถังรีไซเคิล", { n: files.length })}</span>
    <ul>{#each files as file}<li title={file}>{file.replace(/^.*[\\/]/, "")}</li>{/each}</ul>
  {:else}<span>{t("กำลังดู…")}</span>{/if}
  <div class="buttons">
    <button disabled={busy} onclick={onClose} {@attach focus}>{t("ยกเลิก")}</button>
    <button class="danger" disabled={busy || !files?.length} onclick={confirm}>{t("ย้ายไปถังรีไซเคิล")}</button>
  </div>
</div>

<style>
  .shade { position: fixed; inset: 0; z-index: 1; background: #0008; }
  .box { position: fixed; z-index: 2; top: 50%; left: 50%; transform: translate(-50%, -50%); width: 420px; max-height: 80vh;
         box-sizing: border-box; display: flex; flex-direction: column; gap: 10px; padding: 18px; border-radius: 14px; background: #1c1935; box-shadow: 0 8px 24px #000a; }
  ul { min-height: 0; overflow-y: auto; margin: 0; padding: 8px 12px; list-style: none; border-radius: 10px; background: #12101f; font-size: 13px; }
  li { overflow: hidden; white-space: nowrap; text-overflow: ellipsis; }
  .buttons { display: flex; justify-content: flex-end; gap: 8px; }
  button { border: 0; border-radius: 16px; padding: 7px 18px; color: #fff; background: #3a365a; cursor: pointer; }
  button:disabled { opacity: 0.4; cursor: default; }
  button.danger { background: #b4344a; }
</style>
