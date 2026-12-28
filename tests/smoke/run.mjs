// Runs the groups of smoke tests, as many at the same time as the computer can
// take. Each has its own copy of MOTH and its own folder.
//   npm run app:build && npm run test:smoke [-- --shots folder] [--exe path/to/moth.exe] [--clipboard] [--input]
import { spawn } from "node:child_process";
import { existsSync } from "node:fs";
import { availableParallelism } from "node:os";
import { join } from "node:path";

import { OFFICIAL_ADDONS } from "./official-addons.mjs";

const ALL = ["foundation", "workspace", "keybinds", "terminal", "addons", "git", "directory", "updates", "published", "official", "launcher", "converter", "customize"];
/** These test the official addons, which are in a repository of their own. */
const NEED_ADDONS = { published: "directory.json", official: "music", launcher: "launcher", converter: "converter" };
/** Addons are published after the MOTH they need, so a new one can be missing there. */
const SKIPPED = ALL.filter((group) => NEED_ADDONS[group] && !existsSync(join(OFFICIAL_ADDONS, NEED_ADDONS[group])));
const GROUPS = ALL.filter((group) => !SKIPPED.includes(group));
const AT_ONCE = Math.max(2, Math.floor(availableParallelism() * 0.6));

const run = (group) =>
  new Promise((done) => {
    const file = join(import.meta.dirname, `${group}.mjs`);
    const child = spawn(process.execPath, [file, ...process.argv.slice(2)]);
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
  for (const [i, group] of waiting) codes[i] = await run(group);
}
await Promise.all(Array.from({ length: AT_ONCE }, work));
const failed = GROUPS.filter((_, i) => codes[i] !== 0);
if (SKIPPED.length) console.log(`Skipped, because their addons are not in ${OFFICIAL_ADDONS}: ${SKIPPED.join(", ")}`);
console.log(failed.length ? `Failed: ${failed.join(", ")}` : "All passed");
process.exitCode = failed.length ? 1 : 0;
