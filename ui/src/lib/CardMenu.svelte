<script lang="ts">
  import { t } from "./i18n.svelte";
  import { send, type Card } from "./api";

  export interface Target { key: string; title: string; named: boolean; fileTitle: string; card: Card | null; paths: string[]; offer: boolean; x: number; y: number }
  // `card` is null for an episode inside a series: those can only be renamed
  let { target, categories, onClose, onChanged, onAiName, onPutAway, onSubtitle, onRemove, onDelete, onInfo, movable, onTmdbName }:
    { target: Target; categories: string[]; onClose: () => void; onChanged: () => void; onAiName: () => void; onPutAway: () => void; onSubtitle: () => void; onRemove: () => void; onDelete: () => void; onInfo: (() => void) | null; movable: boolean; onTmdbName: (() => void) | null } = $props();

  let step = $state<"menu" | "move" | "rename" | "category">("menu");
  let typed = $state("");
  let height = $state(0);
  // one film only: a series card has no single subtitle
  const single = $derived(!target.card?.series && target.paths.length === 1 ? target.paths[0] : null);
  let made = $state(false);
  $effect(() => { if (single) send("subtitle_exists", { path: single }).then((v) => (made = v as boolean)); });

  async function store(change: { name?: string | null; category?: string | null }) {
    const entry = (await send("card_entry", { key: target.key })) as { name?: string; category?: string };
    await send("set_card", { key: target.key, name: entry.name ?? null, category: entry.category ?? null, ...change });
    onClose();
    onChanged();
  }
  function ask(next: "rename" | "category") {
    typed = next === "rename" ? target.title : "";
    step = next;
  }
  function submit(e: SubmitEvent) {
    e.preventDefault();
    if (step === "rename") store({ name: typed === target.fileTitle ? null : typed });
    else if (typed.trim()) store({ category: typed });
  }
  const focus = (input: HTMLInputElement) => { input.focus(); input.select(); };
</script>

<svelte:window onkeydown={(e) => e.code === "Escape" && onClose()} />
<div class="shade" role="presentation" onpointerdown={onClose}></div>
{#if step === "rename" || step === "category"}
  <form class="box ask" onsubmit={submit}>
    <b>{t(step === "rename" ? "เปลี่ยนชื่อ (เฉพาะในแอป)" : "หมวดใหม่")}</b>
    <input type="text" bind:value={typed} {@attach focus} />
    <div class="buttons"><button type="button" onclick={onClose}>{t("ยกเลิก")}</button><button class="main">{t("ตกลง")}</button></div>
  </form>
{:else}
  <div class="box menu" role="menu" bind:offsetHeight={height} style:left="{Math.min(target.x, window.innerWidth - 236)}px"
       style:top="{Math.max(4, Math.min(target.y, window.innerHeight - height - 4))}px">
    {#if step === "menu"}
      {#if onInfo}<button onclick={() => { onInfo?.(); onClose(); }}>{t("ข้อมูลหนัง")}</button>{/if}
      <button onclick={() => ask("rename")}>{t("เปลี่ยนชื่อ")}</button>
      {#if onTmdbName}<button onclick={() => { onTmdbName?.(); onClose(); }}>{t("ใช้ชื่อจาก TMDB")}</button>{/if}
      {#if target.card}<button onclick={() => { onAiName(); onClose(); }}>{t("ให้ AI ตั้งชื่อ")}</button>{/if}
      {#if single}<button onclick={() => { onSubtitle(); onClose(); }}>{t("ให้ AI ทำซับไทย")}</button>{/if}
      {#if single && made}<button onclick={() => { send("subtitle_delete", { path: single }); onClose(); }}>{t("ลบซับ AI")}</button>{/if}
      {#if target.named}<button onclick={() => store({ name: null })}>{t("ใช้ชื่อเดิมของไฟล์")}</button>{/if}
      {#if target.card && movable}<button onclick={() => (step = "move")}>{t("ย้ายไปหมวด ›")}</button>{/if}
      {#if target.offer}<button onclick={() => { onPutAway(); onClose(); }}>{t("ย้ายไปเก็บ")}</button>{/if}
      <hr />
      <button onclick={() => { onRemove(); onClose(); }}>{t("เอาออกจากรายการ")}</button>
      <button onclick={() => { onDelete(); onClose(); }}>{t("ลบไฟล์…")}</button>
    {:else}
      <button onclick={() => (step = "menu")}>{t("‹ ย้ายไปหมวด")}</button>
      {#each categories as name}
        <button onclick={() => store({ category: name })}>{target.card?.category === name ? "✓ " : ""}{name}</button>
      {/each}
      <button onclick={() => ask("category")}>{t("+ หมวดใหม่…")}</button>
      <button onclick={() => store({ category: null })}>{t("อัตโนมัติ")}</button>
    {/if}
  </div>
{/if}

<style>
  .shade { position: fixed; inset: 0; z-index: 1; }
  .box { position: fixed; z-index: 2; box-sizing: border-box; border-radius: 14px; background: #1c1935; box-shadow: 0 8px 24px #000a; }
  .menu { width: 232px; max-height: calc(100vh - 8px); overflow-y: auto; padding: 6px; }
  .menu button { display: block; width: 100%; padding: 6px 10px; border: 0; border-radius: 8px; color: #fff; background: transparent; text-align: left; cursor: pointer; }
  .menu button:hover { background: rgba(124, 92, 255, 0.45); }
  .ask { top: 40%; left: 50%; transform: translate(-50%, -50%); width: 360px; padding: 18px; display: flex; flex-direction: column; gap: 10px; }
  hr { margin: 4px; border: 0; border-top: 1px solid #ffffff1a; }
  input { border: 0; border-radius: 10px; padding: 8px; color: #fff; background: #2d2950; }
  .buttons { display: flex; justify-content: flex-end; gap: 8px; }
  .buttons button { border: 0; border-radius: 16px; padding: 7px 18px; color: #fff; background: #3a365a; cursor: pointer; }
  .buttons button.main { background: linear-gradient(90deg, #7c5cff, #4f8cff); }
</style>
