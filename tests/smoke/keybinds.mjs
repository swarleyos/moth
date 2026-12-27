// The keybind editor.
import assert from "node:assert/strict";
import { writeFileSync } from "node:fs";

import { configFile, launch, main, quit, readConfig, test, until } from "./harness.mjs";

await main(async () => {
  let moth = await launch();
  const { press, view, holds, type } = moth;
  const row = (id) => `document.querySelector('[data-action="${id}"]')`;
  const buttons = `[...document.querySelectorAll("dialog button")].map((b) => b.textContent)`;
  const edit = async (id) => {
    await moth.evaluate(`${row(id)}.focus()`);
    await press("Enter");
    await holds("editor open", `document.activeElement.textContent === "Add shortcut"`);
  };
  const closed = () => holds("editor closed", `!document.querySelector("dialog")`);
  const saved = (text) => until(`${text} saved`, () => readConfig("keybinds.toml").includes(text));

  await test("finds actions by name, key and context", async () => {
    await press("Ctrl+3");
    await view("Keybinds");
    await moth.click("input[type=search]");
    await type("ctrl+b");
    await holds("one match by key", `document.querySelectorAll("[data-action]").length === 1 && ${row("layout.toggle_sidebar")} !== null`);
    await moth.evaluate(`document.querySelector("input[type=search]").select()`);
    await type("status bar");
    await holds("match by name", `${row("layout.toggle_status_bar")} !== null && ${row("layout.toggle_sidebar")} === null`);
    await moth.evaluate(`{ const i = document.querySelector("input[type=search]"); i.value = ""; i.dispatchEvent(new Event("input", { bubbles: true })); }`);
    await holds("all back", `document.querySelectorAll("[data-action]").length > 35`);
  });
  await test("moves through the list with the arrow keys", async () => {
    await moth.evaluate(`${row("view.home")}.focus()`);
    await press("ArrowDown");
    await holds("next row", `document.activeElement.dataset.action === "view.settings"`);
    await press("End");
    await holds("last row", `document.activeElement.dataset.action === "app.quit"`);
    await moth.shot("keybinds-list");
  });
  await test("records a shortcut that works at once", async () => {
    await edit("layout.toggle_sidebar");
    await press("Enter");
    await holds("listening", `document.activeElement.textContent === "Listening…"`);
    await press("F9");
    await saved('"layout.toggle_sidebar" = ["Ctrl+B", "F9"]');
    // The file is written just before the window hears back.
    await holds("shown in the editor", `document.querySelector("dialog ul").textContent.includes("F9")`);
    await press("Escape");
    await closed();
    await holds("focus back on the row", `document.activeElement.dataset.action === "layout.toggle_sidebar"`);
    await press("F9");
    await holds("sidebar hidden", `!document.querySelector("nav")`);
    await press("Ctrl+B");
    await holds("old shortcut still works", `document.querySelector("nav") !== null`);
  });
  await test("Escape cancels recording without closing the editor", async () => {
    await edit("app.quit");
    await press("Enter");
    await holds("listening", `document.activeElement.textContent === "Listening…"`);
    await press("Escape");
    await holds("stopped, still open", `document.activeElement.textContent === "Add shortcut"`);
    assert.ok(!readConfig("keybinds.toml").includes('"app.quit" = ["'));
    await press("Escape");
    await closed();
  });
  await test("a shortcut being recorded does not run", async () => {
    await edit("app.quit");
    await press("Enter");
    await holds("listening", `document.activeElement.textContent === "Listening…"`);
    await press("Ctrl+1");
    await holds("explains the conflict", `document.querySelector(".conflict")?.textContent.includes("already runs Open Home")`);
    await holds("still in Keybinds", `document.querySelector("main h1").textContent === "Keybinds"`);
    await moth.shot("keybind-conflict");
  });
  await test("moves a shortcut from one action to another", async () => {
    await moth.evaluate(`[...document.querySelectorAll("dialog button")].find((b) => b.textContent === "Use it here instead").focus()`);
    await press("Enter");
    await saved('"app.quit" = ["Ctrl+Q", "Ctrl+1"]');
    assert.match(readConfig("keybinds.toml"), /"view\.home" = \[\]/);
    await holds("no conflicts left", `!document.querySelector('[aria-label="Conflicts"]')`);
  });
  await test("removes a shortcut and resets one action", async () => {
    await moth.click('dialog button[aria-label="Remove Ctrl+1"]');
    await until("quit back to default, so not listed", () => !readConfig("keybinds.toml").includes('"app.quit" = ["'));
    await holds("focus kept in the editor", `document.activeElement.textContent === "Add shortcut"`);
    await holds("no reset offered", `!${buttons}.includes("Reset to default")`);
    await press("Escape");
    await closed();
    await edit("view.home");
    await moth.evaluate(`[...document.querySelectorAll("dialog button")].find((b) => b.textContent === "Reset to default").focus()`);
    await press("Enter");
    await until("home reset", () => !readConfig("keybinds.toml").includes('"view.home" ='));
    await holds("shown in the editor", `!${buttons}.includes("Reset to default")`);
    await press("Escape");
    await closed();
    await press("Ctrl+1");
    await view("Home");
  });
  await test("resets everything after a second press, keeping the file's comments", async () => {
    await press("Ctrl+3");
    await view("Keybinds");
    const reset = `[...document.querySelectorAll(".tools button")].at(-1)`;
    await moth.evaluate(`${reset}.focus()`);
    await press("Enter");
    await holds("asks first", `${reset}.textContent.includes("Press again to reset 1")`);
    await press("Enter");
    await until("all reset", () => !readConfig("keybinds.toml").includes('"layout.toggle_sidebar" = ["Ctrl+B", "F9"]\n'));
    assert.match(readConfig("keybinds.toml"), /^# MOTH keybinds/);
    await holds("nothing left to reset", `${reset}.disabled`);
  });
  await test("a dialog closes even when its shortcut was removed", async () => {
    writeFileSync(configFile("keybinds.toml"), '[bindings]\n"dialog.close" = []\n"palette.close" = []\n');
    await press("Ctrl+Shift+R");
    await holds("shortcut gone", `${row("dialog.close")}.textContent.includes("none")`);
    await edit("app.quit");
    await press("Escape");
    await closed();
  });
  await test("logs no errors", async () => assert.deepEqual(moth.errors, []));
  await quit(moth);
});
