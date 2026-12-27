<script lang="ts" module>
  // only the icons in use are bundled; all are Heroicons (MIT)
  import backward from "heroicons/24/solid/backward.svg?raw";
  import forward from "heroicons/24/solid/forward.svg?raw";
  import play from "heroicons/24/solid/play.svg?raw";
  import pause from "heroicons/24/solid/pause.svg?raw";
  import speaker from "heroicons/24/outline/speaker-wave.svg?raw";
  import speakerOff from "heroicons/24/outline/speaker-x-mark.svg?raw";
  import folder from "heroicons/24/outline/folder.svg?raw";
  import folderOpen from "heroicons/24/outline/folder-open.svg?raw";
  import list from "heroicons/24/outline/queue-list.svg?raw";
  import settings from "heroicons/24/outline/cog-6-tooth.svg?raw";
  import sliders from "heroicons/24/outline/adjustments-horizontal.svg?raw";
  import expand from "heroicons/24/outline/arrows-pointing-out.svg?raw";
  import shrink from "heroicons/24/outline/arrows-pointing-in.svg?raw";
  import film from "heroicons/24/outline/film.svg?raw";
  import refresh from "heroicons/24/outline/arrow-path.svg?raw";
  import edit from "heroicons/24/outline/pencil-square.svg?raw";
  import left from "heroicons/24/outline/chevron-left.svg?raw";
  import right from "heroicons/24/outline/chevron-right.svg?raw";

  const icons = {
    backward, forward, play, pause, speaker, "speaker-off": speakerOff, folder, "folder-open": folderOpen, list, settings,
    expand, shrink, film, refresh, edit, left, right, sliders,
  };
  export type IconName = keyof typeof icons;
</script>

<script lang="ts">
  let { name, size = 20 }: { name: IconName; size?: number } = $props();
</script>

<span class="icon" data-icon={name} style:width="{size}px" style:height="{size}px">{@html icons[name]}</span>

<style>
  .icon { display: inline-block; flex: none; vertical-align: middle; pointer-events: none; }
  .icon :global(svg) { display: block; width: 100%; height: 100%; }
</style>
