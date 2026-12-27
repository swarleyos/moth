// Updates of MOTH itself, from a real server on this computer over HTTPS.
import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { copyFileSync, existsSync, mkdirSync, readdirSync, readFileSync, writeFileSync } from "node:fs";
import { createServer } from "node:https";
import { dirname, join, resolve } from "node:path";
import { parseArgs } from "node:util";

import { addonTools, powershell } from "./addon-tools.mjs";
import { certificate } from "./git-server.mjs";
import { home, launch, main, test, until } from "./harness.mjs";

const { values } = parseArgs({ options: { exe: { type: "string" } }, strict: false });
const EXE = resolve(values.exe ?? "src-tauri/target/release/moth.exe");
const tool = (...args) =>
  execFileSync(join(dirname(EXE), "examples", "moth-addon.exe"), args, { encoding: "utf8", stdio: "pipe" }).trim();

await main(async () => {
  const [project, other] = [join(home, "project.key"), join(home, "other.key")];
  const publicKey = tool("new-key", project).split(/\s+/).at(-1);
  tool("new-key", other);
  /** Makes a release. Its "installer" is MOTH itself, so that the test can see that it ran. */
  const release = (version, key) => {
    const folder = join(home, "releases", version);
    mkdirSync(folder, { recursive: true });
    copyFileSync(EXE, join(folder, `MOTH_${version}_x64-setup.exe`));
    tool("release", folder, version, key);
    return folder;
  };

  let folder = "";
  const asked = [];
  const { key, cert } = certificate();
  const server = createServer({ key: readFileSync(key), cert: readFileSync(cert) }, (request, response) => {
    asked.push({ path: request.url, agent: request.headers["user-agent"], cookie: request.headers.cookie });
    const [, place, name] = request.url.split("/");
    const file = join(folder, name ?? "");
    if (!folder || !name || !existsSync(file)) response.writeHead(404).end();
    // GitHub also sends downloads on to another address.
    else if (place === "latest") response.writeHead(302, { Location: `/files/${name}` }).end();
    else response.writeHead(200).end(readFileSync(file));
  });
  await new Promise((done) => server.listen(0, "127.0.0.1", done));
  const address = `https://localhost:${server.address().port}/latest`;
  copyFileSync(cert, join(home, "test-ca.pem"));
  writeFileSync(join(home, "official.json"), JSON.stringify({ address: "", keys: [publicKey], updates: address }));

  try {
    const moth = await launch();
    const { text, activate, button } = addonTools(() => moth);
    const { holds, press } = moth;
    const check = () => activate("Check for updates");

    await test("asks nobody until the button is pressed", async () => {
      await press("Ctrl+5");
      await moth.view("About");
      await holds("the button", `${button("Check for updates")} !== undefined`);
      assert.deepEqual(asked, []);
    });
    await test("says when nothing is published, or nothing is newer", async () => {
      await check();
      await text("no version has been published there yet");
      folder = release("0.0.1", project);
      await check();
      await text("You have the newest version");
      assert.equal(await moth.evaluate(`${button("Install")} === undefined`), true);
    });
    await test("sends nothing about the user", async () => {
      assert.ok(asked.every(({ path }) => path.endsWith("/update.json")));
      assert.ok(asked.every(({ agent, cookie }) => /^curl\/[\d.]+$/.test(agent) && !cookie), JSON.stringify(asked[0]));
    });
    await test("refuses a version that somebody else signed", async () => {
      folder = release("9.0.0", other);
      await check();
      await text("it is not signed by the MOTH project");
      assert.equal(await moth.evaluate(`${button("Install")} === undefined`), true);
    });
    await test("refuses an installer that was changed, and deletes it", async () => {
      folder = release("9.0.1", project);
      const file = join(folder, "MOTH_9.0.1_x64-setup.exe");
      const bytes = readFileSync(file);
      bytes[bytes.length - 1] ^= 1;
      writeFileSync(file, bytes);
      await check();
      await text("Version 9.0.1 is available");
      await moth.shot("update-available");
      await activate("Install 9.0.1");
      await text("the download is not the file that was signed");
      assert.deepEqual(readdirSync(join(home, "updates")), []);
    });
    await test("downloads, checks and starts the installer, and closes", async () => {
      folder = release("9.0.2", project);
      await check();
      await text("Version 9.0.2 is available");
      await activate("Install 9.0.2");
      await until("MOTH to close", () => moth.child.exitCode !== null);
      const running = `Get-CimInstance Win32_Process -Filter "Name='MOTH_9.0.2_x64-setup.exe'" | Where-Object ExecutablePath -like '*${home.split(/[\\/]/).at(-1)}*'`;
      const found = await until("the installer to run", () => powershell(`(${running}).CommandLine`));
      powershell(`${running} | ForEach-Object { Stop-Process -Id $_.ProcessId -Force }`);
      assert.match(found, /\/P\s+\/R\s+\/UPDATE/);
    });
  } finally {
    server.close();
    server.closeAllConnections();
  }
});
