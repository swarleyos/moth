import { expect, it } from "vitest";

import type { Listing } from "../stores/backend";
import { isNewer, search } from "./directory";

const listing = (id: string, name: string, description: string) => ({ id, name, author: "Ann", description }) as Listing;

it("finds addons by every word, wherever it is", () => {
  const all = [listing("b.lamp", "Lamp", "A light"), listing("a.clock", "Clock", "Shows the time and a light")];
  const ids = (query: string) => search(all, query).map(({ id }) => id);
  expect(ids("")).toEqual(["a.clock", "b.lamp"]);
  expect(ids("LIGHT")).toEqual(["a.clock", "b.lamp"]);
  expect(ids(" ann  light time")).toEqual(["a.clock"]);
  expect(ids("b.lamp")).toEqual(["b.lamp"]);
  expect(ids("lamp time")).toEqual([]);
});

it("compares versions by number", () => {
  expect(isNewer("1.10.0", "1.9.9")).toBe(true);
  expect(isNewer("2.0.0", "1.9.9")).toBe(true);
  expect(isNewer("1.9.9", "1.10.0")).toBe(false);
  expect(isNewer("1.0.0", "1.0.0")).toBe(false);
});
