// Publishing with the author's tool, and the addon directory, with a real git server.
import assert from "node:assert/strict";
import { execFile, execFileSync } from "node:child_process";
import { existsSync, mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { parseArgs, promisify } from "node:util";

import { addonTools, source } from "./addon-tools.mjs";
import { git, serve } from "./git-server.mjs";
import { home, launch, main, readConfig, test } from "./harness.mjs";

const { values } = parseArgs({ options: { exe: { type: "string" } }, strict: false });
const folder = values.exe ? dirname(values.exe) : join(import.meta.dirname, "../../src-tauri/target/release");
const TOOL = join(folder, "examples", "moth-addon.exe");
const tool = (...args) => execFileSync(TOOL, args, { encoding: "utf8", stdio: "pipe" }).trim();
/** For commands that download, because this script has to answer them as the server. */
const download = async (...args) => (await promisify(execFile)(TOOL, args)).stdout;
const says = (words) => `moth.tabs.on("main", { render: () => [moth.ui.text("${words}")] });`;

await main(async () => {
  const root = join(home, "source");
  const key = join(home, "author.key");
  const other = join(home, "other.key");
  const commit = () => {
    git(root, "add", ".");
    git(root, "commit", "--quiet", "-m", "x");
  };
  const publish = (version, words, permissions, signingKey = key) => {
    const addon = source("lamp", says(words), { name: "Lamp", version, permissions });
    writeFileSync(join(addon, ".gitattributes"), "* -text\n");
    const result = tool("sign", addon, signingKey);
    commit();
    return result;
  };
  mkdirSync(root, { recursive: true });
  git(root, "init", "--quiet");
  const { asked, server, address } = await serve(home);
  const repository = `${address}/source/.git`;
  const listed = `${repository}#lamp`;
  const list = (addons) => {
    writeFileSync(join(root, "directory.json"), JSON.stringify({ schema: 1, name: "Test list", addons }));
    commit();
  };
  try {
    let entry;
    await test("an author can make a key, sign, pack and get an entry", async () => {
      const publicKey = tool("new-key", key).split(/\s+/).at(-1);
      tool("new-key", other);
      assert.ok(publish("1.0.0", "first light", ["notifications"]).includes(`signed with ${publicKey}`));
      tool("pack", join(root, "lamp"), home);
      assert.ok(tool("check", join(home, "lamp-1.0.0.zip")).includes(publicKey));
      entry = JSON.parse(await download("entry", listed));
      assert.deepEqual([entry.id, entry.version, entry.key, entry.address], ["lamp", "1.0.0", publicKey, listed]);
      const clock = { ...entry, id: "clock", name: "Clock", description: "Shows the time" };
      list([entry, clock, { ...entry, id: "future", permissions: ["from.the.future"] }]);
      assert.throws(() => tool("check-directory", join(root, "directory.json")), /from\.the\.future/);
    });

    const count = asked.length;
    const moth = await launch();
    const { text, activate, button, dialog, openAddon, permit } = addonTools(() => moth);
    const { holds, press } = moth;
    const title = (words) => holds(words, `document.querySelector("dialog h1")?.textContent === "${words}"`);
    const inDialog = (words) => holds(words, `document.querySelector("dialog").innerText.includes(${JSON.stringify(words)})`);
    const page = async () => {
      await press("Ctrl+4");
      await moth.view("Addons");
      await moth.unfold();
    };
    const choose = async (id) => {
      await holds(id, `document.querySelector('[data-listing="${id}"]') !== null`);
      await moth.evaluate(`document.querySelector('[data-listing="${id}"]').focus()`);
      await press("Enter");
      await dialog();
    };

    await test("there is no directory until the user chooses one", async () => {
      await page();
      await text("You have not chosen one");
      await activate("Choose a directory");
      await moth.view("Settings");
      await holds("the field", `document.activeElement.id === "network-directory"`);
      await moth.type(repository);
      await press("Enter");
      await holds("saved", `document.getElementById("network-directory").value === ${JSON.stringify(repository)}`);
      await page();
      await holds("the button", `${button("Get the list")} !== undefined`);
      assert.equal(asked.length, count);
    });
    await test("gets the list when told to, and searches it by keyboard", async () => {
      await activate("Get the list");
      await text("Test list, from");
      await text("cannot use them: 1");
      assert.ok(asked.length > count);
      await moth.evaluate(`document.getElementById("directory-search").focus()`);
      await moth.type("time");
      await holds("one result", `document.querySelectorAll("[data-listing]").length === 1`);
      await moth.shot("directory");
      await press("ArrowDown");
      await holds("focus on it", `document.activeElement.dataset.listing === "clock"`);
    });
    await test("refuses an addon that is not the one that is listed", async () => {
      await press("Enter");
      await title("Clock 1.0.0");
      await holds("the button has focus", `document.activeElement.textContent.trim() === "Install"`);
      await press("Enter");
      await text("it is not signed by the author in the directory");
      assert.ok(!existsSync(join(home, "addons", "clock")) && !existsSync(join(home, "addons", "lamp")));
    });
    await test("installs from the directory, turned off, and says what is known about the author", async () => {
      await page();
      await moth.evaluate(`{ const i = document.getElementById("directory-search"); i.focus(); i.select(); }`);
      await press("Delete");
      await choose("lamp");
      await inDialog("Show messages in the corner of the window");
      await moth.shot("directory-listing");
      await holds("the button has focus", `document.activeElement.textContent.trim() === "Install"`);
      await press("Enter");
      await holds("off", `${button("Turn on")} !== undefined`);
      await inDialog(`Signed with the key ${entry.key}`);
      await moth.shot("signed-addon");
      assert.ok(readConfig("addons.toml").includes(listed));
      await activate("Turn on");
      await holds("on", `${button("Turn off")} !== undefined`);
      await press("Escape");
      await permit("lamp", "notifications", true);
    });
    await test("an update by the same author stays on and keeps its permissions", async () => {
      publish("1.1.0", "second light", ["notifications", "clipboard.read"]);
      list([{ ...entry, version: "1.1.0", permissions: ["notifications", "clipboard.read"] }]);
      await page();
      await activate("Get the newest list");
      await holds("an update", `document.querySelector('[data-listing="lamp"]')?.innerText.includes("update")`);
      await choose("lamp");
      await activate("Update");
      await text("signed by the same author");
      await moth.shot("directory-update");
      await activate("Replace");
      await title("Lamp 1.1.0");
      await holds("on", `${button("Turn off")} !== undefined`);
      const ticked = await moth.evaluate(`[...document.querySelectorAll("dialog input")].map((box) => box.checked)`);
      assert.deepEqual(ticked, [true, false]);
      await press("Escape");
      await moth.click('nav [data-view="addon.lamp.main"]');
      await text("second light");
    });
    await test("warns when an update is signed by somebody else, and takes everything away", async () => {
      publish("1.2.0", "other light", ["notifications"], other);
      await openAddon("lamp");
      await activate("Update from git");
      await text("not signed by the same author");
      await moth.shot("directory-other-author");
      await activate("Replace");
      await title("Lamp 1.2.0");
      await holds("off", `${button("Turn on")} !== undefined`);
      assert.equal(await moth.evaluate(`document.querySelector("dialog input").checked`), false);
      await press("Escape");
    });
    await test("refuses files that were changed after signing", async () => {
      writeFileSync(join(root, "lamp", "main.js"), says("changed"));
      commit();
      await openAddon("lamp");
      await activate("Update from git");
      await text("its files are not the ones that were signed");
      assert.ok(readFileSync(join(home, "addons", "lamp", "main.js"), "utf8").includes("other light"));
    });
    await test("keeps the list for offline use, and downloads nothing when that is turned off", async () => {
      await press("Ctrl+2");
      await moth.view("Settings");
      await moth.unfold();
      await moth.evaluate(`document.getElementById("network-downloads").focus()`);
      await press("Space");
      await holds("saved", `!document.getElementById("network-downloads").checked`);
      const before = asked.length;
      await page();
      await choose("lamp");
      await activate("Install again");
      await text("downloads are turned off in Settings");
      await activate("Get the newest list");
      await text("Could not get the list: downloads are turned off");
      assert.equal(asked.length, before);
      assert.deepEqual(moth.requests.filter((url) => !/^(https?:\/\/(tauri|ipc)\.localhost\/|ipc:|data:)/.test(url)), []);
      assert.deepEqual(moth.errors, []);
    });
  } finally {
    server.close();
    server.closeAllConnections();
  }
});
