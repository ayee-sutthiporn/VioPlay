<script lang="ts">
  import { i18n, notesFor, t } from "./i18n.svelte";
  import { onMount } from "svelte";
  import { open } from "@tauri-apps/plugin-dialog";
  import { send, type Page, type Settings } from "./api";
  import { chips } from "./sections";
  import { checkUpdate, installUpdate, update } from "./update.svelte";
  import { sectionNames, shortcuts } from "./keys";
  import FolderSettings from "./FolderSettings.svelte";

  let { settings, section = $bindable(0), onClose }:
    { settings: Settings; section?: number; onClose: (saved: Settings | null) => void } = $props();
  // svelte-ignore state_referenced_locally
  let draft = $state({
    language: settings.language,
    step: settings.seek_step_seconds,
    audio: settings.audio_languages.join(", "),
    subtitle: settings.subtitle_languages.join(", "),
    resume: settings.auto_resume,
    next: settings.auto_next,
    tmdb: settings.tmdb_enabled,
    tmdbKey: settings.tmdb_key,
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
    web: settings.ai_web_names,
    whisper: settings.whisper_model ?? "",
  });
  const tab = $derived(sectionNames[section]);
  let models = $state<string[]>([]);
  let modelNote = $state("");
  // a first version of the file lists the categories there are now
  async function editCategories() {
    const page = (await send("get_library")) as Page;
    await send("edit_categories", { names: chips(page.cards).map(([, f]) => f).filter(Boolean) });
  }
  async function loadModels() {
    modelNote = t("กำลังถาม Ollama…");
    try {
      models = (await send("ai_models", { endpoint: draft.endpoint })) as string[];
      modelNote = t("พบ {n} โมเดล", { n: models.length });
    } catch (e) {
      modelNote = t(String(e));
    }
  }
  async function pickWhisper() {
    const file = await open({ filters: [{ name: t("โมเดล whisper"), extensions: ["bin"] }] });
    if (typeof file === "string") draft.whisper = file;
  }
  let devices = $state<{ id: string; name: string }[]>([]);
  let associated = $state(false);
  let version = $state("");
  let builtIn = $state(true);
  let associatedBefore = false;
  let songs = $state(false); // the same switch, for music files
  let songsBefore = false;
  onMount(() => {
    send("app_version").then((v) => (version = v as string));
    send("tmdb_built_in").then((has) => (builtIn = has as boolean));
    send("audio_devices").then((found) => (devices = found as typeof devices));
    send("association_state", { music: false }).then((on) => (associated = associatedBefore = on as boolean));
    send("association_state", { music: true }).then((on) => (songs = songsBefore = on as boolean));
  });
  const within = (value: number, low: number, high: number, otherwise: number) =>
    Math.min(high, Math.max(low, Math.round(value ?? otherwise)));
  const languages = (text: string) => text.split(",").map((t) => t.trim()).filter(Boolean);

  function save() {
    const saved: Settings = {
      language: draft.language,
      seek_step_seconds: Math.min(120, Math.max(1, Math.round(draft.step) || 5)),
      audio_languages: languages(draft.audio),
      subtitle_languages: languages(draft.subtitle),
      auto_resume: draft.resume,
      auto_next: draft.next,
      tmdb_enabled: draft.tmdb,
      tmdb_key: draft.tmdbKey.trim(),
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
      ai_web_names: draft.web,
      whisper_model: draft.whisper.trim() || null,
    };
    send("set_settings", { settings: saved });
    // one after the other: both change the same list in Windows
    (async () => {
      if (associated !== associatedBefore) await send("set_association", { on: associated, music: false });
      if (songs !== songsBefore) await send("set_association", { on: songs, music: true });
    })();
    onClose(saved);
  }
  function keydown(e: KeyboardEvent) {
    if (e.ctrlKey && (e.code === "KeyS" || e.code.endsWith("Enter"))) {
      e.preventDefault();
      save();
    }
  }
</script>

<svelte:window onkeydown={keydown} />

<div class="panel">
  <div class="sections" role="tablist" aria-orientation="vertical">
    {#each sectionNames as name, index}
      <button role="tab" aria-selected={section === index} class={{ on: section === index }} title={`Ctrl + ${index + 1}`}
              onclick={() => (section = index)}>{t(name)}</button>
    {/each}
  </div>
  <div class="page" role="tabpanel">
    <h2>{t(tab)}</h2>
    {#if tab === "ทั่วไป"}
      <!-- named in every language, so it can be found in a page one cannot read -->
      <label>Language · ภาษา · 语言<select bind:value={draft.language}>
        <option value="auto">{t("ตามภาษาของ Windows")}</option>
        <option value="th">{"ไทย"}</option><option value="en">English</option><option value="zh">简体中文</option>
      </select></label>
      <label>{t("ระยะข้ามด้วยปุ่มลูกศร (วินาที)")}<input type="number" min="1" max="120" bind:value={draft.step} /></label>
      <label>{t("เมื่อเปิดหนังที่เคยดู")}<select bind:value={draft.resume}>
        <option value={true}>{t("เล่นต่อจากเดิม")}</option>
        <option value={false}>{t("เริ่มดูใหม่ตั้งแต่ต้น")}</option>
      </select></label>
      <label class="check"><input type="checkbox" bind:checked={draft.next} />{t("เล่นตอนถัดไปอัตโนมัติ")}</label>
      <label class="check"><input type="checkbox" bind:checked={associated} />{t("ใช้ VioPlay เปิดไฟล์วิดีโอ (mp4, mkv, avi, mov)")}</label>
      <label class="check"><input type="checkbox" bind:checked={songs} />{t("ใช้ VioPlay เปิดไฟล์เพลง (mp3, flac, m4a, aac, wav, ogg, opus, wma)")}</label>
      <p class="hint">{t("หลังบันทึก เลือก VioPlay ใน ตั้งค่า Windows › แอป › แอปเริ่มต้น")}</p>
      <h3>{t("ข้อมูลหนังจาก TMDB")}</h3>
      <label class="check"><input type="checkbox" bind:checked={draft.tmdb} />{t("แสดงโปสเตอร์ เรื่องย่อ และคะแนน")}</label>
      <p class="hint">{t("เมื่อเปิด ชื่อและปีของหนังในหน้าหลักจะถูกส่งไปที่ themoviedb.org ไม่ส่งหนังในห้องลับหรือหมวดที่ซ่อน")}</p>
      {#if draft.tmdb}
        <label>{builtIn ? t("คีย์ TMDB ของคุณ (เว้นว่าง = ใช้ของแอป)") : t("คีย์ TMDB ของคุณ (แอปรุ่นนี้ไม่มีคีย์มาด้วย)")}
          <input type="text" autocomplete="off" spellcheck="false" bind:value={draft.tmdbKey} /></label>
      {/if}
      <FolderSettings />
      <div class="load"><button onclick={editCategories}>{t("แก้ไฟล์หมวด")}</button>
        <span>{t("ตั้งหมวดซ่อน บันทึกไฟล์แล้วกดสแกนใหม่ที่หน้าหลัก")}</span></div>
    {:else if tab === "วิดีโอ"}
      <label>{t("ถอดรหัสวิดีโอด้วยการ์ดจอ")}<select bind:value={draft.decoding}>
        <option value="auto">{t("อัตโนมัติ")}</option><option value="on">{t("เปิด")}</option><option value="off">{t("ปิด")}</option>
      </select></label>
      <p class="hint">{t("สี ความสว่าง และอัตราส่วนภาพ ปรับได้ขณะดูจาก \"ปรับภาพและเสียง\" (ปุ่ม P) แอปจะจำค่าไว้")}</p>
    {:else if tab === "เสียง"}
      <label>{t("ภาษาเสียงที่ชอบ (เรียงตามลำดับ)")}<input type="text" bind:value={draft.audio} /></label>
      <label>{t("ระดับเสียงสูงสุด (%, เกิน 100 คือเร่งเสียง)")}<input type="number" min="100" max="200" bind:value={draft.volume} /></label>
      <label>{t("อุปกรณ์เสียง")}<select bind:value={draft.device}>
        <option value="">{t("ค่าของ Windows")}</option>
        {#each devices as device}<option value={device.id}>{device.name}</option>{/each}
      </select></label>
      <label class="check"><input type="checkbox" bind:checked={draft.passthrough} />{t("ส่ง Dolby/DTS ไปเครื่องเสียงโดยตรง (passthrough)")}</label>
    {:else if tab === "ซับ"}
      <label>{t("ภาษาซับที่ชอบ (เว้นว่าง = ปิดซับ)")}<input type="text" bind:value={draft.subtitle} /></label>
      <label>{t("ฟอนต์")}<input type="text" bind:value={draft.font} /></label>
      <label>{t("ขนาด (%)")}<input type="number" min="50" max="200" bind:value={draft.size} /></label>
      <label class="check"><input type="color" bind:value={draft.color} />{t("สีตัวอักษร")}</label>
      <label class="check"><input type="color" bind:value={draft.outlineColor} />{t("สีขอบ")}</label>
      <label>{t("ความหนาขอบ (0–6)")}<input type="number" min="0" max="6" bind:value={draft.outline} /></label>
      <label>{t("ระยะจากขอบล่าง (พิกเซล)")}<input type="number" min="0" max="300" bind:value={draft.margin} /></label>
    {:else if tab === "AI"}
      <h3>{t("AI (Ollama ในเครื่องนี้)")}</h3>
      <label class="check"><input type="checkbox" bind:checked={draft.ai} />{t("ใช้ AI แยกหมวดและตั้งชื่อจากชื่อไฟล์")}</label>
      <label>{t("ที่อยู่ Ollama")}<input type="text" bind:value={draft.endpoint} /></label>
      <label>{t("โมเดล")}<input type="text" list="models" bind:value={draft.model} />
        <datalist id="models">{#each models as model}<option value={model}></option>{/each}</datalist></label>
      <div class="load"><button onclick={loadModels}>{t("โหลดรายชื่อโมเดล")}</button><span>{modelNote}</span></div>
      {#if models.length}
        <label>{t("เลือกจากที่พบ")}<select bind:value={draft.model}>
          {#each models as model}<option value={model}>{model}</option>{/each}
        </select></label>
      {/if}
      <label class="check"><input type="checkbox" bind:checked={draft.web} />{t("ให้ Claude ค้นเว็บหาชื่อไทย")}</label>
      <p class="hint">{t("ใช้เมื่อ TMDB ไม่มีชื่อไทย ส่งชื่อเรื่องกับปีออกนอกเครื่อง และใช้โควตา Claude ของคุณ")}</p>
      <h3>{t("ทำซับไทยด้วย AI")}</h3>
      <label>{t("ผู้แปล")}<select bind:value={draft.translator}>
        <option value="ollama">{t("Ollama (ในเครื่องนี้)")}</option>
        <option value="claude">Claude CLI</option>
      </select></label>
      {#if draft.translator === "claude"}
        <label>{t("โมเดล Claude")}<input type="text" bind:value={draft.claude} /></label>
        <p class="hint">{t("ข้อความในซับจะถูกส่งไปที่ Anthropic และใช้โควตาบัญชีของคุณ ไม่ส่งชื่อไฟล์")}</p>
      {:else}
        <label>{t("โมเดล Ollama สำหรับแปล")}<input type="text" list="models" bind:value={draft.ollama} /></label>
      {/if}
      <label>{t("โมเดลถอดเสียง (เว้นว่าง = ตัวที่มากับแอป)")}<input type="text" bind:value={draft.whisper} /></label>
      <div class="load"><button onclick={pickWhisper}>{t("เลือกไฟล์โมเดล…")}</button></div>
    {:else if tab === "ปุ่มลัด"}
      {#each shortcuts as [group, rows]}
        <h3>{t(group)}</h3>
        <dl>{#each rows as [keys, what]}<dt><kbd>{keys}</kbd></dt><dd>{t(what)}</dd>{/each}</dl>
      {/each}
    {:else}
      <h3>{t("VioPlay เวอร์ชัน {version}", { version })}</h3>
      <!-- TMDB asks for these words as they are -->
      <p class="hint">This product uses the TMDB API but is not endorsed or certified by TMDB.</p>
      {#if update.percent !== null}
        <p>{t("กำลังดาวน์โหลดเวอร์ชัน {version} … {n}%", { version: update.version ?? "", n: update.percent })}</p>
      {:else}
        <div class="load"><button onclick={() => checkUpdate(true)}>{t("ตรวจหาอัปเดต")}</button><span>{update.note}</span></div>
        {#if update.version}
          <div class="load"><span>{t("มีเวอร์ชัน {version}", { version: update.version })}</span><button onclick={installUpdate}>{t("อัปเดตเลย")}</button></div>
          <p class="notes">{notesFor(update.notes, i18n.lang)}</p>
        {/if}
      {/if}
    {/if}
  </div>
  <div class="buttons">
    <button onclick={() => onClose(null)}>{t("ปิด")}</button>
    <button class="main" title="Ctrl + S" onclick={save}>{t("บันทึก")}</button>
  </div>
</div>

<style>
  /* one size for every section, so that changing it moves nothing; only the page scrolls */
  .panel { position: fixed; z-index: 4; top: calc(50% + var(--top, 32px) / 2); left: 50%; transform: translate(-50%, -50%);
           width: min(640px, 94vw); height: min(520px, calc(100vh - var(--top, 32px) - 24px)); box-sizing: border-box;
           display: grid; grid-template-columns: 150px 1fr; grid-template-rows: minmax(0, 1fr) auto; gap: 12px 16px; padding: 16px;
           border-radius: 20px; background: rgba(20, 18, 40, 0.98); box-shadow: 0 12px 40px #000a; color-scheme: dark; }
  .sections { grid-row: 1 / 3; display: flex; flex-direction: column; gap: 2px; overflow-y: auto; border-right: 1px solid #ffffff1a; padding-right: 12px; }
  .sections button { text-align: left; padding: 7px 12px; border-radius: 10px; background: transparent; opacity: 0.7; }
  .sections button:hover { opacity: 1; }
  .sections button.on { background: #3a365a; opacity: 1; }
  .page { min-height: 0; overflow-y: auto; padding-right: 8px; }
  h2 { margin: 0 0 12px; font-size: 17px; }
  dl { display: grid; grid-template-columns: auto 1fr; gap: 6px 14px; margin: 0 0 16px; font-size: 13px; }
  dd { margin: 0; }
  kbd { padding: 1px 7px; border-radius: 6px; background: #26223f; font: inherit; white-space: nowrap; }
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
