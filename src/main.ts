import "./app.css";
import { mount } from "svelte";
import App from "./App.svelte";
import { applyPreferences } from "./lib/preferences.svelte";

applyPreferences();

const app = mount(App, {
  target: document.getElementById("app")!,
});

export default app;
