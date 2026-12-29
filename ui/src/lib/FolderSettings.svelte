<script lang="ts">
  import { t } from "./i18n.svelte";
  import { onMount } from "svelte";
  import { open } from "@tauri-apps/plugin-dialog";
  import { send } from "./api";

  // these act at once: the Save button is for the settings around them
  let folders = $state<string[]>([]);
  let removed = $state<string[]>([]);
  let problem = $state<string | null>(null);

  async function read() {
    folders = (await send("film_folders")) as string[];
    removed = (await send("removed_films")) as string[];
  }
  onMount(() => { read(); });
  async function add() {
    const path = await open({ directory: true });
    if (typeof path !== "string") return;
    problem = null;
    try {
      await send("add_folder", { path });
    } catch (e) {
      problem = String(e);
    }
    await read();
  }
  async function drop(path: string) {
    await send("remove_folder", { path });
    await read();
  }
  async function restore(paths: string[]) {
    await send("restore_films", { paths });
    await read();
  }
</script>

<h3>{t("โฟลเดอร์หนัง")}</h3>
<ul>
  {#each folders as folder}
    <li><span title={folder}>{folder}</span>{#if folders.length > 1}<button onclick={() => drop(folder)}>{t("เอาออก")}</button>{/if}</li>
  {/each}
</ul>
<button onclick={add}>{t("เพิ่มโฟลเดอร์")}</button>
{#if problem}<p class="problem">{t(problem)}</p>{/if}
<p>{t("มีผลทันที และไม่แตะไฟล์ หนังในห้องลับของโฟลเดอร์ที่เอาออกจะกลับมาเมื่อเพิ่มโฟลเดอร์นั้นอีกครั้ง")}</p>

{#if removed.length}
  <h3>{t("หนังที่เอาออกจากรายการ ({n})", { n: removed.length })}</h3>
  <ul>
    {#each removed as path}
      <li><span title={path}>{path.replace(/^.*[\\/]/, "")}</span><button onclick={() => restore([path])}>{t("คืน")}</button></li>
    {/each}
  </ul>
  {#if removed.length > 1}<button onclick={() => restore(removed)}>{t("คืนทั้งหมด")}</button>{/if}
{/if}

<style>
  h3 { margin: 16px 0 8px; font-size: 14px; }
  ul { margin: 0 0 8px; padding: 0; list-style: none; }
  li { display: flex; align-items: center; gap: 8px; margin-bottom: 4px; }
  li span { flex: 1; min-width: 0; overflow: hidden; white-space: nowrap; text-overflow: ellipsis; font-size: 13px; }
  button { border: 0; border-radius: 16px; padding: 5px 14px; color: #fff; background: #3a365a; cursor: pointer; }
  p { margin: 8px 0 0; font-size: 12px; opacity: 0.7; }
  p.problem { opacity: 1; color: #ffb4b4; }
</style>
