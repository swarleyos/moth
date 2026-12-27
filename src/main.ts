import "./styles/tokens.css";
import "./styles/base.css";

import { mount } from "svelte";

import { addons } from "./addons/addons.svelte";
import { customize, WORKSPACE_PREFIX } from "./customize/customize.svelte";
import Shell from "./layouts/Shell.svelte";
import { navigation } from "./navigation/navigation.svelte";
import { app } from "./stores/app.svelte";

const target = document.getElementById("app")!;

try {
  await app.load();
  await addons.listen();
  const { start_view: start, open_terminal } = app.config.settings.general;
  if (open_terminal && !app.panel("terminal").visible) await app.setPanel("terminal", "visible", true);
  navigation.start(start);
  // A workspace brings its own panels.
  if (start.startsWith(WORKSPACE_PREFIX)) await customize.openWorkspace(start.slice(WORKSPACE_PREFIX.length));
  mount(Shell, { target });
} catch (error) {
  // No theme has loaded, so the default text colour could be black on black.
  target.style.color = "#ddd";
  // Without the interface, there is no close button either.
  target.textContent = `MOTH could not start: ${error} (Press Alt+F4 to close this window.)`;
}
