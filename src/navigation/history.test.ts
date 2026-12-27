import { expect, it } from "vitest";

import { canStep, currentEntry, startHistory, step, visit } from "./history";

it("goes back and forward", () => {
  const history = visit(visit(startHistory("a"), "b"), "c");
  const back = step(step(history, -1), -1);
  expect(currentEntry(back)).toBe("a");
  expect(canStep(back, -1)).toBe(false);
  expect(step(back, -1)).toBe(back);
  expect(currentEntry(step(back, 1))).toBe("b");
});

it("drops forward entries on a new visit", () => {
  const history = visit(step(visit(startHistory("a"), "b"), -1), "c");
  expect(history.entries).toEqual(["a", "c"]);
  expect(canStep(history, 1)).toBe(false);
});

it("ignores reopening the current view and stays bounded", () => {
  let history = startHistory("a");
  expect(visit(history, "a")).toBe(history);
  for (let i = 0; i < 500; i++) history = visit(history, String(i));
  expect(history.entries).toHaveLength(100);
  expect(currentEntry(history)).toBe("499");
});
