<script lang="ts">
  import { onMount } from "svelte";
  import { listen } from "@tauri-apps/api/event";
  import { send } from "./api";

  interface Job { done: number; total: number; finished: boolean; error: string | null }
  let job = $state<Job | null>(null);
  let timer: number | undefined;

  onMount(() => {
    const stop = listen<Job>("subtitle-job", (e) => {
      clearTimeout(timer);
      job = e.payload;
      if (e.payload.finished && !e.payload.error) timer = setTimeout(() => (job = null), 4000);
    });
    return () => stop.then((off) => off());
  });
</script>

{#if job}
  <div class="job">
    {#if job.error}<span class="bad">{job.error}</span><button onclick={() => (job = null)}>ปิด</button>
    {:else if job.finished}<span>ทำซับเสร็จหรือยกเลิกแล้ว</span>
    {:else}
      <span>{job.total ? `กำลังแปลซับ ${job.done}/${job.total}` : "กำลังอ่านซับ…"}</span>
      <progress value={job.done} max={job.total || 1}></progress>
      <button onclick={() => send("subtitle_cancel")}>ยกเลิก</button>
    {/if}
  </div>
{/if}

<style>
  .job { position: fixed; z-index: 3; top: 8px; right: 8px; display: flex; align-items: center; gap: 10px; max-width: 80vw;
         padding: 8px 14px; border-radius: 16px; background: rgba(20, 18, 40, 0.92); }
  .bad { color: #ffb4b4; }
  button { border: 0; border-radius: 12px; padding: 4px 12px; color: #fff; background: #3a365a; cursor: pointer; }
</style>
