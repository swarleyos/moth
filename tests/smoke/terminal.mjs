// The integrated terminal, with real shells.
//   --clipboard also tests copy and paste. It is off by default because it uses
//   the real clipboard. Text on it is put back afterwards.
import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { mkdirSync, writeFileSync } from "node:fs";
import { join } from "node:path";

import { configFile, home, launch, main, options, quit, readConfig, test, until } from "./harness.mjs";

const SCREEN = `[...document.querySelectorAll(".screen:not([hidden]) .xterm-rows > div")]
  .map((row) => row.textContent.replaceAll("\\u00a0", " ").trimEnd()).join("\\n")`;
const FOCUSED = `document.activeElement.matches(".screen:not([hidden]) textarea")`;
const PANEL = `document.querySelector("[data-region=terminal]") !== null`;
const settings = (shell, open = false) =>
  writeFileSync(configFile("settings.toml"), `[general]\nopen_terminal = ${open}\n\n[terminal]\nshell = ${JSON.stringify(shell)}\n`);
const powershell = (script) =>
  execFileSync("powershell.exe", ["-NoProfile", "-Command", script], { encoding: "utf8" }).trim();
/** How many pings to this address are running. Each test uses its own address. */
const pings = (address) =>
  Number(powershell(`@(Get-CimInstance Win32_Process -Filter "Name='ping.exe'" | Where-Object CommandLine -like '*${address}*').Count`));

await main(async () => {
  mkdirSync(join(home, "config"));
  settings("cmd.exe");
  writeFileSync(configFile("layout.toml"), "[panels.terminal]\nvisible = false\nsize = 280\n");
  let moth = await launch();
  const { press, type, view, holds } = moth;
  const shows = (text) => holds(`${JSON.stringify(text)} on screen`, `("\\n" + ${SCREEN}).includes(${JSON.stringify(text)})`);
  const run = async (command) => {
    await type(command);
    await press("Enter");
  };
  const sessions = (count) =>
    holds(`${count} terminals`, `document.querySelectorAll(".screen").length === ${count}`);
  const ready = () => holds("prompt", `${FOCUSED} && /^[A-Z]:\\\\.*>$/m.test(${SCREEN})`);

  await test("does not load the terminal until it is used", async () => {
    await view("Home");
    assert.ok(!moth.requests.some((url) => url.includes("xterm")), "xterm.js was loaded at startup");
  });
  await test("opens with a shortcut and runs a real shell", async () => {
    await press("Ctrl+`");
    await ready();
    await run("set /a 1200+34");
    await shows("1234");
    await moth.shot("terminal");
  });
  await test("accepts single key presses and other alphabets", async () => {
    for (const key of ["E", "C", "H", "O", "Space", "O", "K", "4", "2"]) await press(key);
    await press("Enter");
    await shows("\nok42");
    await run("echo żółw_ñandú");
    await shows("\nżółw_ñandú");
  });
  await test("gives the shell its keys and keeps MOTH's", async () => {
    await press("Ctrl+B");
    await press("Escape");
    await press("Ctrl+2");
    await holds("nothing in MOTH changed", `document.querySelector("nav") !== null && document.querySelector("main h1").textContent === "Home" && ${FOCUSED}`);
    await press("Ctrl+Shift+P");
    await holds("palette", `document.querySelector("dialog") !== null`);
    await press("Escape");
    await holds("focus back in the terminal", FOCUSED);
    // Those keys reached the shell, so clear what they left on its line.
    await press("Ctrl+C");
    await holds("clean prompt", `/^[A-Z]:[^>]*>$/.test((${SCREEN}).trimEnd().split("\\n").at(-1))`);
  });
  await test("Ctrl+C interrupts a program", async () => {
    await run("ping -t 127.0.0.71");
    await shows("127.0.0.71: bytes");
    await press("Ctrl+C");
    await until("ping to end", () => pings("127.0.0.71") === 0);
    await run("set /a 2000+345");
    await shows("2345");
  });
  await test("programs see the terminal's real size, also after moving the panel", async () => {
    const matches = async () => {
      await run("cls & mode con");
      await holds("same width", `(() => {
        const columns = Number(/Columns:\\s+(\\d+)/.exec(${SCREEN})?.[1]);
        const lines = Number(/Lines:\\s+(\\d+)/.exec(${SCREEN})?.[1]);
        const cell = document.querySelector(".screen:not([hidden]) .xterm-screen").offsetWidth / columns;
        return lines === document.querySelectorAll(".screen:not([hidden]) .xterm-rows > div").length && cell > 5 && cell < 12; })()`);
      return Number(/Columns:\s+(\d+)/.exec(await moth.evaluate(SCREEN))[1]);
    };
    const bottom = await matches();
    await press("Ctrl+Shift+ArrowUp");
    await until("height saved", () => /\[panels\.terminal\][^[]*size = 300/.test(readConfig("layout.toml")));
    assert.equal(await matches(), bottom);
    await press("Ctrl+Shift+P");
    await type("move terminal");
    await press("Enter");
    await holds("panel at the side, focused", `document.querySelector(".panel.left [data-region=terminal]") !== null && ${FOCUSED}`);
    assert.ok((await matches()) < bottom);
    await moth.shot("terminal-left");
    await until("side saved", () => /\[panels\.terminal\][^[]*position = "left"/.test(readConfig("layout.toml")));
    await press("Ctrl+Shift+P");
    await type("setting terminal panel position");
    await press("Enter");
    await holds("setting focused", `document.activeElement.id === "terminal-position"`);
    await moth.evaluate(`{ const s = document.activeElement; s.value = "bottom"; s.dispatchEvent(new Event("change", { bubbles: true })); }`);
    await holds("back at the bottom", `document.querySelector(".panel.bottom [data-region=terminal]") !== null`);
  });
  await test("keeps running while hidden", async () => {
    await press("Ctrl+`");
    await ready();
    await run("cls & ping -n 3 127.0.0.1 >nul & echo finished-%OS%");
    await press("Ctrl+`");
    await holds("hidden, focus elsewhere", `!(${PANEL}) && document.activeElement !== document.body`);
    await until("time to pass", () => pings("127.0.0.1") === 0);
    await press("Ctrl+`");
    await shows("\nfinished-Windows_NT");
    await holds("focus", FOCUSED);
  });
  await test("runs several terminals side by side", async () => {
    await run("cls & echo first-%OS%");
    await press("Ctrl+Shift+T");
    await sessions(2);
    await ready();
    await run("echo second-%OS%");
    await shows("\nsecond-Windows_NT");
    assert.ok(!(await moth.evaluate(SCREEN)).includes("first-"));
    await press("Ctrl+Tab");
    await shows("\nfirst-Windows_NT");
    await holds("focus and count", `${FOCUSED} && document.querySelector("footer .terminals").textContent === "terminals 2"`);
    await moth.click("[data-region=terminal] li:nth-child(2) .name");
    await shows("\nsecond-Windows_NT");
    await holds("focus after a click", FOCUSED);
  });
  await test("survives a flood of output and stays responsive", async () => {
    const started = Date.now();
    await run("cls & (for /L %i in (1,1,20000) do @echo line %i of many, padded so that each one is long) & echo flood-%OS%");
    await shows("of many");
    let slowest = 0;
    while (!(await moth.evaluate(`("\\n" + ${SCREEN}).includes("\\nflood-Windows_NT")`))) {
      const asked = Date.now();
      await moth.evaluate("new Promise((done) => requestAnimationFrame(() => done()))");
      slowest = Math.max(slowest, Date.now() - asked);
      assert.ok(Date.now() - started < 60_000, "the flood never finished");
    }
    console.log(`      20,000 lines in ${Date.now() - started} ms; slowest frame ${slowest} ms`);
    assert.ok(slowest < 500, `the window froze for ${slowest} ms`);
    await shows("line 20000 of many");
  });
  await test("scrolls back, returns and clears", async () => {
    await press("Ctrl+Shift+Home");
    await holds("scrolled up", `!(${SCREEN}).includes("flood-Windows_NT")`);
    await press("Ctrl+Shift+End");
    await shows("flood-Windows_NT");
    await press("Ctrl+Shift+K");
    await holds("cleared", `!(${SCREEN}).includes("of many")`);
  });
  await test("closing a terminal ends the programs in it", async () => {
    await run("ping -t 127.0.0.72");
    await until("ping to start", () => pings("127.0.0.72") === 1);
    await press("Ctrl+Shift+W");
    await sessions(1);
    await until("ping to end", () => pings("127.0.0.72") === 0);
    await holds("other terminal focused", FOCUSED);
  });
  await test("restarts after a failed exit, and closes after a clean one", async () => {
    await run("exit 3");
    await shows("The shell ended with code 3.");
    await press("Enter");
    await run("cls & echo again-%OS%");
    await shows("\nagain-Windows_NT");
    await run("exit 0");
    await holds("panel gone, focus kept", `!(${PANEL}) && document.activeElement !== document.body`);
  });
  await test("explains a shell that cannot be found, then uses the corrected one", async () => {
    settings("no-such-shell");
    await press("Ctrl+Shift+R");
    await holds("reloaded", `document.querySelector(".notice")?.textContent === "Configuration reloaded"`);
    await press("Ctrl+`");
    await shows('"no-such-shell" was not found');
    settings("cmd.exe");
    await press("Enter");
    await run("set /a 3000+456");
    await shows("3456");
  });
  await test("follows the theme and font size at once", async () => {
    const width = `document.querySelector(".xterm-rows > div").getBoundingClientRect().height`;
    const before = await moth.evaluate(width);
    await press("Ctrl+Shift+P");
    await type("theme paper");
    await press("Enter");
    await holds("light terminal", `getComputedStyle(document.querySelector(".xterm-scrollable-element")).backgroundColor === "rgb(246, 244, 238)" && getComputedStyle(document.querySelector(".xterm-viewport")).backgroundColor === "rgba(0, 0, 0, 0)"`);
    await moth.evaluate(`window.__TAURI_INTERNALS__.invoke("config_set", { file: "settings", key: "terminal.font_size", value: 20 })`);
    await press("Ctrl+Shift+R");
    await holds("larger rows", `${width} > ${before}`);
    await moth.shot("terminal-paper");
  });
  await test("leaves the terminal without closing it, and F6 comes back", async () => {
    await press("Ctrl+Shift+F6");
    await holds("focus outside", `!document.activeElement.closest("[data-region=terminal]") && ${PANEL}`);
    for (let i = 0; i < 3 && !(await moth.evaluate(FOCUSED)); i++) await press("F6");
    await holds("focus in the terminal", FOCUSED);
  });
  await test("copies the selection and pastes, with a stand-in for the system clipboard", async () => {
    // Answers the two clipboard commands in the page, so the real one is not touched.
    await moth.evaluate(`{
      window.realFetch = window.fetch;
      window.standIn = "";
      window.fetch = (url, request) => {
        const command = /clipboard_(read|write)$/.exec(String(url))?.[1];
        if (!command) return window.realFetch(url, request);
        const body = request.body;
        if (command === "write") window.standIn = JSON.parse(typeof body === "string" ? body : new TextDecoder().decode(body)).text;
        const answer = command === "read" ? window.standIn : null;
        return Promise.resolve(new Response(JSON.stringify(answer), {
          headers: { "Content-Type": "application/json", "Tauri-Response": "ok" },
        }));
      };
    }`);
    try {
      await run("cls & echo pick%OS%");
      await shows("\npickWindows_NT");
      const at = await moth.evaluate(`(() => {
        const row = [...document.querySelectorAll(".screen:not([hidden]) .xterm-rows > div")].find((d) => d.textContent.startsWith("pickWindows_NT"));
        const r = row.getBoundingClientRect();
        return { x: r.x + 20, y: r.y + r.height / 2 };
      })()`);
      for (const clickCount of [1, 2]) {
        for (const type of ["mousePressed", "mouseReleased"])
          await moth.send("Input.dispatchMouseEvent", { type, ...at, button: "left", clickCount });
      }
      await press("Ctrl+Shift+C");
      await holds("selection copied", `window.standIn === "pickWindows_NT"`);
      await moth.evaluate(`window.standIn = "echo pasted%OS%"`);
      await press("Ctrl+Shift+V");
      await shows("echo pasted%OS%");
      await press("Enter");
      await shows("\npastedWindows_NT");
    } finally {
      await moth.evaluate("window.fetch = window.realFetch");
    }
  });
  if (options.clipboard) {
    await test("copies and pastes", async () => {
      const formats = powershell("Add-Type -A System.Windows.Forms; [Windows.Forms.Clipboard]::GetDataObject().GetFormats() -join ','");
      assert.ok(!/Bitmap|FileDrop|HTML|Rich/i.test(formats), `the clipboard holds more than text (${formats}); copy some plain text first`);
      const before = await moth.evaluate(`window.__TAURI_INTERNALS__.invoke("clipboard_read")`);
      try {
        await run("cls & echo copy-%OS%");
        await shows("\ncopy-Windows_NT");
        const [x, y, width] = await moth.evaluate(`(() => { const r = [...document.querySelectorAll(".xterm-rows > div")].find((d) => d.textContent.startsWith("copy-Windows_NT")).getBoundingClientRect(); return [r.x + 3, r.y + r.height / 2, 1]; })()`);
        for (const count of [1, 2]) {
          for (const kind of ["mousePressed", "mouseReleased"])
            await moth.send("Input.dispatchMouseEvent", { type: kind, x: x + width, y, button: "left", clickCount: count });
        }
        await press("Ctrl+Shift+C");
        await holds("copied", `document.querySelector(".notice")?.textContent === "Copied"`);
        assert.match(await moth.evaluate(`window.__TAURI_INTERNALS__.invoke("clipboard_read")`), /copy/);
        await moth.evaluate(`window.__TAURI_INTERNALS__.invoke("clipboard_write", { text: "echo pasted-%OS%" })`);
        await press("Ctrl+Shift+V");
        await shows("echo pasted-%OS%");
        await press("Enter");
        await shows("\npasted-Windows_NT");
      } finally {
        if (before) await moth.evaluate(`window.__TAURI_INTERNALS__.invoke("clipboard_write", { text: ${JSON.stringify(before)} })`);
      }
    });
  }
  await test("makes no network requests and logs no errors", async () => {
    assert.deepEqual(moth.requests.filter((url) => !/^(https?:\/\/(tauri|ipc)\.localhost\/|ipc:|data:)/.test(url)), []);
    assert.deepEqual(moth.errors, []);
  });
  await test("reloading the page does not leave programs behind", async () => {
    await run("ping -t 127.0.0.73");
    await until("ping to start", () => pings("127.0.0.73") === 1);
    await moth.send("Page.reload");
    await until("ping to end", () => pings("127.0.0.73") === 0);
  });
  await test("quitting ends every program", async () => {
    await holds("a fresh terminal", `document.querySelector(".screen textarea") !== null && />$/m.test(${SCREEN})`);
    await moth.evaluate(`document.querySelector(".screen textarea").focus()`);
    await run("ping -t 127.0.0.74");
    await until("ping to start", () => pings("127.0.0.74") === 1);
    await press("Ctrl+Shift+F6");
    await quit(moth);
    await until("ping to end", () => pings("127.0.0.74") === 0);
  });
  await test("picks a shell by itself, and reopens the panel after a restart", async () => {
    settings("");
    moth = await launch();
    await moth.holds("PowerShell prompt", `/PS .*>/.test(${SCREEN})`);
    await moth.evaluate(`document.querySelector(".screen textarea").focus()`);
    await moth.type("1200+34");
    await moth.press("Enter");
    await moth.holds("answer", `(${SCREEN}).includes("\\n1234")`);
    await moth.shot("terminal-powershell");
    await moth.press("Ctrl+Shift+F6");
    await quit(moth);
  });
  await test("opens on start even if it was closed, unless that is turned off", async () => {
    const closed = () => writeFileSync(configFile("layout.toml"), "[panels.terminal]\nvisible = false\n");
    closed();
    settings("cmd.exe", true);
    moth = await launch();
    await moth.holds("open", PANEL);
    await quit(moth);
    closed();
    settings("cmd.exe", false);
    moth = await launch();
    await moth.view("Home");
    assert.equal(await moth.evaluate(PANEL), false);
    await quit(moth);
  });
});
