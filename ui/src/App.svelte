<script lang="ts">
  import { onMount } from "svelte";
  import { listen } from "@tauri-apps/api/event";
  import { open } from "@tauri-apps/plugin-dialog";
  import { empty, send, type Settings, type Snapshot } from "./lib/api";
  import { action } from "./lib/keys";
  import ControlBar from "./lib/ControlBar.svelte";
  import Playlist from "./lib/Playlist.svelte";
  import SettingsPanel from "./lib/SettingsPanel.svelte";
  import Library from "./lib/Library.svelte";

  let view = $state<Snapshot>(empty);
  let settings = $state<Settings>({
    seek_step_seconds: 5, audio_languages: ["tha", "eng"], subtitle_languages: ["tha"], auto_resume: true, auto_next: true,
  });
  let showSettings = $state(false);
  let screen = $state<"starting" | "library" | "player">("starting");
  let library: ReturnType<typeof Library>;
  let awake = $state(true);
  let startupError = $state<string | null>(null);
  let sleep: number | undefined;
  let pressed: { x: number; y: number } | null = null;
  let sideways = 0;

  const visible = $derived(awake || showSettings || view.state !== "playing");
  const message = $derived(startupError ?? view.error ?? (view.state === "failed" ? "เปิดวิดีโอนี้ไม่ได้" : null));

  function wake() {
    awake = true;
    clearTimeout(sleep);
    sleep = setTimeout(() => (awake = false), 3000);
  }

  function play(path: string) {
    screen = "player";
    send("open_path", { path });
    wake();
  }

  async function toLibrary() {
    showSettings = false;
    if (view.fullscreen) await send("toggle_fullscreen");
    await send("close_player");
    screen = "library";
    library.reload();
  }

  async function pickFile() {
    const path = await open({ filters: [{ name: "วิดีโอ", extensions: ["mp4", "mkv", "avi", "mov"] }] });
    if (typeof path === "string") play(path);
  }

  const togglePlaylist = () => send("set_playlist", { open: !view.playlist_open, width: view.playlist_width });
  const volumeBy = (step: number) => send("set_volume", { percent: view.volume + step });

  /** The next track after the chosen one; subtitles also pass through "off". */
  function cycle(command: string, ids: number[], chosen: number | null) {
    if (ids.length) send(command, { id: ids[(ids.indexOf(chosen ?? ids[0]) + 1) % ids.length] });
  }

  function keydown(e: KeyboardEvent) {
    const typing = e.target instanceof HTMLInputElement && (e.target.type === "text" || e.target.type === "number");
    if (e.altKey || typing) return;
    if (showSettings) { // Space and the arrows belong to the form
      if (e.code === "Escape") showSettings = false;
      return;
    }
    if (screen !== "player") {
      if (e.code === "Escape" || e.code === "Backspace") library.back();
      else if (e.ctrlKey && e.code === "KeyO") pickFile();
      return;
    }
    const found = action(e.code, e.ctrlKey, settings.seek_step_seconds);
    if (!found) return;
    e.preventDefault();
    wake();
    const [command, args] = found;
    if (command === "volume_by") volumeBy(args.step as number);
    else if (command === "cycle_audio") cycle("select_audio", view.audio.map((t) => t.id), view.audio_id);
    else if (command === "cycle_subtitle") cycle("select_subtitle", [...view.subtitles.map((t) => t.id), -1], view.subtitle_id);
    else if (command === "pick_file") pickFile();
    else if (command === "escape") {
      if (view.fullscreen) send("toggle_fullscreen");
      else toLibrary();
    } else send(command, args);
  }

  function wheel(e: WheelEvent) {
    if (screen !== "player") return; // the page scrolls itself
    wake();
    if ((e.target as HTMLElement).closest("aside, .panel")) return; // those scroll themselves
    if (Math.abs(e.deltaX) > Math.abs(e.deltaY)) {
      sideways += e.deltaX;
      for (; sideways >= 100; sideways -= 100) send("seek_by", { ms: settings.seek_step_seconds * 1000 });
      for (; sideways <= -100; sideways += 100) send("seek_by", { ms: -settings.seek_step_seconds * 1000 });
    } else if (e.deltaY) volumeBy(e.deltaY < 0 ? 5 : -5);
  }

  // the picture itself: drag moves the window, double click toggles full screen
  function down(e: PointerEvent) {
    pressed = e.button === 0 ? { x: e.clientX, y: e.clientY } : null;
  }
  function move(e: PointerEvent) {
    if (pressed && Math.hypot(e.clientX - pressed.x, e.clientY - pressed.y) > 4) {
      pressed = null;
      send("drag_window");
    }
  }

  onMount(() => {
    wake();
    const stop = [
      listen<Snapshot>("snapshot", (e) => (view = e.payload)),
      listen<{ paths: string[] }>("tauri://drag-drop", (e) => {
        const video = e.payload.paths.find((p) => /\.(mp4|mkv|avi|mov)$/i.test(p));
        if (video) play(video);
      }),
    ];
    send("get_settings").then((s) => (settings = s as Settings));
    send("startup_error").then((e) => (startupError = e as string | null));
    send("startup_file").then((path) => {
      if (path) play(path as string);
      else screen = "library";
      library.reload();
    });
    return () => stop.forEach((s) => s.then((off) => off()));
  });
</script>

<svelte:window onkeydown={keydown} onwheel={wheel} onpointermove={wake} onpointerup={() => (pressed = null)} />

{#if screen === "player"}
  <div class={["picture", { idle: !visible }]} role="presentation" onpointerdown={down} onpointermove={move}
       ondblclick={() => send("toggle_fullscreen")}></div>

  {#if message}<div class="notice">{message}</div>
  {:else if view.state === "idle"}<div class="notice">ลากไฟล์วิดีโอมาวาง หรือกด Ctrl + O</div>{/if}

  {#if view.next_in_seconds !== null}
    <div class="next">
      กำลังเล่นตอนถัดไปใน {view.next_in_seconds} วินาที
      <button onclick={() => send("cancel_next")}>ยกเลิก</button>
    </div>
  {/if}

  {#if visible}
    {#if view.playlist_open}<Playlist {view} />{/if}
    <ControlBar {view} onPlaylist={togglePlaylist} onOpen={pickFile} onSettings={() => (showSettings = !showSettings)} />
  {/if}

  {#if visible}<button class="home" title="กลับหน้าหลัก" onclick={toLibrary}>‹ หน้าหลัก</button>{/if}
{/if}

<Library bind:this={library} hidden={screen !== "library"} onPlay={play} onSettings={() => (showSettings = true)}
         onOpenFile={pickFile} />
{#if screen === "library" && startupError}<div class="notice">{startupError}</div>{/if}

{#if showSettings}
  <SettingsPanel {settings} onClose={(saved) => { if (saved) settings = saved; showSettings = false; }} />
{/if}

<style>
  :global(body) { color: #fff; font: 14px "Segoe UI", sans-serif; overflow: hidden; user-select: none; }
  /* almost invisible rather than transparent: a fully transparent pixel lets the click fall through the window */
  .picture { position: fixed; inset: 0; background: rgba(0, 0, 0, 0.004); }
  .picture.idle { cursor: none; }
  .home { position: fixed; top: 16px; left: 16px; border: 0; border-radius: 16px; padding: 7px 16px; color: #fff;
          background: rgba(20, 18, 40, 0.78); cursor: pointer; }
  .notice { position: fixed; top: 45%; left: 50%; transform: translateX(-50%); padding: 10px 18px; border-radius: 16px;
            background: rgba(20, 18, 40, 0.85); pointer-events: none; white-space: nowrap; }
  .next { position: fixed; right: 24px; bottom: 140px; padding: 10px 14px; border-radius: 16px; background: rgba(20, 18, 40, 0.92); }
  .next button { margin-left: 10px; border: 0; border-radius: 12px; padding: 6px 14px; color: #fff; background: #7c5cff; cursor: pointer; }
</style>
