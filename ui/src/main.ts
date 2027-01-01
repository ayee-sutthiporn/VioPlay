import { mount } from "svelte";
import { getCurrentWindow } from "@tauri-apps/api/window";
import "@fontsource-variable/noto-sans-thai";
import App from "./App.svelte";
import SongsWindow from "./lib/SongsWindow.svelte";
import MiniPlayer from "./lib/MiniPlayer.svelte";

// the song list pulled out of the player, and the small floating player, are windows of their own running the same page
const label = getCurrentWindow().label;
mount(label === "songs" ? SongsWindow : label === "mini" ? MiniPlayer : App, { target: document.getElementById("app")! });
