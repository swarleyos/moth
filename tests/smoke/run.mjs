// Runs the groups of smoke tests, as many at the same time as the computer can
// take. Each has its own copy of MOTH and its own folder.
//   npm run app:build && npm run test:smoke [-- --shots folder] [--exe path/to/moth.exe] [--clipboard] [--input]
import { spawn } from "node:child_process";
import { existsSync } from "node:fs";
import { availableParallelism } from "node:os";
import { join } from "node:path";

import { OFFICIAL_ADDONS } from "./official-addons.mjs";

const ALL = ["foundation", "workspace", "keybinds", "terminal", "addons", "git", "directory", "updates", "published", "official", "launcher", "customize"];
/** These test the official addons, which are in a repository of their own. */
const NEED_ADDONS = ["published", "official", "launcher"];
const haveAddons = existsSync(join(OFFICIAL_ADDONS, "directory.json"));
const GROUPS = ALL.filter((group) => haveAddons || !NEED_ADDONS.includes(group));
const FIRST_PORT = 9377;
const AT_ONCE = Math.max(2, Math.floor(availableParallelism() * 0.6));

const run = (group, i) =>
  new Promise((done) => {
    const file = join(import.meta.dirname, `${group}.mjs`);
    const child = spawn(process.execPath, [file, `--port=${FIRST_PORT + i}`, ...process.argv.slice(2)]);
    let output = "";
    child.stdout.on("data", (data) => (output += data));
    child.stderr.on("data", (data) => (output += data));
    child.on("close", (code) => {
      console.log(`${group}\n${output}`);
      done(code);
    });
  });

const codes = [];
const waiting = GROUPS.entries();
async function work() {
  for (const [i, group] of waiting) codes[i] = await run(group, i);
}
await Promise.all(Array.from({ length: AT_ONCE }, work));
const failed = GROUPS.filter((_, i) => codes[i] !== 0);
if (!haveAddons) console.log(`Skipped, because there are no addons in ${OFFICIAL_ADDONS}: ${NEED_ADDONS.join(", ")}`);
console.log(failed.length ? `Failed: ${failed.join(", ")}` : "All passed");
process.exitCode = failed.length ? 1 : 0;
