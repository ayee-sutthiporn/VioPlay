<script lang="ts">
  import { onMount } from "svelte";
  import { open } from "@tauri-apps/plugin-dialog";
  import { send, type Settings } from "./api";
  import { checkUpdate, installUpdate, update } from "./update.svelte";

  let { settings, onClose }: { settings: Settings; onClose: (saved: Settings | null) => void } = $props();
  // svelte-ignore state_referenced_locally
  let draft = $state({
    step: settings.seek_step_seconds,
    audio: settings.audio_languages.join(", "),
    subtitle: settings.subtitle_languages.join(", "),
    resume: settings.auto_resume,
    next: settings.auto_next,
    volume: settings.max_volume,
    decoding: settings.hardware_decoding,
    font: settings.subtitle_font,
    size: settings.subtitle_size,
    color: settings.subtitle_color,
    outlineColor: settings.subtitle_outline_color,
    outline: settings.subtitle_outline,
    margin: settings.subtitle_margin,
    device: settings.audio_device ?? "",
    passthrough: settings.passthrough,
    ai: settings.ai_enabled,
    endpoint: settings.ai_endpoint,
    model: settings.ai_model ?? "",
    translator: settings.translator,
    ollama: settings.subtitle_ollama_model ?? "",
    claude: settings.subtitle_claude_model,
    whisper: settings.whisper_model ?? "",
  });
  const tabs = ["เล่นวิดีโอ", "ซับ", "AI", "Windows", "เกี่ยวกับ"];
  let tab = $state(tabs[0]);
  let models = $state<string[]>([]);
  let modelNote = $state("");
  async function loadModels() {
    modelNote = "กำลังถาม Ollama…";
    try {
      models = (await send("ai_models", { endpoint: draft.endpoint })) as string[];
      modelNote = `พบ ${models.length} โมเดล`;
    } catch (e) {
      modelNote = String(e);
    }
  }
  async function pickWhisper() {
    const file = await open({ filters: [{ name: "โมเดล whisper", extensions: ["bin"] }] });
    if (typeof file === "string") draft.whisper = file;
  }
  let devices = $state<{ id: string; name: string }[]>([]);
  let associated = $state(false);
  let version = $state("");
  let associatedBefore = false;
  onMount(() => {
    send("app_version").then((v) => (version = v as string));
    send("audio_devices").then((found) => (devices = found as typeof devices));
    send("association_state").then((on) => (associated = associatedBefore = on as boolean));
  });
  const within = (value: number, low: number, high: number, otherwise: number) =>
    Math.min(high, Math.max(low, Math.round(value ?? otherwise)));
  const languages = (text: string) => text.split(",").map((t) => t.trim()).filter(Boolean);

  function save() {
    const saved: Settings = {
      seek_step_seconds: Math.min(120, Math.max(1, Math.round(draft.step) || 5)),
      audio_languages: languages(draft.audio),
      subtitle_languages: languages(draft.subtitle),
      auto_resume: draft.resume,
      auto_next: draft.next,
      max_volume: within(draft.volume, 100, 200, 100),
      hardware_decoding: draft.decoding,
      subtitle_font: draft.font.trim() || "Leelawadee UI",
      subtitle_size: within(draft.size, 50, 200, 100),
      subtitle_color: draft.color,
      subtitle_outline_color: draft.outlineColor,
      subtitle_outline: within(draft.outline, 0, 6, 2),
      subtitle_margin: within(draft.margin, 0, 300, 40),
      audio_device: draft.device || null,
      passthrough: draft.passthrough,
      ai_enabled: draft.ai,
      ai_endpoint: draft.endpoint.trim() || "http://localhost:11434",
      ai_model: draft.model.trim() || null,
      translator: draft.translator,
      subtitle_ollama_model: draft.ollama.trim() || null,
      subtitle_claude_model: draft.claude.trim() || "sonnet",
      whisper_model: draft.whisper.trim() || null,
    };
    send("set_settings", { settings: saved });
    if (associated !== associatedBefore) send("set_association", { on: associated });
    onClose(saved);
  }
</script>

<div class="panel">
  <div class="tabs" role="tablist">
    {#each tabs as name}
      <button role="tab" aria-selected={tab === name} class={{ on: tab === name }} onclick={() => (tab = name)}>{name}</button>
    {/each}
  </div>
  <div class="page" role="tabpanel">
    {#if tab === "เล่นวิดีโอ"}
      <label>ระยะข้ามด้วยปุ่มลูกศร (วินาที)<input type="number" min="1" max="120" bind:value={draft.step} /></label>
      <label>ภาษาเสียงที่ชอบ (เรียงตามลำดับ)<input type="text" bind:value={draft.audio} /></label>
      <label class="check"><input type="checkbox" bind:checked={draft.resume} />ดูต่อจากตำแหน่งเดิมอัตโนมัติ</label>
      <label class="check"><input type="checkbox" bind:checked={draft.next} />เล่นตอนถัดไปอัตโนมัติ</label>
      <label>ระดับเสียงสูงสุด (%, เกิน 100 คือเร่งเสียง)<input type="number" min="100" max="200" bind:value={draft.volume} /></label>
      <label>อุปกรณ์เสียง<select bind:value={draft.device}>
        <option value="">ค่าของ Windows</option>
        {#each devices as device}<option value={device.id}>{device.name}</option>{/each}
      </select></label>
      <label class="check"><input type="checkbox" bind:checked={draft.passthrough} />ส่ง Dolby/DTS ไปเครื่องเสียงโดยตรง (passthrough)</label>
      <label>ถอดรหัสวิดีโอด้วยการ์ดจอ<select bind:value={draft.decoding}>
        <option value="auto">อัตโนมัติ</option><option value="on">เปิด</option><option value="off">ปิด</option>
      </select></label>
    {:else if tab === "ซับ"}
      <label>ภาษาซับที่ชอบ (เว้นว่าง = ปิดซับ)<input type="text" bind:value={draft.subtitle} /></label>
      <label>ฟอนต์<input type="text" bind:value={draft.font} /></label>
      <label>ขนาด (%)<input type="number" min="50" max="200" bind:value={draft.size} /></label>
      <label class="check"><input type="color" bind:value={draft.color} />สีตัวอักษร</label>
      <label class="check"><input type="color" bind:value={draft.outlineColor} />สีขอบ</label>
      <label>ความหนาขอบ (0–6)<input type="number" min="0" max="6" bind:value={draft.outline} /></label>
      <label>ระยะจากขอบล่าง (พิกเซล)<input type="number" min="0" max="300" bind:value={draft.margin} /></label>
    {:else if tab === "AI"}
      <h3>AI (Ollama ในเครื่องนี้)</h3>
      <label class="check"><input type="checkbox" bind:checked={draft.ai} />ใช้ AI แยกหมวดและตั้งชื่อจากชื่อไฟล์</label>
      <label>ที่อยู่ Ollama<input type="text" bind:value={draft.endpoint} /></label>
      <label>โมเดล<input type="text" list="models" bind:value={draft.model} />
        <datalist id="models">{#each models as model}<option value={model}></option>{/each}</datalist></label>
      <div class="load"><button onclick={loadModels}>โหลดรายชื่อโมเดล</button><span>{modelNote}</span></div>
      {#if models.length}
        <label>เลือกจากที่พบ<select bind:value={draft.model}>
          {#each models as model}<option value={model}>{model}</option>{/each}
        </select></label>
      {/if}
      <h3>ทำซับไทยด้วย AI</h3>
      <label>ผู้แปล<select bind:value={draft.translator}>
        <option value="ollama">Ollama (ในเครื่องนี้)</option>
        <option value="claude">Claude CLI</option>
      </select></label>
      {#if draft.translator === "claude"}
        <label>โมเดล Claude<input type="text" bind:value={draft.claude} /></label>
        <p class="hint">ข้อความในซับจะถูกส่งไปที่ Anthropic และใช้โควตาบัญชีของคุณ ไม่ส่งชื่อไฟล์</p>
      {:else}
        <label>โมเดล Ollama สำหรับแปล<input type="text" list="models" bind:value={draft.ollama} /></label>
      {/if}
      <label>โมเดลถอดเสียง (เว้นว่าง = ตัวที่มากับแอป)<input type="text" bind:value={draft.whisper} /></label>
      <div class="load"><button onclick={pickWhisper}>เลือกไฟล์โมเดล…</button></div>
    {:else if tab === "เกี่ยวกับ"}
      <h3>VioPlay เวอร์ชัน {version}</h3>
      {#if update.percent !== null}
        <p>กำลังดาวน์โหลดเวอร์ชัน {update.version} … {update.percent}%</p>
      {:else}
        <div class="load"><button onclick={() => checkUpdate(true)}>ตรวจหาอัปเดต</button><span>{update.note}</span></div>
        {#if update.version}
          <div class="load"><span>มีเวอร์ชัน {update.version}</span><button onclick={installUpdate}>อัปเดตเลย</button></div>
          <p class="notes">{update.notes}</p>
        {/if}
      {/if}
    {:else}
      <label class="check"><input type="checkbox" bind:checked={associated} />ใช้ VioPlay เปิดไฟล์วิดีโอ (mp4, mkv, avi, mov)</label>
      <p class="hint">หลังบันทึก เลือก VioPlay ใน ตั้งค่า Windows › แอป › แอปเริ่มต้น</p>
    {/if}
  </div>
  <div class="buttons">
    <button onclick={() => onClose(null)}>ปิด</button>
    <button class="main" onclick={save}>บันทึก</button>
  </div>
</div>

<style>
  /* one height for every tab, so that changing tab moves nothing; only the page scrolls */
  .panel { position: fixed; top: 50%; left: 50%; transform: translate(-50%, -50%); width: 380px; height: min(560px, 90vh);
           box-sizing: border-box; display: flex; flex-direction: column; gap: 12px; padding: 16px 20px; border-radius: 20px;
           background: rgba(20, 18, 40, 0.96); color-scheme: dark; }
  .tabs { display: flex; gap: 4px; }
  .tabs button { flex: 1; padding: 8px 4px; background: transparent; opacity: 0.7; }
  .tabs button.on { background: #3a365a; opacity: 1; }
  .page { flex: 1; min-height: 0; overflow-y: auto; padding-right: 8px; scrollbar-width: thin; scrollbar-color: #3a365a transparent; }
  label { display: flex; flex-direction: column; gap: 4px; margin-bottom: 12px; }
  label.check { flex-direction: row; align-items: center; gap: 8px; }
  input[type="text"], input[type="number"] { border: 0; border-radius: 10px; padding: 8px; color: #fff; background: #26223f; }
  select { border: 0; border-radius: 10px; padding: 8px; color: #fff; background: #26223f; }
  .load { display: flex; align-items: center; gap: 8px; margin-bottom: 12px; font-size: 12px; }
  .hint { margin: -6px 0 12px; font-size: 12px; opacity: 0.7; }
  h3 { margin: 4px 0 8px; font-size: 14px; }
  .notes { white-space: pre-line; font-size: 13px; opacity: 0.85; }
  input[type="checkbox"] { accent-color: #7c5cff; }
  .buttons { display: flex; justify-content: flex-end; gap: 8px; }
  button { border: 0; border-radius: 16px; padding: 8px 18px; color: #fff; background: #3a365a; cursor: pointer; }
  button.main { background: linear-gradient(90deg, #7c5cff, #4f8cff); }
</style>
