// The addon API, version 1. It runs inside the addon's own process, so it is a
// convenience and not a barrier: MOTH checks every request on its side.
// Documented in docs/addons.md.
(native, start) => {
  "use strict";
  const { parse, stringify } = JSON;
  const { moth_version, api_version, settings } = parse(start);
  const declared = { tab: new Set(parse(start).tabs), command: new Set(parse(start).commands) };

  let values = settings;
  const commands = new Map();
  const tabs = new Map();
  /** Open tabs, with what each one last sent. */
  const open = new Map();
  const timers = new Map();
  let nextTimer = 1;
  let audioEnded;
  let track = 0;
  const errors = [];

  const call = (method, args = {}) => {
    const { value, error } = parse(native("call", stringify({ method, args })));
    if (error) throw new Error(error);
    return value;
  };
  const show = (value) => (typeof value === "string" ? value : (stringify(value) ?? String(value)));
  const describe = (error) => {
    if (error?.stack) native("log", `${error}\n${error.stack}`);
    return String(error);
  };
  const register = (kind, map, id, handler) => {
    if (!declared[kind].has(id)) throw new Error(`addon.json does not list a ${kind} called "${id}"`);
    map.set(id, handler);
  };

  globalThis.console = Object.freeze({ log: (...items) => void native("log", items.map(show).join(" ")) });
  globalThis.moth = Object.freeze({
    version: moth_version,
    apiVersion: api_version,
    commands: Object.freeze({
      on: (id, run) => register("command", commands, id, run),
    }),
    tabs: Object.freeze({
      on: (id, { render, actions = {} }) => register("tab", tabs, id, { render, actions }),
      open: (id) => void call("tabs.open", { id }),
    }),
    ui: Object.freeze({
      heading: (text) => ({ type: "heading", text: String(text) }),
      text: (text, tone) => ({ type: "text", text: String(text), tone }),
      button: (label, action, { focus } = {}) => ({ type: "button", label, action, focus }),
      input: (label, value, action, { focus } = {}) => ({ type: "input", label, value: String(value), action, focus }),
      search: (label, value, action, enter) => ({ type: "search", label, value: String(value), action, enter }),
      slider: (label, value, { min = 0, max = 100, step = 1, detail, live }, action) =>
        ({ type: "slider", label, value, min, max, step, detail, action, live }),
      checkbox: (label, checked, action) => ({ type: "checkbox", label, checked, action }),
      choice: (label, value, options, action) => ({ type: "choice", label, value, options, action }),
      list: (label, items, action, menu) => ({ type: "list", label, items, action, menu }),
      columns: (side, main) => ({ type: "columns", side, main }),
    }),
    settings: Object.freeze({
      get: (key) => values[key],
      open: (key) => void call("settings.open", { key }),
    }),
    timers: Object.freeze({
      every(milliseconds, run) {
        const id = nextTimer++;
        call("timers.start", { id, milliseconds });
        timers.set(id, run);
        return id;
      },
      stop(id) {
        if (timers.delete(id)) call("timers.stop", { id });
      },
    }),
    storage: Object.freeze({
      get: (key) => call("storage.get", { key }) ?? undefined,
      set: (key, value) => void call("storage.set", { key, value }),
      remove: (key) => void call("storage.remove", { key }),
    }),
    clipboard: Object.freeze({
      read: () => call("clipboard.read"),
      write: (text) => void call("clipboard.write", { text }),
    }),
    files: Object.freeze({
      list: (folder, endings) => call("files.list", { folder, endings }),
    }),
    audio: Object.freeze({
      play(folder, path) {
        const { number, ...info } = call("audio.play", { folder, path });
        track = number;
        return info;
      },
      pause: () => void call("audio.pause"),
      resume: () => void call("audio.resume"),
      stop: () => void call("audio.stop"),
      seek: (seconds) => void call("audio.seek", { seconds }),
      setVolume: (volume) => void call("audio.volume", { volume }),
      status: () => call("audio.status"),
      onEnd: (run) => void (audioEnded = run),
    }),
    images: Object.freeze({
      convert: (folder, path, { format, quality = 85, to }) =>
        call("images.convert", { folder, path, format, quality, to }),
    }),
    mouse: Object.freeze({
      click: (button = "left", { double = false } = {}) => call("mouse.click", { button, double }),
    }),
    programs: Object.freeze({
      list: () => call("programs.list"),
      open: (id) => void call("programs.open", { id }),
    }),
    notifications: Object.freeze({
      show: (text) => void call("notifications.show", { text }),
    }),
  });

  const run = (what, handler, ...args) => {
    if (typeof handler !== "function") throw new Error(`nothing handles ${what}`);
    // An async handler can fail later.
    Promise.resolve(handler(...args)).catch((error) => errors.push(describe(error)));
  };
  const handlers = {
    settings: (message) => (values = message.values),
    command: ({ id }) => run(`the command "${id}"`, commands.get(id)),
    open_tab: ({ id }) => open.set(id, null),
    close_tab: ({ id }) => open.delete(id),
    action({ tab, action, value }) {
      const actions = tabs.get(tab)?.actions ?? {};
      // The user has changed a field on screen, so MOTH needs an answer even if nothing else did.
      if (open.has(tab)) open.set(tab, null);
      run(`the action "${action}"`, Object.hasOwn(actions, action) ? actions[action] : undefined, value);
    },
  };

  handlers.timer = ({ id }) => {
    // It may have been stopped after this was sent.
    const tick = timers.get(id);
    if (!tick) return;
    // One that fails would fail again every time.
    const fail = (error) => {
      moth.timers.stop(id);
      errors.push(describe(error));
    };
    try {
      Promise.resolve(tick()).catch(fail);
    } catch (error) {
      fail(error);
    }
  };
  // The addon may have gone on to another sound in the meantime.
  handlers.audio_ended = (message) => {
    if (message.track === track && audioEnded) run("the end of a sound", audioEnded);
  };

  const render = (id) => {
    try {
      const tab = tabs.get(id);
      if (!tab) throw new Error(`nothing shows the tab "${id}"`);
      return { tab: id, blocks: tab.render(), error: null };
    } catch (error) {
      return { tab: id, error: describe(error) };
    }
  };

  return {
    handle(text) {
      const message = parse(text);
      try {
        handlers[message.type](message);
      } catch (error) {
        errors.push(describe(error));
      }
    },
    /** Everything may have changed, so draws the open tabs again and sends those that differ. */
    finish() {
      const views = [];
      for (const [id, before] of open) {
        const view = render(id);
        const now = stringify(view);
        if (now === before) continue;
        open.set(id, now);
        views.push(view);
      }
      return stringify({ type: "done", views, error: errors.splice(0).join("\n") || null });
    },
  };
}
