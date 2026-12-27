// The Launcher addon, with the programs that are really installed.
// It opens one only with --input, because that puts a window on the screen.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { join } from "node:path";

import { addonTools, powershell } from "./addon-tools.mjs";
import { home, launch, main, options, quit, sleep, test, until } from "./harness.mjs";
import { OFFICIAL_ADDONS } from "./official-addons.mjs";

const stored = () => JSON.parse(readFileSync(join(home, "addon-data", "launcher.json"), "utf8"));
const PROGRAM = "Character Map";
const copies = () => JSON.parse(powershell("ConvertTo-Json -Compress @(Get-Process charmap -ErrorAction SilentlyContinue | ForEach-Object Id)") || "[]");
/**
 * Minimizes MOTH, presses Ctrl+Alt+Enter for real, and says where MOTH is then.
 * Presses nothing, and says "free", if no program has registered the shortcut.
 */
const front = (pid) =>
  powershell(`Add-Type -Name F -Namespace M -MemberDefinition '
    [DllImport("user32.dll")] public static extern bool RegisterHotKey(System.IntPtr w, int id, uint mods, uint key);
    [DllImport("user32.dll")] public static extern bool UnregisterHotKey(System.IntPtr w, int id);
    [DllImport("user32.dll")] public static extern bool ShowWindow(System.IntPtr w, int c);
    [DllImport("user32.dll")] public static extern bool IsIconic(System.IntPtr w);
    [DllImport("user32.dll")] public static extern System.IntPtr GetForegroundWindow();
    [DllImport("user32.dll")] public static extern void keybd_event(byte key, byte scan, uint flags, System.UIntPtr extra);
    [DllImport("user32.dll")] public static extern bool GetLastInputInfo(uint[] i);
    public static double Idle() { var i = new uint[] { 8, 0 }; GetLastInputInfo(i); return ((uint)System.Environment.TickCount - i[1]) / 1000.0; }';
    if ([M.F]::RegisterHotKey(0, 1, 3, 13)) { [void][M.F]::UnregisterHotKey(0, 1); 'free'; exit };
    $end = (Get-Date).AddSeconds(40); while ([M.F]::Idle() -lt 3) { if ((Get-Date) -gt $end) { 'someone is using the computer'; exit }; Start-Sleep -Milliseconds 200 };
    $w = (Get-Process -Id ${pid}).MainWindowHandle; [void][M.F]::ShowWindow($w, 6); Start-Sleep -Milliseconds 600;
    if ([M.F]::GetForegroundWindow() -eq $w) { 'could not be minimized'; exit };
    foreach ($k in 17, 18, 13) { [M.F]::keybd_event($k, 0, 0, [UIntPtr]::Zero) }; foreach ($k in 13, 18, 17) { [M.F]::keybd_event($k, 0, 2, [UIntPtr]::Zero) };
    Start-Sleep -Milliseconds 1200;
    if ([M.F]::IsIconic($w)) { 'still minimized' } elseif ([M.F]::GetForegroundWindow() -eq $w) { 'in front' } else { 'behind' }`);

await main(async () => {
  let moth = await launch();
  const { text, palette, install, permit } = addonTools(() => moth);
  const names = () => moth.evaluate(`[...document.querySelectorAll("main [data-item] span:first-child")].map((s) => s.textContent)`);
  const first = (name) => until(`${name} first`, async () => (await names())[0] === name);
  const searching = () => moth.holds("focus in the search", `document.activeElement.dataset.context === "search"`);
  const clear = async () => {
    await moth.evaluate(`document.querySelector("main [data-context=search]").select()`);
    await moth.press("Delete");
  };
  const inMenu = async (presses) => {
    await moth.press("M");
    await moth.holds("menu", `document.querySelector("dialog") !== null`);
    for (let i = 0; i < presses; i++) await moth.press("ArrowDown");
    await moth.press("Enter");
    await moth.holds("menu closed", `document.querySelector("dialog") === null`);
  };

  await test("shows no programs until that is allowed", async () => {
    await install(join(OFFICIAL_ADDONS, "launcher"));
    await palette("Launcher: Open a program");
    await text(`the user has not allowed "programs.open"`);
    assert.deepEqual(await names(), []);
    await permit("launcher", "programs.open", true);
    await palette("Launcher: Open a program");
    await until("programs", async () => (await names()).length > 10);
    const all = await names();
    assert.ok(all.includes(PROGRAM), `${PROGRAM} is not in the list`);
    await moth.shot("launcher");
  });
  await test("starts in the search, and finds programs while typing", async () => {
    await searching();
    for (const letter of "charac") await moth.type(letter);
    await first(PROGRAM);
    assert.equal(await moth.evaluate(`document.activeElement.value`), "charac");
    await moth.shot("launcher-search");
    await clear();
    await moth.type("cm");
    await until("found by its first letters", async () => (await names()).includes(PROGRAM));
    await clear();
    await moth.type("no such program");
    await text(`No program matches "no such program"`);
    await clear();
    await until("all again", async () => (await names()).length > 10);
  });
  await test("fast typing never loses a letter", async () => {
    const words = "abcdefghijklmnopqrstuvwxyz".repeat(2);
    await Promise.all([...words].map((letter) => moth.type(letter)));
    await text(`No program matches "${words}"`);
    await sleep(300);
    assert.equal(await moth.evaluate(`document.activeElement.value`), words);
    await clear();
    await until("all again", async () => (await names()).length > 10);
  });
  await test("moves to the results by keyboard, and pins from the menu", async () => {
    await moth.type("character m");
    await first(PROGRAM);
    await moth.press("ArrowDown");
    await moth.holds("first result focused", `document.activeElement.innerText.startsWith("${PROGRAM}")`);
    await inMenu(0);
    await moth.holds("pinned", `document.querySelector("main [data-item]").innerText.includes("pinned")`);
    await palette("Launcher: Open a program");
    await searching();
    await moth.holds("an empty search", `document.activeElement.value === ""`);
    await first(PROGRAM);
    assert.equal(stored().pinned.length, 1);
  });
  await test("an addon cannot open what is not in the list", async () => {
    const act = (id) => moth.evaluate(`window.__TAURI_INTERNALS__.invoke("addon_act", { id: "launcher", tab: "main", action: "open", value: ${JSON.stringify(id)} })`);
    const before = copies();
    await act("C:\\Windows\\System32\\charmap.exe");
    await text("did not open: this program is no longer installed");
    await sleep(500);
    assert.deepEqual(copies(), before);
  });
  if (options.input) {
    await test("opens a program with Enter, and remembers it", async () => {
      const before = copies();
      await palette("Launcher: Open a program");
      await searching();
      await moth.type("character m");
      await first(PROGRAM);
      await moth.press("Enter");
      await text(`Opened ${PROGRAM}`);
      const started = await until("it runs", () => {
        const now = copies().filter((id) => !before.includes(id));
        return now.length > 0 && now;
      });
      for (const id of started) process.kill(id);
      assert.equal(started.length, 1);
      assert.equal(stored().recent.length, 1);
      assert.equal(await moth.evaluate(`document.querySelector("main [data-context=search]").value`), "");
    });
  }
  if (options.input) {
    await test("its shortcut brings MOTH forward from another program, ready to search", async () => {
      assert.equal(front(moth.child.pid), "free", "another program has the shortcut");
      await permit("launcher", "shortcuts.global", true);
      await moth.press("Ctrl+1");
      await moth.view("Home");
      await sleep(300);
      assert.equal(front(moth.child.pid), "in front");
      await searching();
    });
  }
  await test("keeps pinned programs after a restart", async () => {
    await quit(moth);
    moth = await launch();
    await palette("Launcher: Open a program");
    await first(PROGRAM);
    await searching();
  });
  await test("makes no network requests and logs no errors", async () => {
    assert.deepEqual(moth.requests.filter((url) => !/^(https?:\/\/(tauri|ipc)\.localhost\/|ipc:|data:)/.test(url)), []);
    assert.deepEqual(moth.errors, []);
  });
});
