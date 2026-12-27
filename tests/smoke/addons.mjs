// Addons, in their real separate processes: the example addon, then hostile ones.
import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { cpSync, existsSync, readFileSync, writeFileSync } from "node:fs";
import { join, resolve } from "node:path";

import { addonTools, powershell, processes, source } from "./addon-tools.mjs";
import { home, launch, main, quit, readConfig, sleep, test, until } from "./harness.mjs";

const TALLY = resolve("examples/addons/tally");
const isAlive = (id) => powershell(`@(Get-Process -Id ${id} -ErrorAction SilentlyContinue).Count`) === "1";

await main(async () => {
  let moth = await launch();
  let { press, type, view, holds } = moth;
  const { text, notice, button, activate, palette, enterPath, dialog, install, openAddon } = addonTools(() => moth);
  const inPalette = async (title) => {
    await press("Ctrl+Shift+P");
    await holds("palette", `document.querySelector("dialog input") !== null`);
    await type(title);
    await sleep(100);
    const found = await moth.evaluate(`document.querySelector("dialog").innerText.includes(${JSON.stringify(title)})`);
    await press("Escape");
    return found;
  };
  const detail = (item) => `document.querySelector('[data-item="${item}"] .muted')?.textContent`;

  await test("installs from a folder, turned off and with nothing allowed", async () => {
    await enterPath(`"${TALLY}"`);
    await dialog();
    assert.deepEqual(await moth.evaluate(`[...document.querySelectorAll("dialog input")].map((i) => i.checked)`), [false, false, false]);
    await holds("turn on has focus", `document.activeElement.textContent.trim() === "Turn on"`);
    await moth.shot("addon-dialog");
    assert.ok(existsSync(join(home, "addons", "tally", "main.js")));
    assert.equal(await moth.evaluate(`document.querySelector("nav").innerText.includes("Tally")`), false);
    assert.equal(processes(moth).length, 0);
  });
  await test("turning it on adds its tab, commands, shortcut and settings, without running it", async () => {
    await press("Enter");
    await holds("tab in the sidebar", `document.querySelector("nav").innerText.includes("Tally")`);
    await press("Escape");
    await holds("focus back in the list", `document.activeElement.dataset.addon === "tally" || document.activeElement.id === "addon-path"`);
    assert.ok(await inPalette("Tally: Add to every tally"));
    assert.ok(await inPalette("Setting: Count by"));
    await press("Ctrl+3");
    await holds("shortcut listed", `document.querySelector('[data-action="addon.tally.count-all"]').innerText.includes("Ctrl+Alt+A")`);
    assert.equal(processes(moth).length, 0);
  });
  await test("a command starts it and opens its tab", async () => {
    const started = Date.now();
    await palette("Tally: Open");
    await view("Tally");
    await text("Nothing to count yet.");
    console.log(`      from command to tab in ${Date.now() - started} ms, ${processes(moth)[0].memory} MB`);
    assert.equal(processes(moth).length, 1);
  });
  await test("its tab works by keyboard, and focus stays put", async () => {
    for (const name of ["Moths", "Lamps"]) {
      await moth.evaluate(`document.querySelector("main input[type=text]").focus()`);
      await type(name);
      await press("Enter");
      await holds(`${name} added`, `${detail(name)} === "0"`);
      await holds("field emptied, focus kept", `document.activeElement.matches("main input[type=text]") && document.activeElement.value === ""`);
    }
    await moth.evaluate(`document.querySelector("[data-item=Moths]").focus()`);
    for (let i = 0; i < 5; i++) await press("Enter");
    await holds("five counted", `${detail("Moths")} === "5"`);
    await press("ArrowDown");
    await press("Enter");
    await holds("other item, focus kept", `${detail("Lamps")} === "1" && document.activeElement.dataset.item === "Lamps"`);
    await moth.shot("addon-tab");
  });
  await test("permissions are refused, allowed and taken away while it runs", async () => {
    await activate("Copy as text");
    await notice("the user has not allowed \"clipboard.write\"");
    await press("Ctrl+Alt+A");
    await holds("counted", `${detail("Moths")} === "6"`);
    await notice("not allowed \"notifications\"");
    const toggle = async (allowed) => {
      await openAddon("tally");
      await moth.evaluate(`document.querySelector("dialog input").focus()`);
      await press("Space");
      await until("saved", () => /permissions = \[\s*"notifications"/.test(readConfig("addons.toml")) === allowed);
      await press("Escape");
    };
    await toggle(true);
    await press("Ctrl+Alt+A");
    await notice("Tally: Total: 10");
    await toggle(false);
    await press("Ctrl+Alt+A");
    await notice("not allowed");
  });
  await test("its settings are MOTH settings, and apply at once", async () => {
    await palette("Setting: Count by");
    await holds("field focused", `document.activeElement.id === "addon.tally.step"`);
    await moth.evaluate(`document.activeElement.select()`);
    await type("10");
    await press("Enter");
    await until("saved", () => /step = 10/.test(readConfig("addons.toml")));
    await moth.shot("addon-settings");
    await moth.click('nav [data-view="addon.tally.main"]');
    await view("Tally");
    await holds("counts so far", `${detail("Moths")} === "8"`);
    await moth.click("[data-item=Moths]");
    await holds("ten more", `${detail("Moths")} === "18"`);
  });
  await test("survives its process being killed, and starts again", async () => {
    execFileSync("taskkill", ["/F", "/PID", String(processes(moth)[0].id)]);
    await text("Tally has stopped: it stopped unexpectedly");
    await activate("Start again");
    await holds("data kept", `${detail("Moths")} === "18"`);
  });
  await test("keeps everything after a restart, and opens on start if chosen", async () => {
    const [{ id }] = processes(moth);
    await moth.evaluate(`window.__TAURI_INTERNALS__.invoke("config_set", { file: "settings", key: "general.start_view", value: "addon.tally.main" })`);
    await quit(moth);
    await until("its process to end", () => !isAlive(id));
    moth = await launch();
    ({ press, type, view, holds } = moth);
    await view("Tally");
    await holds("counts", `${detail("Moths")} === "18"`);
  });
  await test("asks before replacing, then turns it off until reviewed", async () => {
    const newer = join(home, "source", "tally");
    cpSync(TALLY, newer, { recursive: true });
    writeFileSync(join(newer, "addon.json"), readFileSync(join(TALLY, "addon.json"), "utf8").replace('"1.0.0"', '"1.1.0"'));
    await enterPath(newer);
    await text("Tally 1.0.0 is already installed.");
      await text("Replacing it with version 1.1.0");
    await activate("Replace");
    await dialog();
    await holds("off, new version", `document.querySelector("dialog h1").textContent === "Tally 1.1.0" && ${button("Turn on")} !== undefined`);
    await until("stopped", () => processes(moth).length === 0);
    await press("Escape");
  });
  await test("installs a zip file made by Windows, and shows markup as plain text", async () => {
    const html = `<img src=x onerror="window.hacked=1"><script>window.hacked=1</script>`;
    const folder = source("markup", `moth.tabs.on("main", { render: () => [moth.ui.text(${JSON.stringify(html)}), moth.ui.list("L", [{ id: "a", title: ${JSON.stringify(html)} }], "x")] });`);
    const zip = join(home, "markup.zip");
    powershell(`Compress-Archive -Path '${folder}' -DestinationPath '${zip}'`);
    await install(zip);
    await moth.click('nav [data-view="addon.markup.main"]');
    await text("onerror=");
    assert.equal(await moth.evaluate(`window.hacked === undefined && document.querySelector("main img, main script") === null && window.moth === undefined`), true);
  });
  await test("refuses broken and dangerous packages with a reason", async () => {
    for (const [changes, reason] of [
      [{ permissions: ["shell"] }, "shell"],
      [{ api_version: "2" }, "addon API 2"],
      [{ minimum_moth_version: "99.0.0" }, "needs MOTH 99.0.0"],
      [{ id: "../../evil" }, "id "],
    ]) {
      const folder = source("bad", "", changes);
      await enterPath(folder);
      await text("Not installed:");
      await text(reason);
    }
    await enterPath("no\\such\\file.zip");
    await text("give the full path");
  });
  await test("runs the example from the guide", async () => {
    const guide = readFileSync("docs/addons.md", "utf8").replaceAll("\r", "");
    const [json, js] = ["json", "js"].map((language) => guide.split("```" + language + "\n")[1].split("```")[0]);
    await install(source("hello", js, JSON.parse(json)));
    await press("Ctrl+Alt+H");
    await notice("not allowed");
    await palette("Open Hello");
    await text("Greeted 1 times");
  });
  await test("stays responsive while an addon loops forever, then ends it", async () => {
    await install(source("loop", `moth.commands.on("go", () => { for (;;) try { for (;;); } catch {} });`));
    const before = processes(moth).length;
    await palette("loop: Go");
    await until("it to start", () => processes(moth).length === before + 1);
    const started = Date.now();
    let slowest = 0;
    await press("Ctrl+1");
    while (Date.now() - started < 2000) {
      const asked = Date.now();
      await moth.evaluate("new Promise((done) => requestAnimationFrame(() => done()))");
      slowest = Math.max(slowest, Date.now() - asked);
    }
    await view("Home");
    console.log(`      slowest frame ${slowest} ms`);
    assert.ok(slowest < 500, `the window froze for ${slowest} ms`);
    await notice("loop has stopped: it took longer than 5 seconds");
    await until("process ended", () => processes(moth).length === before);
  });
  await test("contains memory floods, deep recursion and huge tabs", async () => {
    await install(source("greedy", `
      moth.commands.on("go", () => { const all = []; for (;;) all.push(new Uint8Array(1e6)); });
      moth.commands.on("deep", () => { const deep = () => deep() + 1; deep(); });
      moth.tabs.on("main", { render: () => Array(100000).fill(moth.ui.text("x")) });`,
      { commands: [{ id: "go", title: "Go" }, { id: "deep", title: "Deep" }] }));
    await palette("greedy: Go");
    await notice("memory");
    await palette("greedy: Deep");
    await notice("call stack");
    await palette("Open greedy tab");
    await text("this tab shows too much");
  });
  await test("editing an installed addon takes effect on reload", async () => {
    const file = join(home, "addons", "greedy", "main.js");
    writeFileSync(file, `moth.tabs.on("main", { render: () => [moth.ui.text("edited")] });`);
    await press("Ctrl+Shift+R");
    await text("edited");
  });
  await test("turning it off closes its tab and ends its process", async () => {
    const running = processes(moth).length;
    await moth.evaluate(`document.querySelector('nav [data-view="addon.greedy.main"]').focus()`);
    await openAddon("greedy");
    await activate("Turn off");
    await holds("gone from the sidebar", `!document.querySelector("nav").innerText.includes("greedy")`);
    await until("process ended", () => processes(moth).length === running - 1);
    await press("Escape");
    await press("Alt+ArrowLeft");
    await holds("its tab shows Home", `document.querySelector("main h1").textContent === "Home"`);
  });
  await test("the list has columns, and a toggle that works by mouse and keyboard", async () => {
    await press("Ctrl+4");
    await view("Addons");
    const row = `document.querySelector('[data-addon="tally"]').closest("li")`;
    const box = `${row}.querySelector("input")`;
    // An earlier test left it off.
    if (!(await moth.evaluate(`${box}.checked`))) await moth.click(`li:has([data-addon="tally"]) input`);
    await holds("on", `${box}.checked && ${box}.nextElementSibling.textContent === "on"`);
    const columns = await moth.evaluate(`[...${row}.children].map((cell) => [cell.innerText.trim(), Math.round(cell.getBoundingClientRect().left)])`);
    assert.deepEqual(columns.map(([words]) => words), ["Tally", "1.1.0", columns[2][0], columns[3][0], "on"]);
    assert.ok(columns[2][0] && columns[3][0]);
    const heads = await moth.evaluate(`[...document.querySelector(".head").children].map((cell) => Math.round(cell.getBoundingClientRect().left))`);
    assert.deepEqual(columns.map(([, left]) => left), heads);
    await moth.shot("addon-columns");

    await moth.click(`[data-addon="tally"]`);
    await dialog();
    await press("Escape");
    await holds("focus back on the row", `document.activeElement.dataset.addon === "tally"`);
    await press("Tab");
    await holds("focus on its toggle", `document.activeElement === ${box}`);
    await press("Space");
    await holds("off", `!${box}.checked && ${row}.innerText.includes("off") && !document.querySelector("nav").innerText.includes("Tally")`);
    assert.equal(await moth.evaluate(`document.querySelector("dialog")`), null);
    await press("ArrowDown");
    await holds("focus on an item", `document.activeElement.dataset.addon !== undefined`);
    await moth.click(`li:has([data-addon="tally"]) input`);
    await holds("on", `${box}.checked && document.querySelector("nav").innerText.includes("Tally")`);
    assert.equal(await moth.evaluate(`document.querySelector("dialog")`), null);
  });
  await test("removes everything after a second press", async () => {
    await openAddon("tally");
    await activate("Remove");
    assert.ok(existsSync(join(home, "addons", "tally")));
    await activate("Press again");
    await holds("row gone", `document.querySelector('[data-addon="tally"]') === null && document.querySelector("dialog") === null`);
    await holds("focus kept", `document.activeElement !== document.body`);
    await notice("Tally was removed");
    assert.ok(!existsSync(join(home, "addons", "tally")) && !existsSync(join(home, "addon-data", "tally.json")));
    assert.ok(!readConfig("addons.toml").includes("tally"));
  });
  await test("makes no network requests and logs no errors", async () => {
    assert.deepEqual(moth.requests.filter((url) => !/^(https?:\/\/(tauri|ipc)\.localhost\/|ipc:|data:)/.test(url)), []);
    assert.deepEqual(moth.errors, []);
  });
  await test("no addon outlives MOTH, even if MOTH is killed", async () => {
    await press("Ctrl+4");
    await moth.click('nav [data-view="addon.markup.main"]');
    await text("onerror=");
    const ids = processes(moth).map(({ id }) => id);
    assert.ok(ids.length > 0);
    moth.child.kill();
    await moth.exited;
    await until("processes to end", () => ids.every((id) => !isAlive(id)));
  });
});
