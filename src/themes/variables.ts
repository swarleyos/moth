import type { Theme } from "../stores/backend";

const cssName = (key: string) => `--${key.replaceAll("_", "-")}`;

/** Names that mean something to CSS only when they are not in quotes. */
const GENERIC_FONTS = new Set(["monospace", "serif", "sans-serif", "system-ui", "ui-monospace"]);

export const fontStack = (families: readonly string[]): string =>
  families.map((family) => (GENERIC_FONTS.has(family) ? family : `"${family}"`)).join(", ");

/** The CSS variables for a theme. The backend has already checked every value. */
export function themeVariables({ colors, typography, components }: Theme): Record<string, string> {
  return {
    ...Object.fromEntries(Object.entries(colors).map(([key, color]) => [cssName(key), color])),
    "--theme-font": fontStack(typography.font_families),
    "--line-height": String(typography.line_height),
    "--spacing": String(components.spacing),
    "--border-width": `${components.border_width}px`,
    "--border-radius": `${components.border_radius}px`,
    "--focus-width": `${components.focus_width}px`,
  };
}
