// The official addons: Music and Autoclicker. The sound files are silent. Real
// clicks and key presses need --input, because they act on the whole desktop.
import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { mkdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { join, resolve } from "node:path";

import { addonTools, powershell } from "./addon-tools.mjs";
import { home, launch, main, options, quit, readConfig, sleep, test, until } from "./harness.mjs";
import { OFFICIAL_ADDONS } from "./official-addons.mjs";

const music = join(home, "my music");

/** A tag with a title and an artist, as MP3 files have at the start. */
function id3(title, artist) {
  const frame = (id, text) => {
    const body = Buffer.concat([Buffer.from([3]), Buffer.from(text)]);
    const head = Buffer.alloc(10);
    head.write(id);
    head.writeUInt32BE(body.length, 4);
    return Buffer.concat([head, body]);
  };
  const frames = Buffer.concat([frame("TIT2", title), frame("TPE1", artist)]);
  return Buffer.concat([Buffer.from("ID3\x03\0\0\0\0\0", "latin1"), Buffer.from([frames.length]), frames]);
}

function silentWav(seconds) {
  const rate = 8000;
  const wav = Buffer.alloc(44 + rate * seconds * 2);
  wav.write("RIFF");
  wav.writeUInt32LE(wav.length - 8, 4);
  wav.write("WAVEfmt ", 8);
  for (const [value, at] of [[16, 16], [rate, 24], [rate * 2, 28], [wav.length - 44, 40]]) wav.writeUInt32LE(value, at);
  for (const [value, at] of [[1, 20], [1, 22], [2, 32], [16, 34]]) wav.writeUInt16LE(value, at);
  wav.write("data", 36);
  return wav;
}

function makeMusic() {
  const silence = (kind) => readFileSync(`tests/fixtures/silence.${kind}`);
  mkdirSync(join(music, "Album"), { recursive: true });
  writeFileSync(join(music, "1 long.wav"), silentWav(60));
  writeFileSync(join(music, "2 tagged.mp3"), Buffer.concat([id3("Night Moth", "The Lamps"), silence("mp3")]));
  writeFileSync(join(music, "3 broken.mp3"), "this is not music");
  writeFileSync(join(music, "Album", "4 lossless.flac"), silence("flac"));
  writeFileSync(join(music, "Album", "5 last.m4a"), silence("m4a"));
  writeFileSync(join(music, "cover.txt"), "not listed");
}

/** Whether some program has Ctrl+Alt+F6 as a shortcut for the whole system. */
const isTaken = () =>
  powershell(
    `Add-Type -Name N -Namespace M -MemberDefinition '[DllImport("user32.dll")] public static extern bool RegisterHotKey(System.IntPtr w, int id, uint m, uint k);'; [M.N]::RegisterHotKey(0, 1, 3, 0x75)`,
  ) === "False";

const input = (moth, { target = 0, presses = 1, milliseconds = 1500 } = {}) => {
  const result = JSON.parse(
    execFileSync(
      "powershell.exe",
      ["-NoProfile", "-ExecutionPolicy", "Bypass", "-File", resolve("tests/smoke/input.ps1"), "-Target", target, "-Presses", presses, "-Milliseconds", milliseconds].map(String),
      { encoding: "utf8" },
    ),
  );
  assert.ok(!result.busy, "someone is using the computer");
  return result;
};

await main(async () => {
  makeMusic();
  let moth = await launch();
  const { text, notice, activate, palette, install, permit } = addonTools(() => moth);
  const open = (id) => moth.click(`nav [data-view="addon.${id}.main"]`);
  const heading = (words) => moth.holds(`heading "${words}"`, `[...document.querySelectorAll("main h2")].some((h) => h.textContent.startsWith(${JSON.stringify(words)}))`);
  const items = () => moth.evaluate(`[...document.querySelectorAll('main ul[aria-label=Tracks] [data-item]')].map((i) => i.dataset.item)`);
  const labelled = (label) => moth.holds(`field ${label}`, `[...document.querySelectorAll("main label")].some((l) => l.textContent.trim().startsWith(${JSON.stringify(label)}))`);
  const field = async (label, value) => {
    const find = `[...document.querySelectorAll("main label")].find((l) => l.textContent.trim().startsWith(${JSON.stringify(label)})).querySelector("input")`;
    await labelled(label);
    await moth.evaluate(`{ const i = ${find}; i.focus(); i.select(); }`);
    if (value === "") await moth.press("Delete");
    else await moth.type(value);
    await moth.press("Enter");
  };
  const seconds = () => moth.evaluate(`(() => { const [, m, s] = /(\\d+):(\\d+)/.exec(document.querySelector("main").innerText); return m * 60 + +s; })()`);
  const choose = async (path) => {
    await moth.holds(`row ${path}`, `${row(path)} !== undefined`);
    await moth.evaluate(`${row(path)}.click()`);
  };

  const row = (id) => `[...document.querySelectorAll("main [data-item]")].find((i) => i.dataset.item === ${JSON.stringify(id)})`;
  const focus = async (id) => {
    await moth.holds(`row ${id}`, `${row(id)} !== undefined`);
    await moth.evaluate(`${row(id)}.focus()`);
  };
  const entries = () => moth.evaluate(`[...document.querySelectorAll("dialog button")].map((b) => b.textContent)`);
  /** Opens an item's menu with the keyboard and chooses an entry. */
  const menu = async (id, label) => {
    await focus(id);
    await moth.press("M");
    await moth.holds("menu", `document.querySelector("dialog") !== null`);
    const at = (await entries()).indexOf(label);
    assert.ok(at >= 0, `${label} is not in ${await entries()}`);
    for (let i = 0; i < at; i++) await moth.press("ArrowDown");
    await moth.press("Enter");
    await moth.holds("menu closed", `document.querySelector("dialog") === null`);
  };
  const slide = async (label, value) => {
    await labelled(label);
    await moth.evaluate(`{ const s = [...document.querySelectorAll("main label")].find((l) => l.textContent.trim().startsWith("${label}")).querySelector("input"); s.value = ${value}; s.dispatchEvent(new Event("change", { bubbles: true })); }`);
  };
  const playlists = () => moth.evaluate(`[...document.querySelectorAll("main ul[aria-label=Playlists] [data-item]")].map((i) => i.dataset.item)`);

  await test("music asks for a folder, and leads to where it is chosen", async () => {
    await install(join(OFFICIAL_ADDONS, "music"));
    await palette("Music: Open");
    await text("Choose the folder your music is in");
    await activate("Choose folder");
    await moth.view("Settings");
    await moth.holds("folder field focused", `document.activeElement.id === "addon.music.folder"`);
    await moth.type("not a full path");
    await moth.press("Enter");
    await notice("Not saved");
    await moth.holds("old value back", `document.getElementById("addon.music.folder").value === ""`);
    await moth.type(`"${music}"`);
    await moth.press("Enter");
    await until("saved", () => readConfig("addons.toml").includes("my music"));
  });
  await test("music cannot see or play anything until that is allowed", async () => {
    await open("music");
    await text(`the user has not allowed "files.list"`);
    assert.deepEqual(await items(), []);
    await permit("music", "files.list", true);
    await open("music");
    await menu("", "Look for new files");
    await text("5 tracks");
    assert.deepEqual(await items(), ["1 long.wav", "2 tagged.mp3", "3 broken.mp3", "Album/4 lossless.flac", "Album/5 last.m4a"]);
    await choose("1 long.wav");
    await text(`the user has not allowed "audio.play"`);
    await heading("Nothing is playing");
    await permit("music", "audio.play", true);
  });

  await open("music");
  await choose("1 long.wav");
  await sleep(500);
  const silent = await moth.evaluate(`document.querySelector("main").innerText.includes("no sound device")`);
  /** For what needs a sound device. GitHub's computers have none. */
  const playing = (name, body) => (silent ? console.log(`skip  ${name}: this computer has no sound device`) : test(name, body));
  if (silent) {
    console.log("skip  playing: this computer has no sound device");
  } else {
    await test("plays, pauses, moves and changes volume", async () => {
      await heading("1 long");
      await moth.holds("playing", `${row("1 long.wav")}.innerText.includes("playing")`);
      await text("/ 1:00");
      const from = await seconds();
      await sleep(2100);
      const moved = (await seconds()) - from;
      assert.ok(moved >= 1 && moved <= 3, `moved ${moved} s in 2.1 s`);
      await moth.shot("music");
      await activate("Pause");
      await text("paused");
      const paused = await seconds();
      await sleep(1500);
      assert.equal(await seconds(), paused);
      await slide("Position", 30);
      await until("moved", async () => (await seconds()) === 30);
      await activate("Play");
      await until("goes on from there", async () => (await seconds()) >= 31);
      await slide("Volume", 65);
      await text("65%");
    });
    /** Presses the mouse on a slider and drags it through these places, from 0 to 1, without letting go. */
    const drag = async (label, places, where = "main") => {
      const [x, y, width] = await moth.evaluate(`(() => { const r = [...document.querySelectorAll("${where} label")].find((l) => l.textContent.trim().startsWith("${label}")).querySelector("input"); r.scrollIntoView({ block: "nearest" }); const b = r.getBoundingClientRect(); return [b.x, b.y + b.height / 2, b.width]; })()`);
      const at = (place) => x + 8 + (width - 16) * place;
      await moth.mouse("mousePressed", at(places[0]), y);
      for (const place of places.slice(1)) {
        await moth.mouse("mouseMoved", at(place), y);
        await sleep(20);
      }
      return () => moth.mouse("mouseReleased", at(places.at(-1)), y);
    };
    const storedVolume = () => JSON.parse(readFileSync(join(home, "addon-data", "music.json"), "utf8")).player.volume;
    await test("volume and time follow the slider while it is dragged", async () => {
      let release = await drag("Volume", [0.65, 0.5, 0.4, 0.3, 0.2]);
      await text("20%");
      assert.equal(storedVolume(), 65);
      await release();
      await until("volume saved", () => storedVolume() === 20);
      await slide("Volume", 65);
      await text("65%");
      release = await drag("Position", [0.5, 0.6, 0.75]);
      await until("time follows", async () => (await seconds()) === 45);
      // Longer than the player's own clock takes to redraw.
      await sleep(1300);
      assert.equal(await seconds(), 45);
      await release();
      await until("plays from there", async () => (await seconds()) >= 46 && (await seconds()) < 50);
    });
    await test("dragging back to the start leaves the time running", async () => {
      await activate("Pause");
      await slide("Position", 30);
      await until("at 30", async () => (await seconds()) === 30);
      const release = await drag("Position", [0.5, 0.7, 0.5]);
      await release();
      await activate("Play");
      await until("goes on", async () => (await seconds()) >= 32);
    });
    await test("the player can stay visible in every tab", async () => {
      const bar = '[data-region="addon.music.player"]';
      const barTime = () => moth.evaluate(`(() => { const [, m, s] = /(\\d+):(\\d+)/.exec(document.querySelector('${bar}').innerText); return m * 60 + +s; })()`);
      assert.equal(await moth.evaluate(`document.querySelector('${bar}') === null`), true);
      await menu("", "Keep the player visible");
      await moth.holds("setting focused", `document.activeElement.id === "addon.music.docked"`);
      await moth.press("Space");
      await moth.holds("shown in Settings", `document.querySelector('${bar}')?.innerText.includes("1 long")`);
      assert.match(readConfig("addons.toml"), /docked = true/);
      await moth.press("Ctrl+1");
      await moth.view("Home");
      const from = await barTime();
      await until("time runs on Home", async () => (await barTime()) >= from + 2);
      await moth.shot("music-docked");
      const release = await drag("Position", [0.5, 0.25], bar.replaceAll('"', "'"));
      await until("time follows in the bar", async () => (await barTime()) === 15);
      await release();
      await until("plays from there", async () => (await barTime()) >= 16 && (await barTime()) < 20);
      await moth.evaluate(`document.querySelector("main").focus()`);
      await moth.press("F6");
      await moth.holds("reached by keyboard", `document.activeElement.matches('${bar}')`);
      for (let i = 0; i < 3; i++) await moth.press("Tab");
      await moth.holds("Play or pause button", `document.activeElement.textContent.trim() === "Pause"`);
      await moth.press("Enter");
      await moth.holds("paused, focus kept", `document.activeElement.textContent.trim() === "Play"`);
      await moth.press("Enter");
      await moth.holds("playing", `document.activeElement.textContent.trim() === "Pause"`);
      await moth.press("Escape");
      await moth.holds("back to content", `document.activeElement.matches("main")`);
      await moth.click(`${bar.replaceAll('"', "'")} .name`);
      await moth.view("Music");
      await moth.holds("only one player", `[...document.querySelectorAll("label")].filter((l) => l.textContent.trim().startsWith("Volume")).length === 1`);
      await moth.shot("music-docked-tab");
      await quit(moth);
      moth = await launch();
      await moth.holds("there after a restart, silent", `document.querySelector('${bar}')?.innerText.includes("Nothing is playing")`);
      await moth.holds("focus in the sidebar", `document.activeElement.closest("nav") !== null`);
      await palette("Setting: Keep the player");
      await moth.press("Space");
      await moth.holds("gone", `document.querySelector('${bar}') === null`);
      await open("music");
      await labelled("Volume");
      await choose("1 long.wav");
      await heading("1 long");
    });
    await test("focus and typing survive the display being updated", async () => {
      const find = `[...document.querySelectorAll("main label")].find((l) => l.textContent.trim().startsWith("Search")).querySelector("input")`;
      await moth.evaluate(`${find}.focus()`);
      await moth.type("alb");
      await sleep(2300);
      assert.equal(await moth.evaluate(`document.activeElement === ${find} && document.activeElement.value`), "alb");
      await moth.press("Enter");
      await text("2 of 5 tracks");
      assert.deepEqual(await items(), ["Album/4 lossless.flac", "Album/5 last.m4a"]);
      await field("Search", "");
      await text("5 tracks");
    });
    await test("plays on through MP3, FLAC and M4A, skips a broken file, and stops at the end", async () => {
      await choose("2 tagged.mp3");
      await heading("Night Moth");
      await text("The Lamps");
      await heading("4 lossless");
      await text("3 broken.mp3: this file cannot be played");
      await heading("5 last");
      await heading("Nothing is playing");
    });
    await test("repeats, and goes to the next and previous track by command", async () => {
      await moth.evaluate(`{ const s = document.querySelector("main select"); s.value = "one"; s.dispatchEvent(new Event("change", { bubbles: true })); }`);
      await choose("Album/5 last.m4a");
      await heading("5 last");
      await sleep(3000);
      await heading("5 last");
      await palette("Music: Previous track");
      await heading("4 lossless");
      await palette("Music: Next track");
      await heading("5 last");
    });
    await test("taking the permission away stops the sound at once", async () => {
      await choose("1 long.wav");
      await text("playing");
      await permit("music", "audio.play", false);
      await open("music");
      await text("paused");
      await text("has not allowed");
      await permit("music", "audio.play", true);
    });
  }
  const select = async (label, option) => {
    await labelled(label);
    await moth.evaluate(`{ const s = [...document.querySelectorAll("main label")].find((l) => l.textContent.trim().startsWith(${JSON.stringify(label)})).querySelector("select");
      s.value = [...s.options].find((o) => o.textContent.startsWith(${JSON.stringify(option)})).value; s.dispatchEvent(new Event("change", { bubbles: true })); }`);
  };
  const listed = (...paths) => until(`list ${paths}`, async () => JSON.stringify(await items()) === JSON.stringify(paths));
  const focused = (path) => moth.holds(`focus on ${path}`, `document.activeElement.dataset.item === ${JSON.stringify(path)}`);
  await test("the ⋯ button shows on hover, and adds the track to a new playlist by mouse", async () => {
    await open("music");
    const more = `${row("1 long.wav")}.closest("li").querySelector("[data-menu]")`;
    await moth.holds("row", `${row("1 long.wav")} !== undefined`);
    const point = (what) => moth.evaluate(`(() => { const r = ${what}.getBoundingClientRect(); return [r.x + r.width / 2, r.y + r.height / 2]; })()`);
    const hover = async (what) => moth.send("Input.dispatchMouseEvent", { type: "mouseMoved", x: (await point(what))[0], y: (await point(what))[1] });
    await hover(`document.querySelector("main h1")`);
    await moth.evaluate("document.activeElement.blur()");
    await moth.holds("hidden", `getComputedStyle(${more}).opacity === "0"`);
    await hover(row("1 long.wav"));
    await moth.holds("shown", `getComputedStyle(${more}).opacity === "1"`);
    const [x, y] = await point(more);
    await moth.mouse("mousePressed", x, y);
    await moth.mouse("mouseReleased", x, y);
    await moth.holds("menu", `document.querySelector("dialog") !== null`);
    assert.deepEqual(await entries(), ["Add to a new playlist"]);
    const inside = await moth.evaluate(`(() => { const r = document.querySelector("dialog").getBoundingClientRect(); return r.left >= 0 && r.top >= 0 && r.right <= innerWidth && r.bottom <= innerHeight; })()`);
    assert.ok(inside, "the menu leaves the window");
    await moth.click("dialog button");
    await moth.holds("name ready to type over", `document.activeElement.value === "My playlist 1"`);
    await moth.type("Night drive");
    await moth.press("Enter");
    await heading("Night drive");
    await listed("1 long.wav");
    assert.deepEqual(await playlists(), ["Night drive"]);
  });
  await test("adds tracks to a playlist by keyboard, and focus stays on the track", async () => {
    await choose("");
    await heading("All music");
    for (const path of ["Album/5 last.m4a", "2 tagged.mp3"]) {
      await menu(path, "Add to Night drive");
      await text("to Night drive");
      await focused(path);
    }
    await menu("2 tagged.mp3", "Add to Night drive");
    await text("2 tagged is already in Night drive");
    await focus("1 long.wav");
    await moth.press("M");
    await moth.holds("menu", `document.querySelector("dialog") !== null`);
    await moth.shot("music-menu");
    await moth.press("Escape");
    await moth.holds("menu closed", `document.querySelector("dialog") === null`);
    await focused("1 long.wav");
    await moth.press("ArrowDown");
    await focused("2 tagged.mp3");
    await choose("Night drive");
    await listed("1 long.wav", "Album/5 last.m4a", "2 tagged.mp3");
  });
  await test("in a small window the tracks scroll, and the player stays in view", async () => {
    await choose("");
    const extra = Array.from({ length: 40 }, (_, i) => join(music, `extra ${i}.mp3`));
    for (const file of extra) writeFileSync(file, "");
    await menu("", "Look for new files");
    await text("45 tracks");
    await moth.send("Emulation.setDeviceMetricsOverride", { width: 860, height: 520, deviceScaleFactor: 1, mobile: false });
    await sleep(200);
    const [scrolls, visible] = await moth.evaluate(`(() => {
      const column = document.querySelector("main ul[aria-label=Tracks]").parentElement;
      const volume = [...document.querySelectorAll("main label")].find((l) => l.textContent.trim().startsWith("Volume")).getBoundingClientRect();
      return [column.scrollHeight > column.clientHeight, volume.bottom <= document.querySelector("main").getBoundingClientRect().bottom];
    })()`);
    await moth.shot("music-small");
    await moth.send("Emulation.clearDeviceMetricsOverride");
    for (const file of extra) rmSync(file);
    await menu("", "Look for new files");
    await text("5 tracks");
    assert.deepEqual([scrolls, visible], [true, true]);
    await choose("Night drive");
    await heading("Night drive");
  });
  await test("moves and removes tracks, and focus stays there", async () => {
    await menu("2 tagged.mp3", "Move up");
    await listed("1 long.wav", "2 tagged.mp3", "Album/5 last.m4a");
    await focused("2 tagged.mp3");
    await menu("2 tagged.mp3", "Move up");
    await listed("2 tagged.mp3", "1 long.wav", "Album/5 last.m4a");
    await menu("Album/5 last.m4a", "Remove from Night drive");
    await listed("2 tagged.mp3", "1 long.wav");
    await focused("1 long.wav");
  });
  await playing("plays a playlist in its own order, also after shuffling", async () => {
    await select("Repeat", "Off");
    await menu("Night drive", "Play");
    await heading("Night Moth - The Lamps");
    await moth.shot("music-playlist");
    const shuffle = `[...document.querySelectorAll("main label")].find((l) => l.textContent.trim() === "Shuffle").querySelector("input").click()`;
    await moth.evaluate(shuffle);
    await moth.evaluate(shuffle);
    await heading("1 long");
    await palette("Music: Next track");
    await heading("Nothing is playing");
  });
  await test("renames a playlist, and asks before deleting one", async () => {
    await activate("+ New playlist");
    await moth.holds("name ready to type over", `document.activeElement.value === "My playlist 2"`);
    await moth.type("NIGHT DRIVE");
    await moth.press("Enter");
    await text("There is already a playlist called NIGHT DRIVE");
    await activate("Done");
    await text("Nothing here yet");
    await menu("Night drive", "Rename");
    await field("Name", "Late");
    await until("renamed", async () => JSON.stringify(await playlists()) === '["Late","My playlist 2"]');
    await menu("My playlist 2", "Delete");
    await text("Delete My playlist 2?");
    await moth.holds("Keep has focus", `document.activeElement.textContent === "Keep"`);
    await moth.press("Enter");
    await moth.holds("question gone", `!document.querySelector("main").innerText.includes("Delete My playlist 2?")`);
    assert.equal((await playlists()).length, 2);
    await menu("My playlist 2", "Delete");
    await activate("Delete");
    await until("deleted", async () => JSON.stringify(await playlists()) === '["Late"]');
  });
  await quit(moth);
  moth = await launch();
  await palette("Music: Open");
  await playing("remembers its volume, and starts with the last track after a restart", async () => {
    await text("65%");
    await heading("Nothing is playing");
    await choose("");
    await heading("All music");
    await activate("Play");
    await heading("1 long");
    await activate("Pause");
  });
  await test("keeps playlists after a restart, and marks files that are gone", async () => {
    await choose("");
    await heading("All music");
    rmSync(join(music, "2 tagged.mp3"));
    await menu("", "Look for new files");
    await text("4 tracks");
    await choose("Late");
    await listed("2 tagged.mp3", "1 long.wav");
    await text("file not found");
  });

  await test("the autoclicker checks its fields, and cannot click unless allowed", async () => {
    await install(join(OFFICIAL_ADDONS, "autoclicker"));
    await palette("Autoclicker: Open");
    await heading("Stopped");
    await field("Milliseconds", "5");
    await text("must be a whole number from 10 to 3600000 ms");
    await field("Milliseconds", "20");
    await moth.holds("message gone", `!document.querySelector("main").innerText.includes("must be")`);
    await field("Stop after", "10");
    await moth.shot("autoclicker");
    await activate("Start");
    await heading("Starts in");
    await text(`the user has not allowed "mouse.click"`);
    await heading("Stopped");
    await activate("Start");
    await heading("Starts in");
    await activate("Stop");
    await heading("Stopped");
  });
  // Another program may have it, such as the user's own MOTH.
  const isFree = !isTaken();
  if (!isFree) console.log("skip  shortcuts in other programs: something else has Ctrl+Alt+F6");
  else await test("its shortcut only belongs to the whole system while that is allowed", async () => {
    assert.equal(isTaken(), false);
    await permit("autoclicker", "shortcuts.global", true);
    await until("taken", isTaken);
    await permit("autoclicker", "shortcuts.global", false);
    await until("given back", () => !isTaken());
    await permit("autoclicker", "shortcuts.global", true);
    await until("taken again", isTaken);
  });
  if (options.input && isFree) {
    await test("the shortcut works outside MOTH, and clicks exactly as often as asked", async () => {
      await permit("autoclicker", "mouse.click", true);
      await open("autoclicker");
      assert.deepEqual(input(moth), { left: 10, right: 0 });
      await heading("Stopped after 10 clicks");
    });
    await test("it does not click on MOTH, and the shortcut stops it", async () => {
      await field("Stop after", "0");
      await moth.evaluate(`{ window.presses = 0; addEventListener("pointerdown", () => window.presses++, true); window.waited = false;
        new MutationObserver(() => { if (document.querySelector("main h2")?.textContent.startsWith("Waiting while")) window.waited = true; })
          .observe(document.body, { subtree: true, childList: true, characterData: true }); }`);
      input(moth, { target: moth.child.pid, presses: 2 });
      await heading("Stopped");
      assert.deepEqual(await moth.evaluate("[window.presses, window.waited]"), [0, true]);
    });
  }
  if (isFree) await test("turning it off gives the shortcut back", async () => {
    await moth.evaluate(`window.__TAURI_INTERNALS__.invoke("addon_set_enabled", { id: "autoclicker", enabled: false })`);
    await moth.press("Ctrl+Shift+R");
    await until("given back", () => !isTaken());
  });
  await test("makes no network requests and logs no errors", async () => {
    assert.deepEqual(moth.requests.filter((url) => !/^(https?:\/\/(tauri|ipc)\.localhost\/|ipc:|data:)/.test(url)), []);
    assert.deepEqual(moth.errors, []);
  });
});
