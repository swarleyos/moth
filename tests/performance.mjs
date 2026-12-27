// Measures the release build: size, start, memory, idle work and terminal speed.
// Takes about a minute. Run it while the computer has little else to do.
import { execFileSync } from "node:child_process";
import { statSync, writeFileSync } from "node:fs";
import { basename, join } from "node:path";

import { home, launch, main, quit, sleep } from "./smoke/harness.mjs";

const STARTS = 5;
const IDLE_SECONDS = 15;
const LINES = 200_000;

const show = (name, value) => console.log(`${name.padEnd(34)} ${value}`);
const median = (values) => values.toSorted((a, b) => a - b)[Math.floor(values.length / 2)];
const mb = (bytes) => `${(bytes / 1024 / 1024).toFixed(1)} MB`;

/** Memory in bytes, and processor time in seconds, of MOTH and everything it started. */
function usage(pid) {
  const script = `
    $all = Get-CimInstance Win32_Process
    $ids = @(${pid})
    do { $count = $ids.Count; $ids = @($all | Where-Object { $_.ProcessId -in $ids -or $_.ParentProcessId -in $ids } | ForEach-Object ProcessId) } while ($ids.Count -gt $count)
    $ids = @($all | Where-Object { $_.ProcessId -in $ids -or ($_.CommandLine -like '*${basename(home)}*' -and $_.Name -eq 'msedgewebview2.exe') } | ForEach-Object ProcessId)
    $mine = $all | Where-Object ProcessId -in $ids
    $time = (($mine | Measure-Object -Sum KernelModeTime).Sum + ($mine | Measure-Object -Sum UserModeTime).Sum) / 1e7
    $memory = Get-CimInstance Win32_PerfRawData_PerfProc_Process | Where-Object IDProcess -in $ids
    $own = ($memory | Where-Object IDProcess -eq ${pid}).WorkingSetPrivate
    @{ time = $time; memory = ($memory | Measure-Object -Sum WorkingSetPrivate).Sum; own = $own; count = $ids.Count } | ConvertTo-Json`;
  return JSON.parse(execFileSync("powershell.exe", ["-NoProfile", "-Command", script], { encoding: "utf8" }));
}

await main(async () => {
  show("Program", mb(statSync("src-tauri/target/release/moth.exe").size));

  const starts = [];
  let moth;
  for (let i = 0; i < STARTS; i += 1) {
    if (moth) await quit(moth);
    const before = Date.now();
    moth = await launch();
    // When the page had drawn its first contents, by the page's own clock.
    await moth.holds("the first paint", `performance.getEntriesByName("first-contentful-paint").length > 0`);
    const painted = await moth.evaluate(
      `performance.timeOrigin + performance.getEntriesByName("first-contentful-paint")[0].startTime`,
    );
    starts.push(painted - before);
  }
  show("Start, first ever", `${Math.round(starts[0])} ms`);
  show(`Start, middle of ${STARTS - 1} more`, `${Math.round(median(starts.slice(1)))} ms`);

  await sleep(5000);
  const idle = usage(moth.child.pid);
  const from = Date.now();
  await sleep(IDLE_SECONDS * 1000);
  const later = usage(moth.child.pid);
  const share = ((later.time - idle.time) / ((Date.now() - from) / 1000)) * 100;
  show("Memory, MOTH's own process", mb(later.own));
  show("Memory, with its WebView2", `${mb(later.memory)} in ${later.count} processes`);
  show("Processor while idle", `${share.toFixed(2)} % of one core`);

  const text = Array.from({ length: LINES }, (_, i) => `${i} the quick brown fox jumps over the lazy dog\r\n`).join("");
  const file = join(home, "big.txt");
  writeFileSync(file, text);
  await moth.press("Ctrl+`");
  const screen = `[...document.querySelectorAll(".screen:not([hidden]) .xterm-rows > div")].map((r) => r.textContent.replaceAll("\\u00a0", " ")).join("\\n")`;
  await moth.holds("a prompt", `/>\\s*$/m.test(${screen})`);
  // The longest time that the page did not react while text poured in.
  await moth.evaluate(`window.worst = 0; { let last = performance.now(); setInterval(() => { const now = performance.now(); window.worst = Math.max(window.worst, now - last - 10); last = now; }, 10); }`);
  const begin = Date.now();
  await moth.type(`cmd /c "type ${file} & echo all-${"done"}"`);
  await moth.press("Enter");
  const deadline = Date.now() + 60_000;
  while (!(await moth.evaluate(`/^all-done/m.test(${screen})`))) {
    if (Date.now() > deadline) throw new Error("the terminal did not finish");
    await sleep(50);
  }
  const seconds = (Date.now() - begin) / 1000;
  show("Terminal", `${mb(text.length / seconds)} each second (${LINES} lines in ${seconds.toFixed(1)} s)`);
  show("Longest pause meanwhile", `${Math.round(await moth.evaluate("window.worst"))} ms`);
});
