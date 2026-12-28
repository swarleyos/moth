// The Converter addon, with images made here.
import assert from "node:assert/strict";
import { existsSync, mkdirSync, readFileSync, readdirSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { crc32, deflateSync } from "node:zlib";

import { addonTools } from "./addon-tools.mjs";
import { home, launch, main, quit, readConfig, test, until } from "./harness.mjs";
import { OFFICIAL_ADDONS } from "./official-addons.mjs";

const folder = join(home, "my images");
const output = join(home, "converted");

/** A square of one colour. */
function png(side) {
  const chunk = (type, data) => {
    const body = Buffer.concat([Buffer.from(type), data]);
    const [length, sum] = [Buffer.alloc(4), Buffer.alloc(4)];
    length.writeUInt32BE(data.length);
    sum.writeUInt32BE(crc32(body));
    return Buffer.concat([length, body, sum]);
  };
  const head = Buffer.alloc(13);
  head.writeUInt32BE(side, 0);
  head.writeUInt32BE(side, 4);
  head.set([8, 2], 8);
  const rows = Buffer.alloc((side * 3 + 1) * side, 200);
  for (let y = 0; y < side; y++) rows[y * (side * 3 + 1)] = 0;
  return Buffer.concat([Buffer.from("\x89PNG\r\n\x1a\n", "latin1"), chunk("IHDR", head), chunk("IDAT", deflateSync(rows)), chunk("IEND", Buffer.alloc(0))]);
}
const isJpeg = (path) => readFileSync(path).subarray(0, 3).equals(Buffer.from([0xff, 0xd8, 0xff]));

await main(async () => {
  mkdirSync(join(folder, "Trip"), { recursive: true });
  mkdirSync(output);
  writeFileSync(join(folder, "a.png"), png(64));
  writeFileSync(join(folder, "Trip", "b.png"), png(64));
  writeFileSync(join(folder, "broken.png"), "not an image");
  writeFileSync(join(folder, "notes.txt"), "not listed");
  let moth = await launch();
  const { text, activate, palette, install, permit } = addonTools(() => moth);
  const row = (id) => `[...document.querySelectorAll("main [data-item]")].find((i) => i.dataset.item === ${JSON.stringify(id)})`;
  const items = () => moth.evaluate(`[...document.querySelectorAll("main [data-item]")].map((i) => i.dataset.item)`);
  const open = () => palette("Converter: Open");
  const says = (id, words) => moth.holds(`${id}: ${words}`, `${row(id)}?.innerText.includes(${JSON.stringify(words)}) ?? false`);
  const press = async (id, key) => {
    await moth.holds(`row ${id}`, `${row(id)} !== undefined`);
    await moth.evaluate(`${row(id)}.focus()`);
    await moth.press(key);
  };
  const format = async (value) => {
    await moth.evaluate(`{ const s = document.querySelector("main select"); s.value = "${value}"; s.dispatchEvent(new Event("change", { bubbles: true })); }`);
  };
  const setFolder = async (key, path) => {
    await moth.view("Settings");
    await moth.holds("field focused", `document.activeElement.id === "addon.converter.${key}"`);
    await moth.type(path);
    await moth.press("Enter");
    await until("saved", () => readConfig("addons.toml").includes(path.split(/[\\/]/).at(-1)));
  };

  await test("finds images only in the chosen folder, once that is allowed", async () => {
    await install(join(OFFICIAL_ADDONS, "converter"));
    await open();
    await text("Choose the folder your images are in");
    await activate("Choose folder");
    await setFolder("folder", folder);
    await open();
    await text(`the user has not allowed "files.list"`);
    await permit("converter", "files.list", true);
    await open();
    await activate("Look for new files");
    await text("3 images, 0 chosen");
    assert.deepEqual(await items(), ["a.png", "broken.png", "Trip/b.png"]);
  });
  await test("cannot convert until that is allowed", async () => {
    await activate("Choose all");
    await activate("Convert 3 images to JPEG");
    await text(`the user has not allowed "images.convert"`);
    await text("Stopped: 0 images converted");
    assert.deepEqual(readdirSync(folder).sort(), ["Trip", "a.png", "broken.png", "notes.txt"]);
    await permit("converter", "images.convert", true);
    await open();
  });
  await test("converts what was chosen by keyboard, and goes on after a broken file", async () => {
    await activate("Choose none");
    for (const id of ["a.png", "broken.png", "Trip/b.png"]) {
      await press(id, "Enter");
      await says(id, "chosen");
    }
    await moth.shot("converter");
    await activate("Convert 3 images to JPEG");
    await text("Done: 2 images converted, 1 could not be");
    await says("a.png", "saved as a.jpg");
    await says("broken.png", "not a supported image");
    assert.ok(isJpeg(join(folder, "a.jpg")) && isJpeg(join(folder, "Trip", "b.jpg")));
    assert.ok(readFileSync(join(folder, "a.png")).equals(png(64)));
    await moth.shot("converter-done");
  });
  await test("converts one from its menu, and never replaces a file", async () => {
    await press("a.png", "M");
    await moth.holds("menu", `document.querySelector("dialog") !== null`);
    await moth.press("Enter");
    await says("a.png", "saved as a (2).jpg");
    assert.ok(isJpeg(join(folder, "a (2).jpg")));
  });
  await test("saves in another folder, and leaves out images already in the format", async () => {
    await activate("Save somewhere else");
    await setFolder("output", output);
    await open();
    await text("Saves in");
    await activate("Look for new files");
    await text("6 images");
    await format("webp");
    await moth.holds("no quality", `!document.querySelector("main").innerText.includes("Quality")`);
    await activate("Choose none");
    await press("a.jpg", "Enter");
    await activate("Convert 1 image to WebP");
    await says("a.jpg", "saved as a.webp");
    assert.equal(readFileSync(join(output, "a.webp")).subarray(8, 12).toString(), "WEBP");
    assert.ok(!existsSync(join(folder, "a.webp")));
    await format("jpg");
    await press("Trip/b.jpg", "Enter");
    await says("Trip/b.jpg", "already JPEG");
    await text("Choose the images to convert");
    await format("webp");
    await activate("Choose none");
  });
  await test("shows progress, stays responsive and stops when asked", async () => {
    const big = png(3000);
    for (let i = 0; i < 12; i++) writeFileSync(join(folder, `big ${i}.png`), big);
    await format("gif");
    await activate("Look for new files");
    await text("18 images");
    await activate("Choose all");
    await activate("Convert 18 images to GIF");
    await text("Converting ");
    await activate("Stop");
    await text("Stopped: ");
    const done = readdirSync(output).filter((name) => name.endsWith(".gif")).length;
    assert.ok(done > 0 && done < 18, `${done} of 18 were converted before it stopped`);
    assert.ok(readdirSync(output).every((name) => !name.startsWith(".")));
  });
  await test("remembers its format after a restart, and logs no errors", async () => {
    const check = () => {
      assert.deepEqual(moth.requests.filter((url) => !/^(https?:\/\/(tauri|ipc)\.localhost\/|ipc:|data:)/.test(url)), []);
      assert.deepEqual(moth.errors, []);
    };
    check();
    await quit(moth);
    moth = await launch();
    await open();
    await moth.holds("GIF", `document.querySelector("main select")?.value === "gif"`);
    check();
  });
});
