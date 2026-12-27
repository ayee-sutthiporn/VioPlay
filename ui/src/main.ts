import { mount } from "svelte";
import "@fontsource-variable/noto-sans-thai";
import App from "./App.svelte";

mount(App, { target: document.getElementById("app")! });
