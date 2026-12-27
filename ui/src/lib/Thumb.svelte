<script lang="ts">
  import { cardPicture, onSight } from "./cards";

  let { path }: { path: string } = $props();
  let picture = $state<string | null>(null);
</script>

<span class="thumb" {@attach (element) => onSight(element as HTMLElement, () => cardPicture(path).then((found) => (picture = found)))}>
  {#if picture}<img src={picture} alt="" />{/if}
</span>

<style>
  .thumb { position: absolute; inset: 0; }
  img { width: 100%; height: 100%; object-fit: cover; }
</style>
