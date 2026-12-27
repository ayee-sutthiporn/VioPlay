<script lang="ts">
  import { send, type Settings } from "./api";

  let { settings, onClose }: { settings: Settings; onClose: (saved: Settings | null) => void } = $props();
  // svelte-ignore state_referenced_locally
  let draft = $state({
    step: settings.seek_step_seconds,
    audio: settings.audio_languages.join(", "),
    subtitle: settings.subtitle_languages.join(", "),
    resume: settings.auto_resume,
    next: settings.auto_next,
  });
  const languages = (text: string) => text.split(",").map((t) => t.trim()).filter(Boolean);

  function save() {
    const saved: Settings = {
      seek_step_seconds: Math.min(120, Math.max(1, Math.round(draft.step) || 5)),
      audio_languages: languages(draft.audio),
      subtitle_languages: languages(draft.subtitle),
      auto_resume: draft.resume,
      auto_next: draft.next,
    };
    send("set_settings", { settings: saved });
    onClose(saved);
  }
</script>

<div class="panel">
  <label>ระยะข้ามด้วยปุ่มลูกศร (วินาที)<input type="number" min="1" max="120" bind:value={draft.step} /></label>
  <label>ภาษาเสียงที่ชอบ (เรียงตามลำดับ)<input type="text" bind:value={draft.audio} /></label>
  <label>ภาษาซับที่ชอบ (เว้นว่าง = ปิดซับ)<input type="text" bind:value={draft.subtitle} /></label>
  <label class="check"><input type="checkbox" bind:checked={draft.resume} />ดูต่อจากตำแหน่งเดิมอัตโนมัติ</label>
  <label class="check"><input type="checkbox" bind:checked={draft.next} />เล่นตอนถัดไปอัตโนมัติ</label>
  <div class="buttons">
    <button onclick={() => onClose(null)}>ปิด</button>
    <button class="main" onclick={save}>บันทึก</button>
  </div>
</div>

<style>
  .panel { position: fixed; top: 50%; left: 50%; transform: translate(-50%, -50%); width: 340px; max-height: 90vh;
           overflow-y: auto; padding: 20px; border-radius: 20px; background: rgba(20, 18, 40, 0.96); }
  label { display: flex; flex-direction: column; gap: 4px; margin-bottom: 12px; }
  label.check { flex-direction: row; align-items: center; gap: 8px; }
  input[type="text"], input[type="number"] { border: 0; border-radius: 10px; padding: 8px; color: #fff; background: #26223f; }
  input[type="checkbox"] { accent-color: #7c5cff; }
  .buttons { display: flex; justify-content: flex-end; gap: 8px; }
  button { border: 0; border-radius: 16px; padding: 8px 18px; color: #fff; background: #3a365a; cursor: pointer; }
  button.main { background: linear-gradient(90deg, #7c5cff, #4f8cff); }
</style>
