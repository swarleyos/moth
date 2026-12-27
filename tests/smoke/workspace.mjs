// Tabs, panels, the command palette, the status bar and themes.
import assert from "node:assert/strict";
import { mkdirSync, writeFileSync } from "node:fs";
import { join } from "node:path";

import { powershell } from "./addon-tools.mjs";
import { configFile, home, launch, main, quit, readConfig, sleep, test, until } from "./harness.mjs";

const TABS = `[...document.querySelectorAll("header li button:first-child")].map((b) => b.textContent).join()`;
/** Must be asked while the window is open: a minimized one is not found. */
const handleOf = (moth) => Number(powershell(`(Get-Process -Id ${moth.child.pid}).MainWindowHandle`));
/** What Windows says about a window, after running `first`. */
const windowState = (handle, first = "") =>
  JSON.parse(
    powershell(`Add-Type -AssemblyName System.Windows.Forms; Add-Type -Name W -Namespace M -MemberDefinition '
      [DllImport("user32.dll")] public static extern bool IsZoomed(System.IntPtr w);
      [DllImport("user32.dll")] public static extern bool IsIconic(System.IntPtr w);
      [DllImport("user32.dll")] public static extern bool ShowWindow(System.IntPtr w, int c);
      [DllImport("user32.dll")] public static extern bool SetProcessDPIAware();
      [DllImport("user32.dll")] public static extern bool GetWindowRect(System.IntPtr w, int[] r);
      [DllImport("user32.dll")] public static extern bool GetClientRect(System.IntPtr w, int[] r);
      [DllImport("user32.dll")] public static extern bool ClientToScreen(System.IntPtr w, int[] p);';
      [void][M.W]::SetProcessDPIAware(); $w = [IntPtr]${handle}; ${first};
      $r = New-Object int[] 4; $p = New-Object int[] 2; [void][M.W]::GetClientRect($w, $r); [void][M.W]::ClientToScreen($w, $p);
      $o = New-Object int[] 4; [void][M.W]::GetWindowRect($w, $o);
      $a = [System.Windows.Forms.Screen]::FromHandle($w).WorkingArea;
      ConvertTo-Json -Compress @{ maximized = [M.W]::IsZoomed($w); minimized = [M.W]::IsIconic($w);
        caption = ($p[1] - $o[1]) -gt 10; x = $p[0]; y = $p[1]; width = $r[2]; height = $r[3];
        inside = ($p[0] -ge $a.X) -and ($p[1] -ge $a.Y) -and ($p[0] + $r[2] -le $a.Right) -and ($p[1] + $r[3] -le $a.Bottom) }`),
  );
const ACTIVE_TAB = `document.querySelector("header li.active button").textContent`;
const background = (moth) => moth.evaluate(`getComputedStyle(document.body).backgroundColor`);

await main(async () => {
  // A layout file as Phase 1 wrote it.
  mkdirSync(join(home, "config"));
  writeFileSync(configFile("layout.toml"), "# MOTH layout.\n\n[sidebar]\nvisible = true\nwidth = 240 # mine\n\n[status_bar]\nvisible = true\n\n[panels.terminal]\nvisible = false\n");
  writeFileSync(configFile("settings.toml"), "[general]\nopen_terminal = false\n");
  let moth = await launch();
  const { press, view, holds, type } = moth;
  const inSidebar = `document.activeElement.closest("nav") !== null`;
  const pick = async (query) => {
    await press("Ctrl+Shift+P");
    await holds("palette focus", `document.activeElement.matches("dialog input")`);
    await type(query);
    await press("Enter");
    await holds("palette closed", `!document.querySelector("dialog")`);
  };

  await test("opens, switches, moves and closes tabs by keyboard", async () => {
    await view("Home");
    await press("Ctrl+T");
    await press("Ctrl+2");
    await view("Settings");
    await holds("two tabs", `${TABS} === "Home,Settings"`);
    await press("Ctrl+T");
    await press("Ctrl+5");
    await view("About");
    await press("Ctrl+Shift+PageUp");
    await holds("moved left", `${TABS} === "Home,About,Settings"`);
    await press("Ctrl+Tab");
    await view("Settings");
    await press("Ctrl+Tab");
    await view("Home");
    await press("Ctrl+Shift+Tab");
    await view("Settings");
    await holds("tab position", `document.querySelector("footer .tab").textContent === "tab 3/3"`);
    await press("Ctrl+W");
    await view("About");
    await holds("focus kept", inSidebar);
  });
  await test("keeps history separate for each tab", async () => {
    await press("Alt+ArrowLeft");
    await view("Home");
    await press("Alt+ArrowRight");
    await view("About");
    await press("Ctrl+PageUp");
    await holds("first tab has no history", `document.querySelector('header [aria-label="Go back"]').disabled`);
  });
  await test("handles tabs by mouse, and always leaves one", async () => {
    await moth.click('header [aria-label="New tab"]');
    await holds("three tabs", `document.querySelectorAll("header li").length === 3`);
    await moth.click("header li:last-child button:first-child");
    await view("About");
    for (let left = 2; left >= 0; left--) {
      await moth.click("header li:last-child .close");
      await holds("a tab closed", `document.querySelectorAll("header li").length === ${Math.max(left, 1)}`);
    }
    await view("Home");
  });
  await test("opens a sidebar item in a new tab", async () => {
    await moth.evaluate(`document.querySelector("nav button[aria-current]").focus()`);
    await press("ArrowDown");
    await press("Ctrl+Enter");
    await holds("new tab", `${TABS} === "Home,Settings" && ${ACTIVE_TAB} === "Settings"`);
    await press("Ctrl+W");
    await view("Home");
  });
  await test("keeps an unfinished edit when leaving by shortcut", async () => {
    await press("Ctrl+2");
    await view("Settings");
    await moth.unfold();
    await moth.evaluate(`document.querySelector("#font-family").focus()`);
    await type("Consolas");
    await press("Ctrl+1");
    await view("Home");
    await until("font saved", () => readConfig("settings.toml").includes('font_family = "Consolas"'));
    await holds("font applied", `getComputedStyle(document.body).fontFamily.startsWith("Consolas")`);
  });

  await test("runs commands from the palette", async () => {
    await press("Ctrl+P");
    await holds("entries", `document.querySelectorAll("[role=option]").length > 30`);
    await moth.shot("palette");
    await press("ArrowUp");
    await holds("selection wraps", `document.querySelector("[role=option]:last-child").ariaSelected === "true"`);
    await press("Escape");
    await holds("palette closed", `!document.querySelector("dialog")`);
    await pick("open abo");
    await view("About");
  });
  await test("offers actions for where focus was, and runs them there", async () => {
    await moth.evaluate(`document.querySelector("nav button[aria-current]").focus()`);
    await pick("first item");
    await holds("first item focused", `document.activeElement.dataset.view === "home"`);
    await press("F6");
    await press("Ctrl+Shift+P");
    await type("first item");
    await holds("not offered in content", `![...document.querySelectorAll("[role=option]")].some((o) => o.textContent.includes("First item"))`);
    await press("Escape");
    await holds("focus back in content", `document.activeElement.matches("main")`);
  });
  await test("the palette goes to a setting", async () => {
    await pick("setting font size");
    await holds("field focused", `document.activeElement.id === "font-size"`);
    await press("Escape");
  });
  await test("shortcuts outside the palette do nothing while it is open", async () => {
    await press("Ctrl+Shift+P");
    await press("Ctrl+1");
    await press("Ctrl+W");
    await press("Escape");
    await holds("still in Settings", `!document.querySelector("dialog") && document.querySelector("main h1").textContent === "Settings"`);
  });

  await test("shows, moves and resizes the shortcuts panel", async () => {
    await press("Escape");
    await press("Ctrl+/");
    await holds("panel at the bottom", `document.querySelector(".panel.bottom [data-region=shortcuts]") !== null`);
    await holds("lists the current context", `document.querySelector("[data-region=shortcuts]").textContent.includes("Toggle sidebar")`);
    await moth.shot("panel-bottom");
    await press("Ctrl+Alt+ArrowUp");
    await until("height saved", () => /\[panels\.shortcuts\][^[]*size = 240/.test(readConfig("layout.toml")));
    await press("Ctrl+Alt+/");
    await press("Ctrl+Alt+/");
    await holds("panel on the right", `document.querySelector(".panel.right [data-region=shortcuts]") !== null`);
    const [x, y] = await moth.centre(".panel.right .handle");
    await moth.mouse("mousePressed", x, y);
    await moth.mouse("mouseMoved", x - 60, y);
    await moth.mouse("mouseReleased", x - 60, y);
    await until("dragged width saved", () => {
      const size = Number(/\[panels\.shortcuts\][^[]*size = (\d+)/.exec(readConfig("layout.toml"))[1]);
      return size > 290 && size < 310;
    });
  });
  await test("counts every quick press", async () => {
    const before = Number(/font_size = (\d+)/.exec(readConfig("settings.toml"))[1]);
    for (let i = 0; i < 5; i++) await press("Ctrl+=");
    await until("five steps saved", () => readConfig("settings.toml").includes(`font_size = ${before + 5}`));
    for (let i = 0; i < 5; i++) await press("Ctrl+-");
    await until("five steps back", () => readConfig("settings.toml").includes(`font_size = ${before}`));
  });
  await test("moves the sidebar without losing focus", async () => {
    await moth.evaluate(`document.querySelector("nav button[aria-current]").focus()`);
    await press("Ctrl+Alt+B");
    await holds("sidebar on the right, focused", `document.querySelector(".panel.right nav") !== null && ${inSidebar}`);
    await moth.shot("sidebar-right");
    await press("Ctrl+Alt+B");
    await holds("sidebar on the left", `document.querySelector(".panel.left nav") !== null`);
    assert.match(readConfig("layout.toml"), /^# MOTH layout\.[^]*width = 240 # mine/);
  });
  await test("reaches the panel with F6 and leaves with Escape", async () => {
    await press("F6");
    await press("F6");
    await holds("panel focused", `document.activeElement.dataset.region === "shortcuts"`);
    await holds("still shows the previous context", `document.querySelector("[data-region=shortcuts] h2").textContent !== "panel"`);
    await press("Escape");
    await holds("content focused", `document.activeElement.matches("main")`);
  });
  await test("hides single status bar items", async () => {
    await press("Ctrl+2");
    await view("Settings");
    await moth.unfold();
    await moth.click("#status-tab");
    await holds("no tab position", `!document.querySelector("footer .tab") && document.querySelector("footer .context") !== null`);
  });

  await test("changes theme at once from the palette", async () => {
    const before = await background(moth);
    await pick("theme paper");
    await holds("light background", `getComputedStyle(document.body).backgroundColor === "rgb(246, 244, 238)"`);
    assert.notEqual(before, await background(moth));
    await until("theme saved", () => readConfig("settings.toml").includes('theme = "paper"'));
    await press("Ctrl+1");
    await moth.shot("paper");
  });
  await test("loads a user's theme and reports a broken one", async () => {
    const info = JSON.stringify({ schema: 1, name: "Mine", appearance: "dark" });
    for (const id of ["mine", "broken"]) {
      mkdirSync(join(home, "themes", id), { recursive: true });
      writeFileSync(join(home, "themes", id, "theme.json"), info);
    }
    writeFileSync(join(home, "themes/mine/colors.json"), '{"background": "#102030"}');
    writeFileSync(join(home, "themes/broken/colors.json"), '{"background": "url(https://example.com/x)"}');
    await press("Ctrl+Shift+R");
    await holds("one problem", `document.querySelector('[aria-label="Configuration problems"]')?.textContent.includes("themes/broken/colors.json")`);
    await pick("theme mine");
    await holds("user theme", `getComputedStyle(document.body).backgroundColor === "rgb(16, 32, 48)"`);
  });
  await test("stays usable in the smallest window", async () => {
    await moth.send("Emulation.setDeviceMetricsOverride", { width: 560, height: 360, deviceScaleFactor: 1, mobile: false });
    await holds("content has room and nothing spills over", `(() => {
      const main = document.querySelector("main").getBoundingClientRect();
      return main.width >= 200 && main.height >= 90 && document.documentElement.scrollWidth <= 560 && document.documentElement.scrollHeight <= 360; })()`);
    await moth.shot("small");
    await moth.send("Emulation.clearDeviceMetricsOverride");
  });
  await test("its own top bar does what a title bar does", async () => {
    const button = (name) => `header [aria-label="${name}"]`;
    const appears = (name) => holds(name, `document.querySelector('${button(name)}') !== null`);
    const handle = handleOf(moth);
    assert.equal(windowState(handle).caption, false);
    await moth.click(button("Maximize"));
    await appears("Restore");
    const { maximized, inside } = windowState(handle);
    assert.deepEqual({ maximized, inside }, { maximized: true, inside: true }, "it should fill the screen and leave the taskbar free");
    await moth.click(button("Restore"));
    await appears("Maximize");
    // Only the second press of a double click, because the first one starts a real drag.
    const [x, y] = await moth.centre("header .drag-area");
    await moth.send("Input.dispatchMouseEvent", { type: "mousePressed", x, y, button: "left", buttons: 1, clickCount: 2 });
    await moth.send("Input.dispatchMouseEvent", { type: "mouseReleased", x, y, button: "left", clickCount: 2 });
    await appears("Restore");
    await moth.click(button("Restore"));
    await appears("Maximize");
    await moth.click(button("Minimize"));
    await until("minimized", () => windowState(handle).minimized);
    windowState(handle, "[void][M.W]::ShowWindow($w, 9)");
    await until("back", () => !windowState(handle).minimized);
  });
  await test("makes no network requests and logs no errors", async () => {
    assert.ok(moth.requests.length > 0, "no requests recorded at all");
    assert.deepEqual(moth.requests.filter((url) => !/^(https?:\/\/(tauri|ipc)\.localhost\/|ipc:|data:)/.test(url)), []);
    assert.deepEqual(moth.errors, []);
  });
  await test("restores the theme and panels after a restart", async () => {
    await quit(moth);
    moth = await launch();
    await moth.holds("theme and panel", `getComputedStyle(document.body).backgroundColor === "rgb(16, 32, 48)"
      && document.querySelector(".panel.right [data-region=shortcuts]") !== null`);
    // The reply can be lost because the process is ending.
    void moth.click('header [aria-label="Close MOTH"]').catch(() => {});
    assert.equal(await Promise.race([moth.exited, sleep(10_000).then(() => "still running")]), 0);
  });
});
