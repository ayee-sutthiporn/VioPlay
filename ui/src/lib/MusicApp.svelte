<script lang="ts">
  // The page of the music window. Films have a window and a player of their own, so nothing here touches them.
  import { onMount } from "svelte";
  import { getCurrentWebview } from "@tauri-apps/api/webview";
  import { open } from "@tauri-apps/plugin-dialog";
  import { setLanguage, t } from "./i18n.svelte";
  import { defaultSettings, empty, hear, send, type Settings, type Snapshot } from "./api";
  import { action, settingsKey } from "./keys";
  import { audios, isMedia } from "./media";
  import { playlists } from "./playlists.svelte";
  import TitleBar from "./TitleBar.svelte";
  import MusicPlayer from "./MusicPlayer.svelte";
  import SettingsPanel from "./SettingsPanel.svelte";

  let view = $state<Snapshot>(empty);
  let settings = $state<Settings>(defaultSettings);
  let showSettings = $state(false);
  let section = $state(0); // of the settings
  let startupError = $state<string | null>(null);
  let sideways = 0;

  $effect(() => setLanguage(settings.language));
  const message = $derived(startupError ?? view.error ?? (view.state === "failed" ? "เปิดเพลงนี้ไม่ได้" : null));

  const play = (path: string) => send("open_path", { path });
  const volumeBy = (step: number) => send("set_volume", { percent: view.volume + step });
  const load = () => send("get_settings").then((s) => (settings = s as Settings));

  async function pickFile() {
    const path = await open({ filters: [{ name: t("เพลง"), extensions: audios }] });
    if (typeof path === "string") play(path);
  }

  /** Keys that mean nothing while a song plays, and Escape, which only closes what is open. */
  const unused = ["toggle_fullscreen", "playlist", "picture", "cycle_aspect", "rate_by", "cycle_audio", "cycle_subtitle", "delay_subtitle", "delay_audio", "escape"];

  function keydown(e: KeyboardEvent) {
    const wanted = settingsKey(e.code, e.ctrlKey);
    if (wanted !== null) {
      e.preventDefault();
      if (wanted !== "open") section = wanted;
      showSettings = true;
      return;
    }
    const typing = e.target instanceof HTMLInputElement && ["text", "number", "password", "search"].includes(e.target.type);
    if (e.altKey || typing) return;
    if (showSettings) { // Space and the arrows belong to the form
      if (e.code === "Escape") showSettings = false;
      return;
    }
    // Enter on a button presses that button
    if (e.code.endsWith("Enter") && (e.target as HTMLElement).closest?.(".music")) return;
    const found = action(e.code, e.ctrlKey, settings.seek_step_seconds);
    if (!found) return;
    e.preventDefault();
    const [command, args] = found;
    if (unused.includes(command)) return;
    if (command === "volume_by") volumeBy(args.step as number);
    else if (command === "pick_file") pickFile();
    else send(command, args);
  }

  function wheel(e: WheelEvent) {
    if ((e.target as HTMLElement).closest(".panel, .menu, .songlist")) return; // those scroll themselves
    if (Math.abs(e.deltaX) > Math.abs(e.deltaY)) {
      sideways += e.deltaX;
      for (; sideways >= 100; sideways -= 100) send("seek_by", { ms: settings.seek_step_seconds * 1000 });
      for (; sideways <= -100; sideways += 100) send("seek_by", { ms: -settings.seek_step_seconds * 1000 });
    } else if (e.deltaY) volumeBy(e.deltaY < 0 ? 5 : -5);
  }

  onMount(() => {
    const stop = [
      hear<Snapshot>("snapshot", (found) => (view = found)),
      // the buttons under a song list that is in its own window
      hear<string>("songs-action", (what) => { if (what === "open") pickFile(); else showSettings = !showSettings; }),
      hear("settings-changed", load),
      getCurrentWebview().onDragDropEvent((e) => {
        // over a playlist the song list takes the files
        if (e.payload.type !== "drop" || playlists.tab) return;
        const found = e.payload.paths.find(isMedia);
        if (found) play(found);
      }),
    ];
    load();
    send("startup_error").then((e) => (startupError = e as string | null));
    return () => stop.forEach((s) => s.then((off) => off()));
  });
</script>

<svelte:window onkeydown={keydown} onwheel={wheel} oncontextmenu={(e) => e.preventDefault()} />

<MusicPlayer {view} step={settings.seek_step_seconds} onOpen={pickFile} onSettings={() => (showSettings = !showSettings)} />
{#if message}<div class="notice">{t(message)}</div>{/if}

<TitleBar title="" maximized={false} home={t("เปิดหน้าต่างหนัง")} onHome={() => send("show_film_window")} onMinimize={() => send("mini_open")} fixed />

{#if showSettings}
  <SettingsPanel {settings} bind:section onClose={(saved) => {
    if (saved) settings = saved;
    showSettings = false;
  }} />
{/if}

<style>
  .notice { position: fixed; top: 45%; left: 50%; transform: translateX(-50%); padding: 10px 18px; border-radius: 16px;
            background: rgba(20, 18, 40, 0.85); pointer-events: none; white-space: nowrap; }
</style>
