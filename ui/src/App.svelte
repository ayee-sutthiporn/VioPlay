<script lang="ts">
  import { setLanguage, t } from "./lib/i18n.svelte";
  import { onMount } from "svelte";
  import { listen } from "@tauri-apps/api/event";
  import { open } from "@tauri-apps/plugin-dialog";
  import { empty, send, type Settings, type Snapshot } from "./lib/api";
  import { action } from "./lib/keys";
  import ControlBar from "./lib/ControlBar.svelte";
  import Playlist from "./lib/Playlist.svelte";
  import SettingsPanel from "./lib/SettingsPanel.svelte";
  import Library from "./lib/Library.svelte";
  import Icon from "./lib/Icon.svelte";
  import PlayerMenu from "./lib/PlayerMenu.svelte";
  import PicturePanel from "./lib/PicturePanel.svelte";
  import SecretRoom from "./lib/SecretRoom.svelte";
  import SubtitleProgress from "./lib/SubtitleProgress.svelte";
  import UpdateBanner from "./lib/UpdateBanner.svelte";

  let view = $state<Snapshot>(empty);
  let settings = $state<Settings>({
    language: "auto", seek_step_seconds: 5, audio_languages: ["tha", "eng"], subtitle_languages: ["tha"], auto_resume: true, auto_next: true,
    max_volume: 100, hardware_decoding: "auto", subtitle_font: "Leelawadee UI", subtitle_size: 100, subtitle_color: "#FFFFFF",
    subtitle_outline_color: "#000000", subtitle_outline: 2, subtitle_margin: 40, audio_device: null, passthrough: false,
    ai_enabled: false, ai_endpoint: "http://localhost:11434", ai_model: null,
    translator: "ollama", subtitle_ollama_model: null, subtitle_claude_model: "sonnet", whisper_model: null,
  });
  let showSettings = $state(false);
  $effect(() => setLanguage(settings.language));
  let showPicture = $state(false);
  let barHeight = $state(0);
  let menu = $state<{ x: number; y: number } | null>(null);
  let shifted = $state<string | null>(null);
  let shiftedTimer: number | undefined;
  let screen = $state<"starting" | "library" | "player" | "secret">("starting");
  let library: ReturnType<typeof Library>;
  let secret = $state(false); // the room is on screen, or the film playing came from it
  let room = $state<ReturnType<typeof SecretRoom>>();
  let awake = $state(true);
  let startupError = $state<string | null>(null);
  let sleep: number | undefined;
  let pressed: { x: number; y: number } | null = null;
  let sideways = 0;

  const visible = $derived(awake || showSettings || menu !== null || view.state !== "playing");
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
    showPicture = false;
    menu = null;
    if (view.fullscreen) await send("toggle_fullscreen");
    await send("close_player");
    if (secret) {
      screen = "secret";
      room?.reload();
    } else {
      screen = "library";
      library.reload();
    }
  }

  /** Ctrl + Shift + H: in, or straight out from wherever the room's films are showing. */
  async function toggleSecret() {
    if (screen === "starting") return;
    if (secret) return leaveSecret();
    if (screen === "player") await toLibrary();
    showSettings = false;
    secret = true;
    screen = "secret";
  }

  async function leaveSecret() {
    if (screen === "player" && view.fullscreen) await send("toggle_fullscreen");
    showPicture = false;
    showSettings = false;
    menu = null;
    screen = "library";
    secret = false;
    await send("secret_lock");
    library.reload();
  }

  async function pickFile() {
    const path = await open({ filters: [{ name: t("วิดีโอ"), extensions: ["mp4", "mkv", "avi", "mov"] }] });
    if (typeof path === "string") play(path);
  }

  const togglePlaylist = () => send("set_playlist", { open: !view.playlist_open, width: view.playlist_width });
  const volumeBy = (step: number) => send("set_volume", { percent: view.volume + step });

  /** The next track after the chosen one; subtitles also pass through "off". */
  function cycle(command: string, ids: number[], chosen: number | null) {
    if (ids.length) send(command, { id: ids[(ids.indexOf(chosen ?? ids[0]) + 1) % ids.length] });
  }

  function keydown(e: KeyboardEvent) {
    if (e.ctrlKey && e.shiftKey && e.code === "KeyH") {
      e.preventDefault();
      if (!e.repeat) toggleSecret();
      return;
    }
    if (screen === "secret" && e.code === "Escape") return room?.back();
    const typing = e.target instanceof HTMLInputElement && ["text", "number", "password"].includes(e.target.type);
    if (e.altKey || typing) return;
    if (showSettings) { // Space and the arrows belong to the form
      if (e.code === "Escape") showSettings = false;
      return;
    }
    if (e.code === "Escape" && (menu || showPicture)) { // close what is open first
      if (menu) menu = null;
      else showPicture = false;
      return;
    }
    if (screen === "secret") return;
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
    } else if (command === "delay_subtitle" || command === "delay_audio") {
      send(command, args);
      const ms = (command === "delay_subtitle" ? view.subtitle_delay_ms : view.audio_delay_ms) + (args.ms as number);
      shifted = `${t(command === "delay_subtitle" ? "ซับ" : "เสียง")} ${ms > 0 ? "+" : ""}${ms} ms`;
      clearTimeout(shiftedTimer);
      shiftedTimer = setTimeout(() => (shifted = null), 1500);
    } else send(command, args);
  }

  function wheel(e: WheelEvent) {
    if (screen !== "player") return; // the page scrolls itself
    wake();
    if ((e.target as HTMLElement).closest("aside, .panel, .menu")) return; // those scroll themselves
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
      listen<string>("open-file", (e) => play(e.payload)),
      listen<{ paths: string[] }>("tauri://drag-drop", (e) => {
        const video = e.payload.paths.find((p) => /\.(mp4|mkv|avi|mov)$/i.test(p));
        const subtitle = e.payload.paths.find((p) => /\.(srt|ass)$/i.test(p));
        if (video) play(video);
        else if (subtitle && screen === "player") send("add_subtitle", { path: subtitle });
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

<!-- "fill" follows the shape of the window -->
<svelte:window onkeydown={keydown} onwheel={wheel} onpointermove={wake} onpointerup={() => (pressed = null)}
               oncontextmenu={(e) => e.preventDefault()}
               onresize={() => { if (view.aspect === "fill") send("set_aspect", { aspect: "fill" }); }} />

{#if screen === "player"}
  <div class={["picture", { idle: !visible }]} role="presentation" onpointerdown={down} onpointermove={move}
       ondblclick={() => send("toggle_fullscreen")} oncontextmenu={(e) => (menu = { x: e.clientX, y: e.clientY })}></div>

  {#if message}<div class="notice">{t(message)}</div>
  {:else if view.state === "idle"}<div class="notice">{t("ลากไฟล์วิดีโอมาวาง หรือกด Ctrl + O")}</div>{/if}

  {#if view.next_in_seconds !== null}
    <div class="next">
      {t("กำลังเล่นตอนถัดไปใน {n} วินาที", { n: view.next_in_seconds })}
      <button onclick={() => send("step", { offset: 1 })}>{t("เล่นเลย")}</button>
      <button onclick={() => send("cancel_next")}>{t("ยกเลิก")}</button>
    </div>
  {/if}

  {#if visible}
    {#if view.playlist_open}<Playlist {view} bottom={barHeight} />{/if}
    <ControlBar {view} bind:height={barHeight} onPlaylist={togglePlaylist} onOpen={pickFile} onSettings={() => (showSettings = !showSettings)}
                onPicture={() => (showPicture = !showPicture)} />
  {/if}

  {#if shifted}<div class="notice">{shifted}</div>{/if}
  {#if showPicture}<PicturePanel {view} onClose={() => (showPicture = false)} />{/if}

  {#if visible}<button class="home" title={t("กลับหน้าหลัก")} onclick={toLibrary}><Icon name="left" size={18} />{t("หน้าหลัก")}</button>{/if}
{/if}

{#if menu && screen === "player"}
  <PlayerMenu {view} x={menu.x} y={menu.y} onClose={() => (menu = null)} onPicture={() => (showPicture = true)}
              onPlaylist={togglePlaylist} onOpen={pickFile} onSettings={() => (showSettings = true)} onHome={toLibrary} />
{/if}

<Library bind:this={library} hidden={screen !== "library"} onPlay={play} onSettings={() => (showSettings = true)}
         onOpenFile={pickFile} />
{#if secret}
  <SecretRoom bind:this={room} hidden={screen !== "secret"} onPlay={play} onLeave={leaveSecret} />
{/if}
{#if screen === "library" && startupError}<div class="notice">{t(startupError)}</div>{/if}

{#if showSettings}
  <SettingsPanel {settings} onClose={(saved) => { if (saved) settings = saved; showSettings = false; }} />
{/if}
<SubtitleProgress low={screen !== "player"} {secret} />
<UpdateBanner hidden={screen !== "library"} />

<style>
  :global(body) { color: #fff; font: 14px/1.5 "Noto Sans Thai Variable", "Segoe UI", "Microsoft YaHei UI", sans-serif; overflow: hidden; user-select: none;
                 -webkit-font-smoothing: antialiased; }
  /* form controls do not take the page font by themselves */
  :global(button), :global(input), :global(select) { font-family: inherit; font-size: inherit; }
  /* almost invisible rather than transparent: a fully transparent pixel lets the click fall through the window */
  .picture { position: fixed; inset: 0; background: rgba(0, 0, 0, 0.004); }
  .picture.idle { cursor: none; }
  .home { position: fixed; top: 0; left: 0; display: inline-flex; align-items: center; gap: 6px; height: 34px; border: 0; border-radius: 0 0 17px 0; padding: 0 16px 0 12px; color: #fff;
          background: rgba(20, 18, 40, 0.78); cursor: pointer; }
  .notice { position: fixed; top: 45%; left: 50%; transform: translateX(-50%); padding: 10px 18px; border-radius: 16px;
            background: rgba(20, 18, 40, 0.85); pointer-events: none; white-space: nowrap; }
  .next { position: fixed; right: 24px; bottom: 140px; padding: 10px 14px; border-radius: 16px; background: rgba(20, 18, 40, 0.92); }
  .next button { margin-left: 10px; border: 0; border-radius: 12px; padding: 6px 14px; color: #fff; background: #7c5cff; cursor: pointer; }
</style>
