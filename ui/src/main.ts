import { mount } from "svelte";
import { getCurrentWindow } from "@tauri-apps/api/window";
import "@fontsource-variable/noto-sans-thai";
import App from "./App.svelte";
import SongsWindow from "./lib/SongsWindow.svelte";

// the song list pulled out of the player is a window of its own, running the same page
mount(getCurrentWindow().label === "songs" ? SongsWindow : App, { target: document.getElementById("app")! });
