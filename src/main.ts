import { mount } from "svelte";
import App from "./App.svelte";
import { t } from "./i18n";
import { showNotice } from "./stores/player";
import "./styles/app.css";

/**
 * The UI drives playback, settings and history through Tauri's IPC bridge,
 * which exists only inside the app's own webview. Opened from `npm run dev`
 * in a browser, every action fails with a bare `TypeError: Cannot read
 * properties of undefined (reading 'invoke')` — say what is actually wrong
 * instead of letting that reach the user as a playback error.
 */
if (!("__TAURI_INTERNALS__" in window)) {
  showNotice(t("notices.notInApp"), "error");
  console.error(
    "BatPlayer: no Tauri IPC bridge — this page is not running inside the app window. Start it with `npm run tauri dev` (or a built installer) instead of opening the dev-server URL in a browser.",
  );
}

const app = mount(App, {
  target: document.getElementById("app")!,
});

export default app;
