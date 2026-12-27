// Installing addons from git, from a real git server on this computer over HTTPS.
import assert from "node:assert/strict";
import { existsSync, mkdirSync, readdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";

import { addonTools, processes, source } from "./addon-tools.mjs";
import { git, serve } from "./git-server.mjs";
import { home, launch, main, readConfig, test } from "./harness.mjs";

const downloads = () => readdirSync(tmpdir()).filter((name) => name.startsWith("moth-addon-"));

await main(async () => {
  // Its own folder, because other tests download at the same time.
  process.env.TEMP = process.env.TMP = join(home, "temp");
  mkdirSync(tmpdir());
  const root = join(home, "source");
  const lamp = source("lamp", `moth.tabs.on("main", { render: () => [moth.ui.text("first light")] });`);
  const commit = () => {
    git(lamp, "add", ".");
    git(lamp, "commit", "--quiet", "-m", "x");
  };
  git(lamp, "init", "--quiet");
  commit();
  const plain = source("plain", "");
  rmSync(join(plain, "addon.json"));
  git(plain, "init", "--quiet");
  git(plain, "add", ".");
  git(plain, "commit", "--quiet", "-m", "x");

  const { asked, server, address } = await serve(root);
  try {
    const moth = await launch();
    const { text, activate, enterPath, dialog, openAddon, button } = addonTools(() => moth);
    const { holds, press } = moth;
    const title = (words) => holds(words, `document.querySelector("dialog h1")?.textContent === "${words}"`);

    await test("asks no server for anything until told to", async () => {
      await press("Ctrl+4");
      await moth.view("Addons");
      assert.deepEqual(asked, []);
    });
    await test("installs from an address, turned off, and remembers it", async () => {
      await enterPath(`${address}/lamp/.git`);
      await dialog();
      await title("lamp 1.0.0");
      await holds("its address", `document.querySelector("dialog").innerText.includes("Downloaded from ${address}/lamp/.git")`);
      await holds("off", `${button("Turn on")} !== undefined`);
      await moth.shot("git-dialog");
      assert.ok(existsSync(join(home, "addons", "lamp", "main.js")) && !existsSync(join(home, "addons", "lamp", ".git")));
      assert.ok(readConfig("addons.toml").includes(`source = "${address}/lamp/.git"`));
      await activate("Turn on");
      await holds("on", `${button("Turn off")} !== undefined`);
      await press("Escape");
      await moth.click('nav [data-view="addon.lamp.main"]');
      await text("first light");
    });
    await test("updates from the same address, and asks for approval again", async () => {
      const file = join(lamp, "addon.json");
      writeFileSync(file, readFileSync(file, "utf8").replace("1.0.0", "1.1.0"));
      writeFileSync(join(lamp, "main.js"), `moth.tabs.on("main", { render: () => [moth.ui.text("second light")] });`);
      commit();
      await openAddon("lamp");
      await activate("Update from git");
      await text("Replacing it with version 1.1.0");
      await moth.shot("git-update");
      assert.ok(readFileSync(join(home, "addons", "lamp", "main.js"), "utf8").includes("first"));
      await activate("Replace");
      await title("lamp 1.1.0");
      await holds("off", `${button("Turn on")} !== undefined`);
      assert.equal(processes(moth).length, 0);
      await press("Escape");
    });
    await test("says why a download failed, without hanging or asking for a password", async () => {
      for (const [path, reason] of [
        ["/plain/.git", "it has no addon.json"],
        ["/missing/.git", "not found"],
        ["/private/a.git", "the server asks for a sign-in"],
      ]) {
        await enterPath(address + path);
        await text("Not installed:");
        await text(reason);
      }
      const count = asked.length;
      await enterPath(`${address.replace("https", "http")}/lamp/.git`);
      await text("must start with https://");
      assert.equal(asked.length, count);
    });
    await test("downloads nothing when that is turned off in Settings", async () => {
      await press("Ctrl+2");
      await moth.view("Settings");
      await moth.unfold();
      await moth.evaluate(`document.getElementById("network-downloads").focus()`);
      await press("Space");
      await holds("saved", `!document.getElementById("network-downloads").checked`);
      const count = asked.length;
      await enterPath(`${address}/lamp/.git`);
      await text("downloads are turned off in Settings");
      assert.equal(asked.length, count);
    });
    await test("installing it from a folder forgets the address", async () => {
      await enterPath(lamp);
      await text("already installed");
      await activate("Replace");
      await title("lamp 1.1.0");
      await holds("no update button", `${button("Update from git")} === undefined`);
      assert.ok(!readConfig("addons.toml").includes(address));
    });
    await test("leaves no downloads behind, and the page itself used no network", async () => {
      assert.deepEqual(downloads(), []);
      assert.deepEqual(moth.requests.filter((url) => !/^(https?:\/\/(tauri|ipc)\.localhost\/|ipc:|data:)/.test(url)), []);
      assert.deepEqual(moth.errors, []);
    });
  } finally {
    server.close();
    server.closeAllConnections();
  }
});
