export type Position = "left" | "right" | "bottom";
export type PanelId = "sidebar" | "terminal" | "shortcuts";

export interface PanelInfo {
  id: PanelId;
  title: string;
  /** Where layout.toml keeps the panel, and what it calls the panel's size there. */
  key: string;
  sizeKey: "width" | "size";
  positions: readonly Position[];
}

/** Everything that docks around the main area. Components are matched up in Shell.svelte. */
export const PANELS: readonly PanelInfo[] = [
  { id: "sidebar", title: "Sidebar", key: "sidebar", sizeKey: "width", positions: ["left", "right"] },
  {
    id: "terminal",
    title: "Terminal panel",
    key: "panels.terminal",
    sizeKey: "size",
    positions: ["bottom", "left", "right"],
  },
  {
    id: "shortcuts",
    title: "Shortcuts panel",
    key: "panels.shortcuts",
    sizeKey: "size",
    positions: ["bottom", "left", "right"],
  },
];

export const panelInfo = (id: PanelId): PanelInfo => PANELS.find((panel) => panel.id === id)!;
