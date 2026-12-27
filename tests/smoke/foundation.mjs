import assert from "node:assert/strict";
import { existsSync, writeFileSync } from "node:fs";

import { configFile, launch, main, quit, readConfig, test, until } from "./harness.mjs";

await main(async () => {
  const started = Date.now();
  let moth = await launch({ untouched: true });

  await test("starts on Home with keyboard focus in the sidebar", async () => {
    await moth.view("Home");
    console.log(`      interface ready after ${Date.now() - started} ms, including debugger setup`);
    await moth.holds("focus in sidebar", `document.activeElement.closest("nav") !== null`);
    await moth.shot("home");
  });
  await test("opens the terminal at first, without taking focus", async () => {
    await moth.holds("a shell's prompt", `/>\\s*$/.test([...document.querySelectorAll(".xterm-rows > div")].map((d) => d.textContent.trim()).filter(Boolean).at(-1) ?? "")`);
    await moth.holds("focus in sidebar", `document.activeElement.closest("nav") !== null`);
    await moth.shot("first-start");
    // The other tests are not about it.
    await moth.evaluate(`window.__TAURI_INTERNALS__.invoke("config_set", { file: "settings", key: "general.open_terminal", value: false })`);
    await moth.press("Ctrl+`");
    await moth.press("Ctrl+`");
    await moth.holds("closed", `!document.querySelector("[data-region=terminal]")`);
    await moth.evaluate(`document.querySelector("nav [aria-current]").focus()`);
  });
  await test("creates its configuration files", async () => {
    for (const name of ["settings.toml", "layout.toml", "keybinds.toml"]) assert.ok(existsSync(configFile(name)), name);
  });
  await test("navigates the sidebar with arrows, Enter, End and Space", async () => {
    await moth.press("ArrowDown");
    await moth.press("Enter");
    await moth.view("Settings");
    await moth.press("End");
    await moth.press("Space");
    await moth.view("About");
    await moth.shot("about");
  });
  await test("goes back and forward", async () => {
    await moth.press("Alt+ArrowLeft");
    await moth.view("Settings");
    await moth.press("Alt+ArrowRight");
    await moth.view("About");
  });
  await test("opens views by shortcut and by mouse", async () => {
    await moth.press("Ctrl+3");
    await moth.view("Keybinds");
    await moth.shot("keybinds");
    await moth.click("nav li:nth-child(1) button");
    await moth.view("Home");
    await moth.click("main li:nth-child(1) button");
    await moth.view("Settings");
    await moth.click('header button[aria-label="Go back"]');
    await moth.view("Home");
  });
  await test("moves focus between regions and returns with Escape", async () => {
    await moth.evaluate("document.querySelector('nav button[aria-current]').focus()");
    await moth.press("F6");
    await moth.holds("content focus", `document.activeElement.matches("main") && document.querySelector("footer .context").textContent === "content"`);
    await moth.press("Escape");
    await moth.holds("sidebar focus", `document.activeElement.closest("nav") !== null`);
  });
  await test("does not take typing from a text field", async () => {
    await moth.press("Ctrl+2");
    await moth.view("Settings");
    await moth.evaluate(`document.querySelectorAll("main details").forEach((d) => (d.open = true)); document.querySelector("#font-family").focus()`);
    for (const key of ["J", "Space", "K"]) await moth.press(key);
    await moth.holds("typed text", `document.querySelector("#font-family").value === "j k"`);
    await moth.evaluate(`document.querySelector("#font-family").value = ""`);
    await moth.press("Escape");
    await moth.holds("content focus", `document.activeElement.matches("main")`);
    await moth.shot("settings");
  });
  await test("keeps focus when the sidebar is hidden", async () => {
    await moth.press("Escape");
    await moth.press("Ctrl+B");
    await moth.holds("no sidebar, focus kept", `!document.querySelector("nav") && document.activeElement.matches("main")`);
    await until("layout saved", () => /\[sidebar\]\s+visible = false/.test(readConfig("layout.toml")));
    await moth.press("Ctrl+B");
    await moth.holds("sidebar back", `document.querySelector("nav") !== null`);
  });
  await test("resizes the sidebar by dragging and by shortcut", async () => {
    const [x, y] = await moth.centre(".handle");
    await moth.mouse("mousePressed", x, y);
    await moth.mouse("mouseMoved", x + 40, y);
    await moth.mouse("mouseMoved", x + 80, y);
    await moth.mouse("mouseReleased", x + 80, y);
    const dragged = await until("dragged width saved", () => {
      const width = Number(/width = (\d+)/.exec(readConfig("layout.toml"))[1]);
      return width > 280 && width;
    });
    await moth.press("Ctrl+Alt+ArrowLeft");
    await until("narrower width saved", () => readConfig("layout.toml").includes(`width = ${dragged - 20}`));
  });
  await test("saves settings changed with the keyboard", async () => {
    await moth.press("Ctrl+=");
    await until("font size saved", () => readConfig("settings.toml").includes("font_size = 15"));
    await moth.holds("font size applied", `getComputedStyle(document.documentElement).fontSize === "15px"`);
    await moth.evaluate(`{ const s = document.querySelector("#start-view"); s.value = "about"; s.dispatchEvent(new Event("change", { bubbles: true })); }`);
    await until("start view saved", () => readConfig("settings.toml").includes('start_view = "about"'));
  });
  await test("reloads edited keybinds, reports mistakes and shows conflicts", async () => {
    writeFileSync(
      configFile("keybinds.toml"),
      '[bindings]\n"list.next" = ["J"]\n"view.home" = ["Ctrl+5"]\n"nope" = ["A"]\n"list.last" = ["Banana"]\n',
    );
    await moth.press("Ctrl+Shift+R");
    await moth.holds("problems shown", `document.querySelectorAll('[aria-label="Configuration problems"] li').length === 2`);
    await moth.press("Ctrl+3");
    await moth.view("Keybinds");
    await moth.holds("conflict shown", `document.querySelector('[aria-label="Conflicts"] li')?.textContent.includes("view.about")`);
    await moth.holds("no hint for the losing action", `!document.querySelector("nav li:nth-child(5) kbd")`);
    await moth.shot("conflicts");
    await moth.press("Ctrl+5");
    await moth.view("Home");
    await moth.evaluate(`document.querySelector("nav button[aria-current]").focus()`);
    await moth.press("J");
    await moth.press("Enter");
    await moth.view("Settings");
  });
  await test("backend refuses commands outside the allowed list", async () => {
    const reply = (command) =>
      moth.evaluate(`window.__TAURI_INTERNALS__.invoke(${JSON.stringify(command)}, {}).then(() => "allowed", (e) => "refused: " + e)`);
    assert.match(await reply("plugin:window|close"), /^refused/);
    assert.match(await reply("plugin:webview|create_webview_window"), /^refused/);
  });
  await test("the page makes no network requests and logs no errors", async () => {
    // Prove that requests are being recorded before trusting an empty list.
    assert.ok(moth.requests.length > 0, "no requests recorded at all");
    const outside = moth.requests.filter((url) => !/^(https?:\/\/(tauri|ipc)\.localhost\/|ipc:|data:)/.test(url));
    assert.deepEqual(outside, []);
    assert.deepEqual(moth.errors, []);
  });
  await test("quits with Ctrl+Q", () => quit(moth));

  moth = await launch();
  await test("restores everything after a restart", async () => {
    await moth.view("About");
    await moth.holds("font size", `getComputedStyle(document.documentElement).fontSize === "15px"`);
    const width = Number(/width = (\d+)/.exec(readConfig("layout.toml"))[1]);
    await moth.holds("sidebar width", `document.querySelector("nav").offsetWidth === ${width}`);
  });
  await test("starts with a broken settings file and leaves it alone", async () => {
    await quit(moth);
    writeFileSync(configFile("settings.toml"), "not = = toml");
    moth = await launch();
    await moth.view("Home");
    await moth.holds("problem shown", `document.querySelector('[aria-label="Configuration problems"]').textContent.includes("settings.toml")`);
    assert.equal(readConfig("settings.toml"), "not = = toml");
    await moth.shot("broken-config");
    await quit(moth);
  });
});
