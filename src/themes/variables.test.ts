import { expect, it } from "vitest";

import { themeVariables } from "./variables";

it("turns a theme into CSS variables", () => {
  const variables = themeVariables({
    id: "x", built_in: false, name: "X", author: "", description: "", appearance: "dark",
    colors: { background_raised: "#123456" },
    typography: { font_families: ["Fira Code", "monospace"], line_height: 1.4 },
    terminal: { background: null, foreground: null, cursor: null, selection: null },
    components: { spacing: 1.5, border_width: 2, border_radius: 0, focus_width: 3 },
  });
  expect(variables).toEqual({
    "--background-raised": "#123456",
    "--theme-font": '"Fira Code", monospace',
    "--line-height": "1.4",
    "--spacing": "1.5",
    "--border-width": "2px",
    "--border-radius": "0px",
    "--focus-width": "3px",
  });
});
