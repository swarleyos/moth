// The official addons, published the way the project does it, on a real git server.
import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { cpSync, existsSync, mkdirSync, readdirSync, readFileSync, writeFileSync } from "node:fs";
import { dirname, join, resolve } from "node:path";
import { parseArgs } from "node:util";

import { addonTools } from "./addon-tools.mjs";
import { git, serve } from "./git-server.mjs";
import { home, launch, main, test } from "./harness.mjs";
import { OFFICIAL_ADDONS } from "./official-addons.mjs";

const { values } = parseArgs({ options: { exe: { type: "string" } }, strict: false });
const folder = values.exe ? dirname(values.exe) : resolve("src-tauri/target/release");
const tool = (...args) => execFileSync(join(folder, "examples", "moth-addon.exe"), args, { encoding: "utf8", stdio: "pipe" }).trim();

await main(async () => {
  const root = join(home, "source");
  const ids = readdirSync(OFFICIAL_ADDONS).filter((name) => existsSync(join(OFFICIAL_ADDONS, name, "addon.json"))).sort();
  const key = join(home, "official.key");
  const other = join(home, "other.key");
  const { asked, server, address } = await serve(home);
  const repository = `${address}/source/.git`;
  const publish = (signingKey) => {
    const report = tool("prepare", root, "Official addons", repository, signingKey);
    git(root, "add", ".");
    git(root, "commit", "--quiet", "-m", "x");
    return report;
  };
  try {
    await test("one command signs every addon and writes the list", async () => {
      mkdirSync(root);
      cpSync(OFFICIAL_ADDONS, root, { recursive: true, filter: (path) => !path.endsWith(".git") });
      git(root, "init", "--quiet");
      const publicKey = tool("new-key", key).split(/\s+/).at(-1);
      tool("new-key", other);
      const report = publish(key);
      assert.ok(!report.includes("-text"), "git would change the files");
      const list = JSON.parse(readFileSync(join(root, "directory.json"), "utf8"));
      assert.deepEqual(list.addons.map(({ id }) => id), ids);
      assert.ok(list.addons.every((addon) => addon.key === publicKey));
      writeFileSync(join(home, "official.json"), JSON.stringify({ address: repository, keys: [publicKey] }));
    });

    const moth = await launch();
    const { text, activate, button, dialog } = addonTools(() => moth);
    const { holds, press } = moth;
    const section = `document.getElementById("official-addons")`;

    await test("a fresh start has no trace of any addon, and contacts nobody", async () => {
      await press("Ctrl+4");
      await moth.view("Addons");
      await text("No addons are installed");
      assert.deepEqual(readdirSync(join(home, "addons")), []);
      assert.ok(!existsSync(join(home, "official-addons.json")));
      assert.equal(await moth.evaluate(`${section}.open`), false);
      await moth.evaluate(`${section}.querySelector("summary").focus()`);
      await press("Enter");
      await holds("the section open", `${section}.open`);
      await text(`From ${repository}`);
      const page = await moth.evaluate(`document.body.textContent`);
      for (const name of ["Launcher", "Music", "Autoclicker", "Converter"]) assert.ok(!page.includes(name), name);
      await moth.shot("official-fresh");
      assert.deepEqual(asked, []);
    });
    await test("gets the list on request, and installs from it, turned off and marked official", async () => {
      await activate("Get the list");
      await holds("every addon", `${section}.querySelectorAll("[data-listing]").length === ${ids.length}`);
      await moth.shot("official-list");
      await moth.evaluate(`document.querySelector('[data-listing="music"]').focus()`);
      await press("Enter");
      await dialog();
      await press("Enter");
      await holds("installed, off", `${button("Turn on")} !== undefined`);
      await holds("official", `document.querySelector("dialog").innerText.includes("comes from the MOTH project")`);
      assert.deepEqual(readdirSync(join(home, "addons")), ["music"]);
      await activate("Turn on");
      await holds("on", `${button("Turn off")} !== undefined`);
      await press("Escape");
      await holds("the label", `document.querySelector('[data-addon="music"]').closest("li").innerText.includes("official")`);
      await moth.click('nav [data-view="addon.music.player"], nav [data-view^="addon.music."]');
      await text("Choose folder");
    });
    await test("lists nothing that the project did not sign, even in its own repository", async () => {
      publish(other);
      await press("Ctrl+4");
      await moth.view("Addons");
      await activate("Get the newest list");
      await text("The list is empty");
      assert.equal(await moth.evaluate(`document.querySelectorAll("[data-listing]").length`), 0);
      assert.deepEqual(moth.requests.filter((url) => !/^(https?:\/\/(tauri|ipc)\.localhost\/|ipc:|data:)/.test(url)), []);
      assert.deepEqual(moth.errors, []);
    });
  } finally {
    server.close();
    server.closeAllConnections();
  }
});
