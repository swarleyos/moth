import { Channel } from "@tauri-apps/api/core";
import type { FitAddon } from "@xterm/addon-fit";
import type { ITerminalOptions, Terminal } from "@xterm/xterm";

import { keyboard } from "../keybinds/keyboard.svelte";
import { app } from "../stores/app.svelte";
import { backend } from "../stores/backend";
import { shortTitle, terminalColors, terminalFont } from "./look";
import { createQueue } from "./queue";

/** Output shown before telling the backend. Far below its limit, so it never waits on this. */
const ACKNOWLEDGE_BYTES = 64 * 1024;

const dim = (text: string) => `\x1b[2m${text}\x1b[0m`;

/** Loaded when the first terminal opens, so MOTH starts without it. */
const loadXterm = () =>
  Promise.all([import("@xterm/xterm"), import("@xterm/addon-fit"), import("@xterm/xterm/css/xterm.css")]);

/** Options that follow the user's settings and theme while the terminal is open. */
export function terminalOptions(): ITerminalOptions {
  const { settings } = app.config;
  return {
    fontFamily: terminalFont(app.theme, settings),
    fontSize: settings.terminal.font_size,
    scrollback: settings.terminal.scrollback,
    theme: terminalColors(app.theme),
  };
}

/** One terminal: a display that outlives its panel, and the shell behind it. */
export class Session {
  title = $state("terminal");
  state = $state<"starting" | "running" | "ended">("starting");

  /** Holds the display. It moves with the panel, so nothing is lost when that closes. */
  readonly #host = document.createElement("div");
  #terminal: Terminal | null = null;
  #fit: FitAddon | null = null;
  #opened = false;
  #closed = false;
  #id: number | null = null;
  #unacknowledged = 0;

  readonly #input = createQueue<string>(
    (data) => backend.terminalWrite(this.#id!, data),
    (waiting, next) => waiting + next,
  );
  readonly #size = createQueue<{ cols: number; rows: number }>(
    ({ cols, rows }) => backend.terminalResize(this.#id!, cols, rows),
    (_, next) => next,
  );

  constructor(
    readonly key: number,
    readonly onFinished: (session: Session) => void,
  ) {
    this.#host.className = "terminal-host";
    void this.#load();
  }

  /** Shows the terminal in `node` for as long as that is on screen. */
  attach = (node: HTMLElement) => {
    node.append(this.#host);
    // Also runs when the node goes from hidden to shown.
    const observer = new ResizeObserver(() => this.#show());
    observer.observe(node);
    return () => {
      observer.disconnect();
      this.#host.remove();
    };
  };

  focus = () => this.#terminal?.focus();
  selection = () => this.#terminal?.getSelection() ?? "";
  paste = (text: string) => this.#terminal?.paste(text);
  clear = () => this.#terminal?.clear();
  scrollPages = (pages: number) => this.#terminal?.scrollPages(pages);
  scrollTo = (end: "top" | "bottom") =>
    end === "top" ? this.#terminal?.scrollToTop() : this.#terminal?.scrollToBottom();

  setOptions(options: ITerminalOptions) {
    if (!this.#terminal) return;
    Object.assign(this.#terminal.options, options);
    this.#show();
  }

  close() {
    this.#closed = true;
    this.#disconnect();
    this.#terminal?.dispose();
    this.#host.remove();
  }

  async #load() {
    const [{ Terminal }, { FitAddon }] = await loadXterm();
    if (this.#closed) return;
    const build = app.windowsBuild;
    const terminal = new Terminal({
      ...terminalOptions(),
      cursorBlink: true,
      // Programs choose colours without knowing the theme. Keep them readable.
      minimumContrastRatio: 4.5,
      ...(build === null ? {} : { windowsPty: { backend: "conpty", buildNumber: build } }),
      // Following a link would leave MOTH, so it is only copied.
      linkHandler: { activate: (_event, address) => void app.copy(address, "Link copied") },
    });
    this.#terminal = terminal;
    this.#fit = new FitAddon();
    terminal.loadAddon(this.#fit);
    terminal.onData((data) => this.#receiveInput(data));
    terminal.onResize((size) => this.#size.push(size));
    terminal.onTitleChange((title) => (this.title = shortTitle(title) || this.title));
    // MOTH's shortcuts pass through to the window. Everything else is the shell's.
    terminal.attachCustomKeyEventHandler(
      (event) => event.isTrusted && (event.type !== "keydown" || !keyboard.claims(event)),
    );
    this.#show();
  }

  /** Fits the terminal to its panel, and starts the shell once its size is known. */
  #show() {
    if (!this.#terminal || !this.#host.isConnected || this.#host.clientWidth === 0) return;
    if (!this.#opened) {
      this.#opened = true;
      this.#terminal.open(this.#host);
      // A shortcut that moves focus away takes its key release with it. xterm.js
      // would then wait for one, and drop text from emoji panels and dictation.
      const field = this.#terminal.textarea;
      field?.addEventListener("blur", () => field.dispatchEvent(new KeyboardEvent("keyup")));
      this.#fit!.fit();
      void this.#start();
      // The panel took focus while this was loading.
      if (document.activeElement?.matches("[data-region=terminal]")) this.focus();
      return;
    }
    this.#fit!.fit();
  }

  async #start() {
    const terminal = this.#terminal!;
    this.state = "starting";
    const output = new Channel<ArrayBuffer | number>();
    let open = true;
    output.onmessage = (message) => {
      if (!open || this.#closed) return;
      if (typeof message === "number") {
        open = false;
        this.#finish(message);
        return;
      }
      const bytes = new Uint8Array(message);
      terminal.write(bytes, () => this.#shown(bytes.length));
    };
    try {
      const { id, shell } = await backend.terminalOpen(terminal.cols, terminal.rows, output);
      if (this.#closed) {
        void backend.terminalClose(id);
        return;
      }
      this.#id = id;
      // A quick command can end before this reply arrives.
      if (!open) return;
      if (this.title === "terminal") this.title = shell;
      this.state = "running";
      this.#input.setReady(true);
      this.#size.push({ cols: terminal.cols, rows: terminal.rows });
      this.#size.setReady(true);
    } catch (error) {
      this.#end(String(error));
    }
  }

  #receiveInput(data: string) {
    if (this.state !== "ended") this.#input.push(data);
    else if (data === "\r") {
      this.#terminal!.write("\r\n");
      void this.#start();
    }
  }

  #shown(bytes: number) {
    this.#unacknowledged += bytes;
    if (this.#unacknowledged < ACKNOWLEDGE_BYTES || this.#id === null) return;
    void backend.terminalAcknowledge(this.#id, this.#unacknowledged);
    this.#unacknowledged = 0;
  }

  #finish(code: number) {
    if (code === 0) this.onFinished(this);
    else this.#end(`The shell ended with code ${code}.`);
  }

  #end(reason: string) {
    this.#disconnect();
    this.state = "ended";
    this.#terminal!.write(`\r\n${reason}\r\n${dim("Press Enter to start a new one.")}\r\n`);
  }

  #disconnect() {
    this.#input.setReady(false);
    this.#input.clear();
    this.#size.setReady(false);
    this.#unacknowledged = 0;
    if (this.#id !== null) void backend.terminalClose(this.#id);
    this.#id = null;
  }
}
