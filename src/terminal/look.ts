import type { ITheme } from "@xterm/xterm";

import type { Settings, Theme } from "../stores/backend";
import { fontStack } from "../themes/variables";

/** xterm.js's colours for a theme. */
export function terminalColors({ colors, terminal }: Theme): ITheme {
  const { background, foreground, cursor, selection, ...ansi } = terminal;
  const back = background ?? colors.background;
  const camelCase = (key: string) => key.replace(/_(\w)/g, (_, letter: string) => letter.toUpperCase());
  return {
    ...Object.fromEntries(Object.entries(ansi).map(([key, color]) => [camelCase(key), color])),
    background: back,
    foreground: foreground ?? colors.foreground,
    cursor: cursor ?? colors.accent,
    cursorAccent: back,
    selectionBackground: selection ?? colors.background_selected,
  };
}

/** The terminal's own font, else the interface's, else the theme's. */
export function terminalFont(theme: Theme, { terminal, interface: ui }: Settings): string {
  const chosen = (terminal.font_family || ui.font_family).replace(/["\\]/g, "");
  return fontStack([...(chosen ? [chosen] : []), ...theme.typography.font_families]);
}

/** A tab title. Shells often report their full path, where the name is enough. */
export function shortTitle(title: string): string {
  const program = /([^\\/]+)\.exe$/i.exec(title.trim());
  return program?.[1] ?? title.trim();
}
