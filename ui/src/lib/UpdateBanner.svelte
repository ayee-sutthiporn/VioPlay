<script lang="ts">
  import { i18n, notesFor, t } from "./i18n.svelte";
  import { onMount } from "svelte";
  import { checkUpdate, installUpdate, update } from "./update.svelte";

  let { hidden }: { hidden: boolean } = $props();
  let later = $state(false);
  onMount(() => checkUpdate());
</script>

{#if !hidden && update.version && !later}
  <div class="update" role="status">
    <strong>{t("มีเวอร์ชัน {version}", { version: update.version })}</strong>
    {#if update.notes}<div class="notes">{notesFor(update.notes, i18n.lang)}</div>{/if}
    <div class="row">
      {#if update.percent !== null}
        <span>{t("กำลังดาวน์โหลด … {n}%", { n: update.percent })}</span>
      {:else}
        <span>{update.note}</span>
        <button onclick={() => (later = true)}>{t("ไว้ทีหลัง")}</button>
        <button class="main" onclick={installUpdate}>{t("อัปเดตเลย")}</button>
      {/if}
    </div>
  </div>
{/if}

<style>
  .update { position: fixed; right: 16px; bottom: 16px; width: 360px; box-sizing: border-box; display: flex;
            flex-direction: column; gap: 10px; padding: 14px 16px; border-radius: 16px; background: rgba(20, 18, 40, 0.97);
            box-shadow: 0 6px 24px rgba(0, 0, 0, 0.45); }
  .notes { max-height: 30vh; overflow-y: auto; white-space: pre-line; font-size: 13px; opacity: 0.85; scrollbar-width: thin;
           scrollbar-color: #3a365a transparent; }
  .row { display: flex; justify-content: flex-end; align-items: center; gap: 8px; }
  .row span { flex: 1; font-size: 13px; }
  button { border: 0; border-radius: 16px; padding: 6px 14px; color: #fff; background: #3a365a; cursor: pointer; }
  button.main { background: linear-gradient(90deg, #7c5cff, #4f8cff); }
</style>
