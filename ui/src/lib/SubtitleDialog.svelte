<script lang="ts">
  import { t } from "./i18n.svelte";
  import { onMount } from "svelte";
  import { open } from "@tauri-apps/plugin-dialog";
  import { send } from "./api";

  let { path, title, onClose }: { path: string; title: string; onClose: () => void } = $props();
  let sources = $state<{ id: string; label: string }[] | null>(null);
  let problem = $state<string | null>(null);

  onMount(() => {
    send("subtitle_sources", { path }).then((s) => (sources = s as typeof sources), (e) => (problem = String(e)));
  });
  async function start(source: string) {
    try {
      await send("subtitle_start", { path, source });
      onClose();
    } catch (e) {
      problem = String(e);
    }
  }
  async function pick() {
    const file = await open({ filters: [{ name: t("ซับ"), extensions: ["srt", "ass"] }] });
    if (typeof file === "string") start(`file:${file}`);
  }
</script>

<svelte:window onkeydown={(e) => e.code === "Escape" && onClose()} />
<div class="shade" role="presentation" onpointerdown={onClose}></div>
<div class="box">
  <b>{t("ทำซับไทย: {title}", { title })}</b>
  <span>{t("ทำจากอะไร (แปลซับที่มี หรือฟังจากเสียง)")}</span>
  {#if problem}<p>{t(problem)}</p>{/if}
  {#if sources}
    {#each sources as source}<button onclick={() => start(source.id)}>{t(source.label)}</button>{/each}
    {#if !sources.length}<span>{t("ไม่พบซับข้อความหรือเสียงในเรื่องนี้")}</span>{/if}
  {:else if !problem}<span>{t("กำลังดู…")}</span>{/if}
  <button onclick={pick}>{t("เลือกไฟล์ซับ…")}</button>
  <button onclick={onClose}>{t("ยกเลิก")}</button>
</div>

<style>
  .shade { position: fixed; inset: 0; z-index: 1; }
  .box { position: fixed; z-index: 2; top: 50%; left: 50%; transform: translate(-50%, -50%); width: 360px; max-height: 90vh; overflow-y: auto;
         box-sizing: border-box; display: flex; flex-direction: column; gap: 8px; padding: 18px; border-radius: 14px; background: #1c1935; }
  button { border: 0; border-radius: 16px; padding: 8px 14px; color: #fff; background: #3a365a; cursor: pointer; }
  p { margin: 0; color: #ffb4b4; }
</style>
