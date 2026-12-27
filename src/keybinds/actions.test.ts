import { expect, it } from "vitest";

import { ACTIONS } from "./actions";
import { createKeymap } from "./keymap";

it("ships defaults that are valid, unique and free of conflicts", () => {
  const map = createKeymap(ACTIONS, {});
  expect(map.problems).toEqual([]);
  expect(map.conflicts).toEqual([]);
  expect(new Set(ACTIONS.map((action) => action.id)).size).toBe(ACTIONS.length);
});
