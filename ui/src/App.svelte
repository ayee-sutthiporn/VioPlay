<script lang="ts">
  import { setLanguage, t } from "./lib/i18n.svelte";
  import { onMount } from "svelte";
  import { listen } from "@tauri-apps/api/event";
  import { getCurrentWebview } from "@tauri-apps/api/webview";
  import { open } from "@tauri-apps/plugin-dialog";
  import { aspects, empty, rates, send, type Settings, type Snapshot } from "./lib/api";
  import { action, settingsKey } from "./lib/keys";
  import TitleBar from "./lib/TitleBar.svelte";
  import ControlBar from "./lib/ControlBar.svelte";
  import Playlist from "./lib/Playlist.svelte";
  import MusicPlayer from "./lib/MusicPlayer.svelte";
  import { audios, isMedia, videos } from "./lib/media";
  import { playlists } from "./lib/playlists.svelte";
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
    ai_enabled: false, ai_endpoint: "http://localhost:11434", ai_model: null, ai_web_names: false,
    tmdb_enabled: false, tmdb_key: "", translator: "ollama", subtitle_ollama_model: null, subtitle_claude_model: "sonnet", whisper_model: null,
  });
  let showSettings = $state(false);
  let section = $state(0); // of the settings
  // the title bar takes the top of the window, but not in full screen
  $effect(() => document.documentElement.style.setProperty("--top", view.fullscreen ? "0px" : "32px"));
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
  const message = $derived(startupError ?? view.error ?? (view.state === "failed" ? (view.music ? "เปิดเพลงนี้ไม่ได้" : "เปิดวิดีโอนี้ไม่ได้") : null));
  // songs get the tall window of a music player; the video window comes back when they are left
  const music = $derived(screen === "player" && view.music);
  $effect(() => { send("set_music_window", { on: music }); });
  // the small player is for songs only: a film brings the big window back
  $effect(() => { if (!music) send("mini_close"); });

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
    const path = await open({ filters: [
      { name: t("วิดีโอและเพลง"), extensions: [...videos, ...audios] },
      { name: t("วิดีโอ"), extensions: videos },
      { name: t("เพลง"), extensions: audios },
    ] });
    if (typeof path === "string") play(path);
  }

  /** The music button of the main page: on with last time's songs, or else the first are chosen. */
  async function toMusic() {
    if (await send("music_resume")) {
      screen = "player";
      wake();
      return;
    }
    const path = await open({ filters: [{ name: t("เพลง"), extensions: audios }] });
    if (typeof path === "string") play(path);
  }

  function flash(text: string) {
    shifted = text;
    clearTimeout(shiftedTimer);
    shiftedTimer = setTimeout(() => (shifted = null), 1500);
  }

  /** The logo: back to where the app begins, from wherever one is. */
  async function goHome() {
    if (screen === "starting") return;
    if (screen === "player") await toLibrary();
    if (secret) await leaveSecret();
    showSettings = false;
    library.home();
  }

  const togglePlaylist = () => send("set_playlist", { open: !view.playlist_open, width: view.playlist_width });
  const volumeBy = (step: number) => send("set_volume", { percent: view.volume + step });

  /** The next track after the chosen one; subtitles also pass through "off". */
  function cycle(command: string, ids: number[], chosen: number | null) {
    if (ids.length) send(command, { id: ids[(ids.indexOf(chosen ?? ids[0]) + 1) % ids.length] });
  }

  /** Keys that mean nothing while a song plays. */
  const forPictures = ["toggle_fullscreen", "playlist", "picture", "cycle_aspect", "rate_by", "cycle_audio", "cycle_subtitle", "delay_subtitle", "delay_audio"];

  function keydown(e: KeyboardEvent) {
    if (e.ctrlKey && e.shiftKey && e.code === "KeyH") {
      e.preventDefault();
      if (!e.repeat) toggleSecret();
      return;
    }
    if (screen === "secret" && e.code === "Escape") return room?.back();
    const wanted = settingsKey(e.code, e.ctrlKey);
    if (wanted !== null && (screen === "library" || screen === "player")) {
      e.preventDefault();
      if (wanted !== "open") section = wanted;
      showPicture = false;
      menu = null;
      showSettings = true;
      return;
    }
    const typing = e.target instanceof HTMLInputElement && ["text", "number", "password", "search"].includes(e.target.type);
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
      else if (e.ctrlKey && e.code === "KeyF") { e.preventDefault(); library.find(); }
      return;
    }
    // Enter on a button of a menu or a panel presses that button
    if (e.code.endsWith("Enter") && (e.target as HTMLElement).closest?.(".menu, .panel, aside, .music")) return;
    const found = action(e.code, e.ctrlKey, settings.seek_step_seconds);
    if (!found) return;
    e.preventDefault();
    wake();
    const [command, args] = found;
    if (command === "toggle_fullscreen" && e.repeat) return;
    if (view.music && forPictures.includes(command)) return;
    if (command === "volume_by") volumeBy(args.step as number);
    else if (command === "playlist") togglePlaylist();
    else if (command === "picture") showPicture = !showPicture;
    else if (command === "cycle_aspect") {
      const [aspect, label] = aspects[(aspects.findIndex(([a]) => a === view.aspect) + 1) % aspects.length];
      send("set_aspect", { aspect });
      flash(`${t("อัตราส่วนภาพ")} ${t(label)}`);
    } else if (command === "rate_by") {
      const at = rates.indexOf(view.rate);
      const rate = rates[Math.min(rates.length - 1, Math.max(0, (at < 0 ? rates.indexOf(1) : at) + (args.step as number)))];
      send("set_rate", { rate });
      flash(`${t("ความเร็ว")} ${rate}×`);
    }
    else if (command === "cycle_audio") cycle("select_audio", view.audio.map((t) => t.id), view.audio_id);
    else if (command === "cycle_subtitle") cycle("select_subtitle", [...view.subtitles.map((t) => t.id), -1], view.subtitle_id);
    else if (command === "pick_file") pickFile();
    else if (command === "escape") {
      if (view.fullscreen) send("toggle_fullscreen");
      else toLibrary();
    } else if (command === "delay_subtitle" || command === "delay_audio") {
      send(command, args);
      const ms = (command === "delay_subtitle" ? view.subtitle_delay_ms : view.audio_delay_ms) + (args.ms as number);
      flash(`${t(command === "delay_subtitle" ? "ซับ" : "เสียง")} ${ms > 0 ? "+" : ""}${ms} ms`);
    } else send(command, args);
  }

  function wheel(e: WheelEvent) {
    if (screen !== "player") return; // the page scrolls itself
    wake();
    if ((e.target as HTMLElement).closest("aside, .panel, .menu, .songlist")) return; // those scroll themselves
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
      getCurrentWebview().onDragDropEvent((e) => {
        // over a playlist the song list takes the files
        if (e.payload.type !== "drop" || (music && playlists.tab)) return;
        const video = e.payload.paths.find(isMedia);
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

{#if music}
  <MusicPlayer {view} step={settings.seek_step_seconds} onOpen={pickFile} onSettings={() => (showSettings = !showSettings)} />
  {#if message}<div class="notice">{t(message)}</div>{/if}
{:else if screen === "player"}
  <div class={["picture", { idle: !visible }]} role="presentation" onpointerdown={down} onpointermove={move}
       ondblclick={() => send("toggle_fullscreen")} oncontextmenu={(e) => (menu = { x: e.clientX, y: e.clientY })}></div>

  {#if message}<div class="notice">{t(message)}</div>
  {:else if view.state === "idle"}<div class="notice">{t("ลากไฟล์วิดีโอมาวาง หรือกด Ctrl + O")}</div>{/if}

  {#if visible}
    {#if view.playlist_open}<Playlist {view} bottom={barHeight} />{/if}
    <ControlBar {view} bind:height={barHeight} onPlaylist={togglePlaylist} onOpen={pickFile} onSettings={() => (showSettings = !showSettings)}
                onPicture={() => (showPicture = !showPicture)} />
  {/if}

  {#if shifted}<div class="notice">{shifted}</div>{/if}
  {#if showPicture}<PicturePanel {view} onClose={() => (showPicture = false)} />{/if}

  {#if visible}
    <!-- without a title bar, the name of the film goes up here -->
    <div class={["top", { full: view.fullscreen }]}>
      <button class="home" title={t("กลับหน้าหลัก")} onclick={toLibrary}><Icon name="left" size={18} />{t("หน้าหลัก")}</button>
      {#if view.fullscreen}<span class="name">{view.title}</span>{/if}
    </div>
  {/if}
{/if}

{#if menu && screen === "player" && !music}
  <PlayerMenu {view} x={menu.x} y={menu.y} onClose={() => (menu = null)} onPicture={() => (showPicture = true)}
              onPlaylist={togglePlaylist} onOpen={pickFile} onSettings={() => (showSettings = true)} onHome={toLibrary} />
{/if}

{#if !view.fullscreen}
  <TitleBar title={screen === "player" && !music ? view.title : ""} maximized={view.maximized} onHome={goHome} />
{/if}

<Library bind:this={library} hidden={screen !== "library"} onPlay={play} onSettings={() => (showSettings = true)}
         onOpenFile={pickFile} onMusic={toMusic} />
{#if secret}
  <SecretRoom bind:this={room} hidden={screen !== "secret"} onPlay={play} onLeave={leaveSecret} />
{/if}
{#if screen === "library" && startupError}<div class="notice">{t(startupError)}</div>{/if}

{#if showSettings}
  <SettingsPanel {settings} bind:section onClose={(saved) => {
    if (saved) settings = saved;
    showSettings = false;
    // the folders may have changed, saved or not
    if (screen === "library") library.reload();
    else if (screen === "secret") room?.reload();
  }} />
{/if}
<SubtitleProgress low={screen !== "player"} {secret} />
<UpdateBanner hidden={screen !== "library"} />

<style>
  :global(body) { color: #fff; font: 14px/1.5 "Noto Sans Thai Variable", "Segoe UI", "Microsoft YaHei UI", sans-serif; overflow: hidden; user-select: none;
                 -webkit-font-smoothing: antialiased; }
  /* form controls do not take the page font by themselves */
  :global(button), :global(input), :global(select) { font-family: inherit; font-size: inherit; }
  /* one slim scrollbar everywhere. The standard scrollbar-width and -color must stay unset: they switch these rules off */
  :global(::-webkit-scrollbar) { width: 10px; height: 10px; }
  :global(::-webkit-scrollbar-track), :global(::-webkit-scrollbar-corner) { background: transparent; }
  :global(::-webkit-scrollbar-thumb) { border: 2px solid transparent; border-radius: 5px; background: #3a365a; background-clip: padding-box; }
  :global(::-webkit-scrollbar-thumb:hover) { background-color: #7c5cff; }
  /* almost invisible rather than transparent: a fully transparent pixel lets the click fall through the window */
  .picture { position: fixed; inset: var(--top, 32px) 0 0; background: rgba(0, 0, 0, 0.004); }
  .picture.idle { cursor: none; }
  .top { position: fixed; top: var(--top, 32px); left: 0; display: flex; align-items: center; gap: 14px; max-width: 100%; }
  .top.full { right: 0; background: rgba(20, 18, 40, 0.78); }
  .name { min-width: 0; overflow: hidden; white-space: nowrap; text-overflow: ellipsis; font-size: 16px; font-weight: 600; }
  .home { flex: none; display: inline-flex; align-items: center; gap: 6px; height: 34px; border: 0; border-radius: 0 0 17px 0; padding: 0 16px 0 12px; color: #fff;
          background: rgba(20, 18, 40, 0.78); cursor: pointer; }
  .notice { position: fixed; top: 45%; left: 50%; transform: translateX(-50%); padding: 10px 18px; border-radius: 16px;
            background: rgba(20, 18, 40, 0.85); pointer-events: none; white-space: nowrap; }
</style>
