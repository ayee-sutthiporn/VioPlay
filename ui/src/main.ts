import { mount } from "svelte";
import { getCurrentWindow } from "@tauri-apps/api/window";
import "@fontsource-variable/noto-sans-thai";
import App from "./App.svelte";
import SongsWindow from "./lib/SongsWindow.svelte";
import MiniPlayer from "./lib/MiniPlayer.svelte";
import MusicApp from "./lib/MusicApp.svelte";

// songs have a window of their own; so do the list pulled out of it and the small floating player. All run this one page
const label = getCurrentWindow().label;
mount(label === "music" ? MusicApp : label === "songs" ? SongsWindow : label === "mini" ? MiniPlayer : App, { target: document.getElementById("app")! });
