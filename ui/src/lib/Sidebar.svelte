<script lang="ts">
  import { t } from "./i18n.svelte";
  import type { Kind, Picks, SubGroup, Tab } from "./genres";

  let { tabs, chosen, groups, picks, onChoose, onPick }: {
    tabs: Tab[]; chosen: string | null | undefined; groups: SubGroup[]; picks: Picks;
    onChoose: (value: string | null) => void; onPick: (kind: Kind, name: string) => void;
  } = $props();
  // a colour for each big category and each kind of choice under it, so the levels read apart
  const bigColours: Record<string, string> = { "big:film": "#4f8cff", "big:series": "#2fbf8f", "big:cartoon": "#f59e42", "big:other": "#9a96b5" };
  const kindColours: Record<Kind, string> = { genre: "#a78bfa", origin: "#38bdf8", collection: "#fbbf24", keyword: "#f472b6" };
  const colourOf = (value: string | null) => bigColours[value ?? ""] ?? "#7c5cff";
  // genre and origin start open; the long lists wait to be asked for
  let opened = $state<Record<Kind, boolean>>({ genre: true, origin: true, collection: false, keyword: false });
</script>

<aside aria-label={t("หมวดหมู่")}>
  {#each tabs as tab (tab.value)}
    <button class={["tab", { chosen: chosen === tab.value }]} style:--colour={colourOf(tab.value)} onclick={() => onChoose(tab.value)}>
      <i></i><span>{tab.label}</span><small>{tab.count}</small>
    </button>
    {#if chosen === tab.value && groups.length}
      <div class="under" style:--colour={colourOf(tab.value)}>
        {#each groups as group (group.kind)}
          <details bind:open={opened[group.kind]} style:--colour={kindColours[group.kind]}>
            <summary>{group.title}</summary>
            {#each group.items as [name, count] (name)}
              <button class={["item", { chosen: picks[group.kind] === name }]} aria-pressed={picks[group.kind] === name}
                      onclick={() => onPick(group.kind, name)}>
                <span>{name}</span><small>{count}</small>
              </button>
            {/each}
          </details>
        {/each}
      </div>
    {/if}
  {/each}
</aside>

<style>
  aside { flex: none; width: 210px; overflow-y: auto; padding: 8px 10px 24px 0; border-right: 1px solid #ffffff1a; }
  button { display: flex; justify-content: space-between; align-items: center; gap: 8px; width: 100%; border: 0; border-radius: 8px; color: #b9b6cc; background: transparent; text-align: left; cursor: pointer; }
  button:hover { color: #fff; background: #26223f; }
  .tab { justify-content: flex-start; padding: 9px 10px; color: #fff; font-size: 15px; font-weight: 600; }
  .tab small { margin-left: auto; font-weight: 400; }
  .tab i { flex: none; width: 9px; height: 9px; border-radius: 3px; background: var(--colour); }
  .tab.chosen { background: color-mix(in srgb, var(--colour) 30%, transparent); }
  .under { margin: 2px 0 8px 13px; padding-left: 6px; border-left: 2px solid var(--colour); }
  details + details { margin-top: 4px; }
  summary { margin: 2px 0; padding: 5px 8px; border-radius: 6px; font-size: 12px; font-weight: 700; color: var(--colour); background: color-mix(in srgb, var(--colour) 14%, transparent); cursor: pointer; }
  .item { padding: 5px 10px 5px 18px; font-size: 13px; }
  .item.chosen { color: #fff; background: color-mix(in srgb, var(--colour) 45%, transparent); font-weight: 600; }
  small { opacity: 0.6; }
</style>
