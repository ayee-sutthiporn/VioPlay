<script lang="ts">
  import { t } from "./i18n.svelte";
  import type { Kind, Picks, SubGroup, Tab } from "./genres";

  let { tabs, chosen, groups, picks, onChoose, onPick }: {
    tabs: Tab[]; chosen: string | null | undefined; groups: SubGroup[]; picks: Picks;
    onChoose: (value: string | null) => void; onPick: (kind: Kind, name: string) => void;
  } = $props();
  // genre and origin start open; the long lists wait to be asked for
  let opened = $state<Record<Kind, boolean>>({ genre: true, origin: true, collection: false, keyword: false });
</script>

<aside aria-label={t("หมวดหมู่")}>
  {#each tabs as tab (tab.value)}
    <button class={["tab", { chosen: chosen === tab.value }]} onclick={() => onChoose(tab.value)}>
      <span>{tab.label}</span><small>{tab.count}</small>
    </button>
    {#if chosen === tab.value}
      {#each groups as group (group.kind)}
        <details bind:open={opened[group.kind]}>
          <summary>{group.title}</summary>
          {#each group.items as [name, count] (name)}
            <button class={["item", { chosen: picks[group.kind] === name }]} aria-pressed={picks[group.kind] === name}
                    onclick={() => onPick(group.kind, name)}>
              <span>{name}</span><small>{count}</small>
            </button>
          {/each}
        </details>
      {/each}
    {/if}
  {/each}
</aside>

<style>
  aside { flex: none; width: 210px; overflow-y: auto; padding: 8px 10px 24px 0; border-right: 1px solid #ffffff1a; scrollbar-width: thin; scrollbar-color: #3a365a transparent; }
  button { display: flex; justify-content: space-between; align-items: center; gap: 8px; width: 100%; border: 0; border-radius: 8px; color: #b9b6cc; background: transparent; text-align: left; cursor: pointer; }
  button:hover { color: #fff; background: #26223f; }
  .tab { padding: 8px 10px; }
  .tab.chosen { color: #fff; background: #332e54; font-weight: 600; }
  .item { padding: 5px 10px 5px 22px; font-size: 13px; }
  .item.chosen { color: #fff; background: #7c5cff; }
  small { opacity: 0.6; }
  summary { padding: 6px 10px; font-size: 12px; color: #8a86a3; cursor: pointer; }
</style>
