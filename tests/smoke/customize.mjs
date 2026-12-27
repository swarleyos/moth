// Workspaces, themes, profiles and the sidebar, in Settings > Personalisation.
import assert from "node:assert/strict";
import { existsSync, readdirSync, readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";

import { addonTools } from "./addon-tools.mjs";
import { configFile, home, launch, main, quit, readConfig, test, until } from "./harness.mjs";

const TABS = `[...document.querySelectorAll("header li button:first-child")].map((b) => b.textContent).join()`;
const ACTIVE = `document.querySelector("header li.active button").textContent`;
const BACKGROUND = `getComputedStyle(document.body).backgroundColor`;

await main(async () => {
  let moth = await launch();
  const { text, notice, palette } = addonTools(() => moth);
  const press = (keys) => moth.press(keys);
  const holds = (what, check) => moth.holds(what, check);
  const row = (list, title) => `[...document.querySelectorAll('ul[aria-label="${list}"] [data-row]')].find((r) => r.querySelector("span").textContent === ${JSON.stringify(title)})`;
  const rows = (list) => moth.evaluate(`[...document.querySelectorAll('ul[aria-label="${list}"] [data-row]')].map((r) => r.innerText.replace(/\\s+/g, " ").trim())`);
  const go = async () => {
    await press("Ctrl+2");
    await moth.view("Settings");
    await moth.click('main [data-view="customize"]');
    await moth.view("Personalisation");
    await moth.unfold();
  };
  const enter = async (id, value) => {
    await moth.evaluate(`{ const i = document.getElementById("${id}"); i.focus(); i.select(); }`);
    await moth.type(value);
    await press("Enter");
  };
  /** Chooses from a row's menu, by keyboard. */
  const menu = async (list, title, label) => {
    await holds(`row ${title}`, `${row(list, title)} !== undefined`);
    await moth.evaluate(`${row(list, title)}.focus()`);
    await press("M");
    await holds("menu", `document.querySelector("dialog") !== null`);
    const entries = await moth.evaluate(`[...document.querySelectorAll("dialog button")].map((b) => b.textContent)`);
    assert.ok(entries.includes(label), `${label} is not in ${entries}`);
    for (let i = entries.indexOf(label); i > 0; i--) await press("ArrowDown");
    await press("Enter");
    await holds("menu closed", `document.querySelector("dialog") === null`);
  };
  /** Answers a question. Focus starts on Cancel. */
  const confirm = async (label) => {
    await holds("focus on Cancel", `document.activeElement.textContent === "Cancel"`);
    await press("Tab");
    await holds(label, `document.activeElement.textContent === "${label}"`);
    await press("Enter");
    // MOTH then moves the focus, which must not take it from the next step.
    await holds("focus after the answer", `![...document.querySelectorAll("main button")].some((b) => b.textContent === "Cancel") && document.activeElement !== document.body`);
  };
  const color = (key, value) => moth.evaluate(`{ const i = document.querySelector('[data-hex="colors.${key}"]'); i.focus(); i.value = "${value}"; i.dispatchEvent(new Event("change", { bubbles: true })); }`);

  await test("Settings leads to Personalisation, and every section starts closed", async () => {
    const closed = `document.querySelectorAll("main details").length > 3 && !document.querySelector("main details[open]")`;
    await press("Ctrl+2");
    await moth.view("Settings");
    await holds("all closed", closed);
    await moth.shot("settings-closed");
    // Tab reaches the first section after the list, and Enter opens it.
    await moth.evaluate(`document.querySelector("main summary").focus()`);
    await press("Enter");
    await holds("open", `document.querySelector("main details").open && document.querySelectorAll("main details[open]").length === 1`);
    await press("Tab");
    await holds("in its first field", `document.activeElement.id === "start-view"`);
    await moth.shot("settings-open");
    await moth.click('main [data-view="customize"]');
    await moth.view("Personalisation");
    await holds("all closed here too", closed);
    await holds("Settings marked, no entry of its own", `document.querySelector("nav [aria-current]").dataset.view === "settings" && !document.querySelector('nav [data-view="customize"]')`);
    await moth.shot("personalisation-closed");
    await moth.click("main .back");
    await moth.view("Settings");
    await holds("still open", `document.querySelector("main details").open`);
    await press("Ctrl+1");
  });
  await test("saves tabs and panels as a workspace, and brings them back", async () => {
    await press("Ctrl+2");
    await press("Ctrl+T");
    await go();
    await press("Ctrl+B");
    await holds("sidebar hidden", `!document.querySelector("nav")`);
    await enter("new-workspace", "Night work");
    await holds("in the status bar", `document.querySelector("footer .workspace")?.textContent === "Night work"`);
    assert.deepEqual(await rows("Workspaces"), ["Night work current"]);
    await press("Ctrl+B");
    await press("Ctrl+W");
    await holds("one tab", `${TABS} === "Settings"`);
    await go();
    await enter("new-workspace", "Plain");
    await holds("two", `document.querySelector("footer .workspace").textContent === "Plain"`);
    await moth.shot("customize");
    await palette("Workspace: Night work");
    await holds("tabs back", `${TABS} === "Settings,Personalisation" && ${ACTIVE} === "Personalisation" && !document.querySelector("nav")`);
    await palette("Workspace: Plain");
    await holds("the other", `${TABS} === "Personalisation" && document.querySelector("nav") !== null`);
  });
  await test("asks before saving over or deleting a workspace", async () => {
    await enter("new-workspace", "Night work");
    await text("Save over it?");
    await press("Enter");
    await holds("focus back", `document.activeElement.id === "new-workspace"`);
    assert.match(readConfig("workspaces.toml"), /tabs = \[\s*"settings",\s*"customize",?\s*\]/);
    await menu("Workspaces", "Plain", "Delete");
    await confirm("Delete");
    await until("deleted", async () => (await rows("Workspaces")).length === 1);
    await holds("focus kept", `document.activeElement !== document.body`);
    await enter("new-workspace", "../up");
    await notice("use up to 40 letters");
  });
  await test("edits a copy of a built-in theme, and shows it at once", async () => {
    await palette("Edit theme");
    await holds("editor", `document.activeElement.id === "theme-name" && document.activeElement.value === "Lamp copy"`);
    await holds("its sections are closed", `document.querySelectorAll(".editor details").length === 3 && !document.querySelector(".editor details[open]")`);
    await moth.shot("theme-editor-closed");
    await moth.unfold();
    await color("background", "#102030");
    await holds("new background", `${BACKGROUND} === "rgb(16, 32, 48)"`);
    const saved = () => JSON.parse(readFileSync(join(home, "themes", "lamp-copy", "colors.json"), "utf8")).background;
    await until("saved", () => saved() === "#102030");
    // While picking, it shows but is not saved yet.
    const pick = (type, value) => moth.evaluate(`{ const i = document.querySelector('[data-color="colors.background"]'); i.value = "${value}"; i.dispatchEvent(new Event("${type}", { bubbles: true })); }`);
    await pick("input", "#203040");
    await holds("preview", `${BACKGROUND} === "rgb(32, 48, 64)"`);
    assert.equal(saved(), "#102030");
    await pick("change", "#304050");
    await until("picked", () => saved() === "#304050");
    await moth.shot("theme-editor");
    await color("foreground", "#304050");
    await text("Hard to read: text on window");
    const undo = `[...document.querySelectorAll(".editor button")].find((b) => b.textContent === "Undo")`;
    await moth.evaluate(`${undo}.click()`);
    await holds("readable again", `!document.querySelector(".warning")`);
    await moth.evaluate(`${undo}.click()`);
    await holds("first colour back", `${BACKGROUND} === "rgb(16, 32, 48)"`);
    await color("background", "url(x)");
    await notice("is not a colour");
    await holds("old value back", `document.querySelector('[data-hex="colors.background"]').value === "#102030" && ${BACKGROUND} === "rgb(16, 32, 48)"`);
  });
  await test("exports a theme, and imports it again", async () => {
    await enter("theme-name", "Harbour");
    await holds("renamed", `${row("Themes", "Harbour")} !== undefined`);
    await menu("Themes", "Harbour", "Export");
    await text("Exported to");
    const [file] = readdirSync(join(home, "exports"));
    assert.equal(file, "harbour.zip");
    await menu("Themes", "Harbour", "Delete");
    await confirm("Delete");
    await holds("default theme", `${row("Themes", "Harbour")} === undefined && ${BACKGROUND} !== "rgb(16, 32, 48)"`);
    assert.ok(!existsSync(join(home, "themes", "lamp-copy")));
    const path = join(home, "exports", file);
    await enter("import-theme", `"${path}"`);
    await text("Imported Harbour");
    await holds("in use", `${BACKGROUND} === "rgb(16, 32, 48)"`);
    await enter("import-theme", path);
    await text("Replace it?");
    await confirm("Replace");
    await text("Imported Harbour");
    writeFileSync(join(home, "bad.zip"), "not a zip");
    await enter("import-theme", join(home, "bad.zip"));
    await text("Not imported: this is not a usable zip file");
  });
  await test("profiles keep their own settings, and addons are left alone", async () => {
    const before = readConfig("addons.toml");
    await enter("new-profile", "Evening");
    await holds("in use", `${row("Profiles", "Evening")}?.innerText.includes("current")`);
    await press("Ctrl+=");
    await holds("larger", `document.documentElement.style.fontSize === "15px"`);
    await palette("Profile: Default");
    await holds("default size", `document.documentElement.style.fontSize === "14px"`);
    await palette("Profile: Evening");
    await holds("larger again", `document.documentElement.style.fontSize === "15px"`);
    assert.equal(readConfig("addons.toml"), before);
    assert.ok(existsSync(configFile("profiles/Evening/settings.toml")));
  });
  await test("hides and moves views in the sidebar", async () => {
    const views = () => moth.evaluate(`[...document.querySelectorAll("nav [data-view]")].map((b) => b.dataset.view).join()`);
    assert.equal(await views(), "home,settings,keybinds,addons,about");
    await menu("Views in the sidebar", "About", "Move up");
    await until("moved", async () => (await views()) === "home,settings,keybinds,about,addons");
    await holds("focus on the moved row", `document.activeElement.dataset.row === "about"`);
    await menu("Views in the sidebar", "About", "Hide");
    await until("hidden", async () => (await views()) === "home,settings,keybinds,addons");
    await holds("one Tab stop", `document.querySelectorAll("nav [tabindex='0']").length === 1`);
    await go();
  });
  await test("the sidebar's own items move by dragging and by shortcut", async () => {
    const views = () => moth.evaluate(`[...document.querySelectorAll("nav [data-view]")].map((b) => b.dataset.view).join()`);
    const item = (id) => moth.evaluate(`(() => { const r = document.querySelector('nav [data-view="${id}"]').getBoundingClientRect(); return [r.x + 60, r.y, r.height]; })()`);
    /** Drags an item to the top or bottom edge of another, and returns how to let go. */
    const drag = async (id, target, edge) => {
      const [x, y, height] = await item(id);
      const [, top, size] = await item(target);
      const to = edge === "top" ? top + 3 : top + size - 3;
      await moth.mouse("mousePressed", x, y + height / 2);
      for (const part of [0.3, 0.7, 1]) await moth.mouse("mouseMoved", x, y + height / 2 + (to - y - height / 2) * part);
      return () => moth.mouse("mouseReleased", x, to);
    };
    assert.equal(await views(), "home,settings,keybinds,addons");
    let release = await drag("addons", "settings", "top");
    await holds("shows where it goes", `document.querySelector("nav li.before [data-view=settings]") !== null`);
    await moth.shot("sidebar-drag");
    await release();
    await until("moved up", async () => (await views()) === "home,addons,settings,keybinds");
    await moth.view("Personalisation");
    release = await drag("home", "keybinds", "bottom");
    await release();
    await until("moved to the end", async () => (await views()) === "addons,settings,keybinds,home");
    release = await drag("home", "addons", "top");
    await press("Escape");
    await release();
    await holds("cancelled", `!document.querySelector("nav .dragged")`);
    assert.equal(await views(), "addons,settings,keybinds,home");
    await moth.view("Personalisation");
    await moth.click('nav [data-view="home"]');
    await moth.view("Home");
    await moth.evaluate(`document.querySelector('nav [data-view="home"]').focus()`);
    for (let i = 0; i < 5; i++) await press("Alt+ArrowUp");
    await until("moved to the top", async () => (await views()) === "home,addons,settings,keybinds");
    await holds("focus kept", `document.activeElement.dataset.view === "home"`);
    await press("Alt+ArrowDown");
    await until("moved down", async () => (await views()) === "addons,home,settings,keybinds");
    assert.match(readConfig("profiles/Evening/layout.toml"), /order = \[\s*"addons",\s*"home",\s*"settings",\s*"keybinds"/);
    // The list in Personalisation has hidden views too.
    await go();
    await moth.evaluate(`${row("Views in the sidebar", "Addons")}.focus()`);
    await press("Alt+ArrowDown");
    await until("moved from the list", async () => (await views()) === "home,addons,settings,keybinds");
    await holds("focus kept in the list", `document.activeElement.dataset.row === "addons"`);
  });
  await test("the status bar can be at the top", async () => {
    await moth.evaluate(`window.__TAURI_INTERNALS__.invoke("config_set", { file: "layout", key: "status_bar.position", value: "top" })`);
    await press("Ctrl+Shift+R");
    await holds("at the top", `document.querySelector("footer").getBoundingClientRect().top < 60`);
    await moth.shot("status-top");
    await moth.evaluate(`[...document.querySelectorAll("main button")].find((b) => b.textContent === "Reset the whole layout").focus()`);
    await press("Enter");
    await confirm("Reset");
    await holds("reset", `document.querySelector("footer").getBoundingClientRect().top > 300 && document.querySelector('nav [data-view="about"]') !== null`);
  });
  await test("the keybind editor finds a shortcut by pressing it", async () => {
    await press("Ctrl+3");
    await moth.view("Keybinds");
    await moth.evaluate(`[...document.querySelectorAll("main button")].find((b) => b.textContent === "Find by pressing").click()`);
    await press("Ctrl+B");
    await holds("found", `[...document.querySelectorAll("[data-action]")].map((b) => b.dataset.action).join() === "layout.toggle_sidebar"`);
    await holds("sidebar untouched", `document.querySelector("nav") !== null`);
    await moth.evaluate(`[...document.querySelectorAll("main button")].find((b) => b.textContent === "Show all").click()`);
    await holds("workspace can have a shortcut", `document.querySelector('[data-action="workspace.open.Night work"]') !== null`);
  });
  await test("starts with the chosen workspace and profile", async () => {
    await moth.evaluate(`window.__TAURI_INTERNALS__.invoke("config_set", { file: "settings", key: "general.start_view", value: "workspace:Night work" })`);
    await quit(moth);
    moth = await launch();
    await holds("workspace", `${TABS} === "Settings,Personalisation" && document.querySelector("footer .workspace").textContent === "Night work"`);
    await holds("profile", `document.documentElement.style.fontSize === "15px"`);
    await go();
    await menu("Profiles", "Default", "Use");
    await holds("switched", `${row("Profiles", "Default")}.innerText.includes("current")`);
    await menu("Profiles", "Evening", "Delete");
    await confirm("Delete");
    await until("deleted", () => !existsSync(configFile("profiles/Evening")));
  });
  await test("makes no network requests and logs no errors", async () => {
    assert.deepEqual(moth.requests.filter((url) => !/^(https?:\/\/(tauri|ipc)\.localhost\/|ipc:|data:)/.test(url)), []);
    assert.deepEqual(moth.errors, []);
  });
});
