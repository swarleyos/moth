// Runs the real MOTH executable and drives it with real key presses and mouse
// input. Windows only: it relies on WebView2's debugging port.
import assert from "node:assert/strict";
import { spawn } from "node:child_process";
import { existsSync, mkdirSync, mkdtempSync, readdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";
import { parseArgs } from "node:util";

const { values } = parseArgs({
  options: {
    clipboard: { type: "boolean", default: false },
    input: { type: "boolean", default: false },
    shots: { type: "string" },
    exe: { type: "string" },
  },
});
export const options = values;
const EXE = resolve(values.exe ?? "src-tauri/target/release/moth.exe");
const TIMEOUT_MS = 10_000;
/** The first start on a computer can take long. */
const START_MS = 30_000;
export const home = mkdtempSync(join(tmpdir(), "moth-smoke-"));
export const configFile = (name) => join(home, "config", name);
export const readConfig = (name) => readFileSync(configFile(name), "utf8");
export const sleep = (ms) => new Promise((done) => setTimeout(done, ms));

export async function until(description, check, timeout = TIMEOUT_MS) {
  const deadline = Date.now() + timeout;
  let last;
  let checks = 0;
  while (Date.now() < deadline) {
    checks += 1;
    try {
      last = await check();
      if (last) return last;
    } catch (error) {
      last = error;
    }
    await sleep(40);
  }
  throw new Error(`Timed out waiting for: ${description} (last: ${last}, checks: ${checks})`);
}

let running;

const loadsLogged = () => {
  const logs = join(home, "logs");
  if (!existsSync(logs)) return 0;
  const text = readdirSync(logs).map((name) => readFileSync(join(logs, name), "utf8")).join("");
  return text.split("configuration loaded").length - 1;
};

/**
 * Starts MOTH. On a new home, the terminal is kept closed, because most tests are
 * not about it. `untouched` starts as it would for a new user.
 */
export async function launch({ untouched = false } = {}) {
  if (!untouched && !existsSync(join(home, "config"))) {
    mkdirSync(join(home, "config"));
    writeFileSync(configFile("settings.toml"), "# MOTH settings.\n\n[general]\nopen_terminal = false\n");
    writeFileSync(configFile("layout.toml"), "# MOTH layout.\n\n[panels.terminal]\nvisible = false\n");
  }
  // Tests never use the project's real repository.
  const official = join(home, "official.json");
  if (!existsSync(official)) writeFileSync(official, JSON.stringify({ address: "", keys: [] }));
  const portFile = join(home, "webview", "EBWebView", "DevToolsActivePort");
  rmSync(portFile, { force: true });
  const loadsBefore = loadsLogged();
  const child = spawn(EXE, [], {
    env: {
      ...process.env,
      MOTH_HOME: home,
      WEBVIEW2_USER_DATA_FOLDER: join(home, "webview"),
      // Any free port. WebView2 writes down which one it took. For an administrator,
      // it ignores this and needs the policy that is set in ci.yml.
      WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS: "--remote-debugging-port=0",
    },
    stdio: "ignore",
  });
  const exited = new Promise((done) => child.once("exit", done));
  running = child;
  // Connect only once MOTH says its interface has loaded, so that the debugger
  // cannot disturb the first page load and a slow start is really MOTH's own.
  await until("MOTH to log that its interface loaded", () => loadsLogged() > loadsBefore, START_MS);
  const page = await until("the MOTH page", async () => {
    const [port] = readFileSync(portFile, "utf8").split("\n");
    const pages = await (await fetch(`http://127.0.0.1:${port}/json`)).json();
    return pages.find((target) => target.type === "page" && target.url.includes("tauri.localhost"));
  });

  const socket = new WebSocket(page.webSocketDebuggerUrl);
  await new Promise((done, fail) => {
    socket.onopen = done;
    socket.onerror = fail;
  });
  const waiting = new Map();
  const requests = [];
  const errors = [];
  let id = 0;
  socket.onmessage = ({ data }) => {
    const message = JSON.parse(data);
    if (message.id) {
      const { done, fail } = waiting.get(message.id);
      waiting.delete(message.id);
      if (message.error) fail(new Error(message.error.message));
      else done(message.result);
    } else if (message.method === "Network.requestWillBeSent") requests.push(message.params.request.url);
    else if (message.method === "Runtime.exceptionThrown") errors.push(JSON.stringify(message.params.exceptionDetails));
    else if (message.method === "Log.entryAdded" && message.params.entry.level === "error")
      errors.push(message.params.entry.text);
  };
  const send = (method, params = {}) =>
    new Promise((done, fail) => {
      waiting.set(++id, { done, fail });
      socket.send(JSON.stringify({ id, method, params }));
    });
  // Several copies run at once, and only one window can really be in front.
  await send("Emulation.setFocusEmulationEnabled", { enabled: true });
  for (const domain of ["Runtime", "Network", "Log", "Page"]) await send(`${domain}.enable`);

  const evaluate = async (expression) => {
    const result = await send("Runtime.evaluate", { expression, awaitPromise: true, returnByValue: true });
    if (result.exceptionDetails) throw new Error(JSON.stringify(result.exceptionDetails));
    return result.result.value;
  };
  const MODIFIERS = { Alt: 1, Ctrl: 2, Meta: 4, Shift: 8 };
  const CODES = {
    Enter: 13, Escape: 27, Space: 32, End: 35, Home: 36, ArrowLeft: 37, ArrowUp: 38, ArrowRight: 39,
    ArrowDown: 40, PageUp: 33, PageDown: 34, Tab: 9, Delete: 46, F1: 112, F9: 120, F6: 117, F24: 135, "=": 187, "-": 189, "/": 191, "`": 192,
  };
  const press = async (chord) => {
    const parts = chord.split("+");
    const name = parts.pop();
    const modifiers = parts.reduce((sum, part) => sum | MODIFIERS[part], 0);
    const letter = /^[A-Z]$/.test(name);
    const digit = /^\d$/.test(name);
    const key = name === "Space" ? " " : letter && !parts.includes("Shift") ? name.toLowerCase() : name;
    const event = {
      modifiers,
      key,
      code: letter ? `Key${name}` : digit ? `Digit${name}` : name === "`" ? "Backquote" : name,
      windowsVirtualKeyCode: CODES[name] ?? name.charCodeAt(0),
    };
    const text = key.length === 1 && !(modifiers & 7) ? key : name === "Enter" ? "\r" : undefined;
    await send("Input.dispatchKeyEvent", { type: text ? "keyDown" : "rawKeyDown", text, ...event });
    await send("Input.dispatchKeyEvent", { type: "keyUp", ...event });
  };
  const mouse = (type, x, y) =>
    send("Input.dispatchMouseEvent", { type, x, y, button: "left", buttons: type === "mouseReleased" ? 0 : 1, clickCount: 1 });
  const centre = (selector) =>
    evaluate(`(() => { const e = document.querySelector(${JSON.stringify(selector)});
      e.scrollIntoView({ block: "nearest", inline: "nearest" });
      const r = e.getBoundingClientRect();
      return [r.x + r.width / 2, r.y + r.height / 2]; })()`);
  const click = async (selector) => {
    const [x, y] = await centre(selector);
    await mouse("mousePressed", x, y);
    await mouse("mouseReleased", x, y);
  };
  const type = (text) => send("Input.insertText", { text });
  const view = (title) =>
    until(`view ${title}`, () => evaluate(`document.querySelector("main h1")?.textContent === ${JSON.stringify(title)}`));
  const holds = (description, expression) =>
    until(description, () => evaluate(expression)).catch(async (error) => {
      const shown = await evaluate(`[...document.querySelectorAll("main [role=status], .notice")].map((e) => e.innerText.trim()).filter(Boolean).join(" | ")`);
      throw shown ? new Error(`${error.message}. The page says: ${shown}`) : error;
    });
  /** Opens every section on the page. */
  const unfold = () => evaluate(`document.querySelectorAll("main details").forEach((d) => (d.open = true))`);
  const shot = async (name) => {
    if (!values.shots) return;
    mkdirSync(values.shots, { recursive: true });
    const { data } = await send("Page.captureScreenshot", { format: "png" });
    writeFileSync(join(values.shots, `${name}.png`), Buffer.from(data, "base64"));
  };
  try {
    await until("the interface to appear", () => evaluate(`document.querySelector("main h1") !== null`));
  } catch (error) {
    const page = await evaluate("document.readyState + ' ' + location.href + ' ' + document.documentElement.outerHTML.slice(0, 300)");
    throw new Error(`${error.message}\npage: ${page}\nrequests: ${requests.join(", ")}\nerrors: ${errors.join(", ")}`);
  }
  // Requests made before the debugger connected.
  requests.push(...(await evaluate(`performance.getEntriesByType("resource").map((entry) => entry.name)`)));
  // WebView2 drops simulated input for a moment after a page loads. F24 is unbound.
  await evaluate(`addEventListener("keydown", () => (window.smokeInputReady = true), { once: true })`);
  await until("key presses to reach the page", async () => {
    await press("F24");
    return evaluate("window.smokeInputReady === true");
  });
  return { child, exited, requests, errors, send, evaluate, press, type, mouse, centre, click, view, holds, shot, unfold };
}

let failed = 0;
export async function test(name, body) {
  try {
    await body();
    console.log(`ok    ${name}`);
  } catch (error) {
    failed++;
    console.log(`FAIL  ${name}\n      ${error.message}`);
  }
}

export const quit = async (moth) => {
  // The reply can be lost because the process is ending.
  void moth.press("Ctrl+Q").catch(() => {});
  assert.equal(await Promise.race([moth.exited, sleep(TIMEOUT_MS).then(() => "still running")]), 0);
};

/** Runs a group of tests, then cleans up and sets the exit code. */
export async function main(body) {
  try {
    assert.ok(existsSync(EXE), `${EXE} does not exist. Run: npm run app:build`);
    await body();
  } catch (error) {
    failed++;
    console.log(`FAIL  ${error.stack}`);
  } finally {
    if (running?.exitCode === null) running.kill();
    // WebView2 helper processes hold files for a moment after MOTH exits.
    rmSync(home, { recursive: true, force: true, maxRetries: 20, retryDelay: 200 });
  }
  process.exitCode = failed ? 1 : 0;
}
