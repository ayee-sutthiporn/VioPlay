<script lang="ts" module>
  // only the icons in use are bundled; all are Phosphor (MIT): filled on the player, outlined on the main page
  import backward from "@phosphor-icons/core/fill/skip-back-fill.svg?raw";
  import forward from "@phosphor-icons/core/fill/skip-forward-fill.svg?raw";
  import play from "@phosphor-icons/core/fill/play-fill.svg?raw";
  import pause from "@phosphor-icons/core/fill/pause-fill.svg?raw";
  import speaker from "@phosphor-icons/core/fill/speaker-high-fill.svg?raw";
  import speakerOff from "@phosphor-icons/core/fill/speaker-x-fill.svg?raw";
  import folderOpen from "@phosphor-icons/core/fill/folder-open-fill.svg?raw";
  import sliders from "@phosphor-icons/core/fill/sliders-horizontal-fill.svg?raw";
  import list from "@phosphor-icons/core/fill/queue-fill.svg?raw";
  import settings from "@phosphor-icons/core/fill/gear-fill.svg?raw";
  import expand from "@phosphor-icons/core/fill/corners-out-fill.svg?raw";
  import shrink from "@phosphor-icons/core/fill/corners-in-fill.svg?raw";
  import folder from "@phosphor-icons/core/regular/folder.svg?raw";
  import film from "@phosphor-icons/core/regular/film-strip.svg?raw";
  import refresh from "@phosphor-icons/core/regular/arrows-clockwise.svg?raw";
  import edit from "@phosphor-icons/core/regular/pencil-simple.svg?raw";
  import left from "@phosphor-icons/core/regular/caret-left.svg?raw";
  import right from "@phosphor-icons/core/regular/caret-right.svg?raw";
  import gear from "@phosphor-icons/core/regular/gear.svg?raw";
  import down from "@phosphor-icons/core/regular/caret-down.svg?raw";

  import columns from "@phosphor-icons/core/fill/columns-fill.svg?raw";
  import rows from "@phosphor-icons/core/fill/rows-fill.svg?raw";
  import shuffle from "@phosphor-icons/core/fill/shuffle-fill.svg?raw";
  import repeat from "@phosphor-icons/core/fill/repeat-fill.svg?raw";
  import repeatOnce from "@phosphor-icons/core/fill/repeat-once-fill.svg?raw";
  import notes from "@phosphor-icons/core/fill/music-notes-fill.svg?raw";
  import menu from "@phosphor-icons/core/regular/list.svg?raw";
  import search from "@phosphor-icons/core/regular/magnifying-glass.svg?raw";

  import swap from "@phosphor-icons/core/fill/swap-fill.svg?raw";
  import close from "@phosphor-icons/core/regular/x.svg?raw";
  import mini from "@phosphor-icons/core/fill/picture-in-picture-fill.svg?raw";

  import pin from "@phosphor-icons/core/fill/push-pin-fill.svg?raw";
  import unpin from "@phosphor-icons/core/fill/push-pin-slash-fill.svg?raw";

  const icons = {
    pin, unpin,
    swap, close, mini, columns, rows,
    menu, search, shuffle, repeat, "repeat-once": repeatOnce, notes,
    backward, forward, play, pause, speaker, "speaker-off": speakerOff, folder, "folder-open": folderOpen, list, settings,
    expand, shrink, film, refresh, edit, left, right, sliders, gear, down,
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
