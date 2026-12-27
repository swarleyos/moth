// What the addon tests share: making, installing and using addons.
import { execFileSync } from "node:child_process";
import { mkdirSync, writeFileSync } from "node:fs";
import { join } from "node:path";

import { home, sleep } from "./harness.mjs";

export const powershell = (script) =>
  execFileSync("powershell.exe", ["-NoProfile", "-Command", script], { encoding: "utf8" }).trim();
/** This MOTH's addon processes, as { id, memory in MB }. */
export const processes = (moth) =>
  JSON.parse(
    powershell(
      `ConvertTo-Json -Compress @(Get-CimInstance Win32_Process -Filter 'ParentProcessId=${moth.child.pid}' | Where-Object CommandLine -like '*--addon-host*' | Select-Object @{n='id';e={$_.ProcessId}}, @{n='memory';e={[math]::Round($_.WorkingSetSize/1MB,1)}})`,
    ) || "[]",
  );
/** Writes an addon's folder and returns its path. */
export function source(id, code, changes = {}) {
  const folder = join(home, "source", id);
  mkdirSync(folder, { recursive: true });
  const manifest = {
    id, name: id, version: "1.0.0", author: "Test", description: "A test", api_version: "1", entry: "main.js",
    tabs: [{ id: "main", title: `${id} tab` }], commands: [{ id: "go", title: "Go" }], ...changes,
  };
  writeFileSync(join(folder, "addon.json"), JSON.stringify(manifest));
  writeFileSync(join(folder, "main.js"), code);
  return folder;
}

/** `moth` returns the copy of MOTH that runs now, because tests restart it. */
export function addonTools(moth) {
  const text = (words) => moth().holds(`"${words}" in the view`, `document.querySelector("main").innerText.includes(${JSON.stringify(words)})`);
  const notice = (words) => moth().holds(`notice "${words}"`, `document.querySelector(".notice")?.textContent.includes(${JSON.stringify(words)}) ?? false`);
  const button = (label) => `[...document.querySelectorAll("dialog button, main button")].find((b) => b.textContent.trim().startsWith(${JSON.stringify(label)}))`;
  const activate = async (label) => {
    await moth().holds(`button ${label}`, `${button(label)} !== undefined`);
    await moth().evaluate(`${button(label)}.focus()`);
    await moth().press("Enter");
  };
  const palette = async (title) => {
    await moth().press("Ctrl+Shift+P");
    await moth().holds("palette", `document.querySelector("dialog input") !== null`);
    await moth().type(title);
    await moth().holds(`"${title}" found`, `document.querySelector("dialog")?.innerText.includes(${JSON.stringify(title)}) ?? false`);
    await moth().press("Enter");
    await moth().holds("palette closed", `document.querySelector("dialog") === null`);
  };
  const enterPath = async (path) => {
    await moth().press("Ctrl+4");
    await moth().view("Addons");
    await moth().evaluate(`{ const i = document.getElementById("addon-path"); i.focus(); i.select(); }`);
    await moth().type(path);
    await moth().press("Enter");
  };
  const dialog = () => moth().holds("addon dialog", `document.querySelector("dialog h1") !== null`);
  const install = async (path) => {
    await enterPath(path);
    await dialog();
    await activate("Turn on");
    await moth().holds("on", `${button("Turn off")} !== undefined`);
    await moth().press("Escape");
    await moth().holds("dialog closed", `document.querySelector("dialog") === null`);
  };
  const openAddon = async (id) => {
    await moth().press("Ctrl+4");
    await moth().view("Addons");
    await moth().holds("row", `document.querySelector('[data-addon="${id}"]') !== null`);
    await moth().evaluate(`document.querySelector('[data-addon="${id}"]').focus()`);
    await moth().press("Enter");
    await dialog();
  };
  /** Changes one permission in the addon's dialog. */
  const permit = async (id, permission, allowed) => {
    await openAddon(id);
    const box = `[...document.querySelectorAll("dialog label")].find((l) => l.textContent.trim().endsWith("${permission}")).querySelector("input")`;
    if ((await moth().evaluate(`${box}.checked`)) !== allowed) {
      await moth().evaluate(`${box}.focus()`);
      await moth().press("Space");
      await sleep(150);
    }
    await moth().press("Escape");
    await moth().holds("dialog closed", `document.querySelector("dialog") === null`);
  };
  return { text, notice, button, activate, palette, enterPath, dialog, install, openAddon, permit };
}
