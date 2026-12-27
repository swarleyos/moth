import type { Addon, Contribution } from "../stores/backend";

export type ViewId = "home" | "settings" | "keybinds" | "addons" | "about" | "customize";

/** `Shell.svelte` matches these to components. This file is only data, so anything can import it. */
export interface View {
  id: string;
  title: string;
  summary: string;
  defaultKeys: readonly string[];
  /** The view it is a part of. It is then reached from there, and not listed on its own. */
  parent?: ViewId;
  /** Set when the view is an addon's tab. */
  source?: { addon: Addon; tab: Contribution };
}

/** MOTH's own views. `navigation.views` has the addons' too. */
export const VIEWS: readonly (View & { id: ViewId })[] = [
  {
    id: "home",
    title: "Home",
    summary: "Where you can go and how to get there",
    defaultKeys: ["Ctrl+1"],
  },
  {
    id: "settings",
    title: "Settings",
    summary: "Everything you can change in MOTH",
    defaultKeys: ["Ctrl+2", "Ctrl+,"],
  },
  {
    id: "keybinds",
    title: "Keybinds",
    summary: "Every action and its shortcuts",
    defaultKeys: ["Ctrl+3", "F1"],
  },
  {
    id: "addons",
    title: "Addons",
    summary: "Install addons and choose what they may do",
    defaultKeys: ["Ctrl+4"],
  },
  {
    id: "about",
    title: "About",
    summary: "Version and where your files are",
    defaultKeys: ["Ctrl+5"],
  },
  {
    id: "customize",
    title: "Personalisation",
    summary: "Workspaces, themes, profiles and the sidebar",
    defaultKeys: [],
    parent: "settings",
  },
];
