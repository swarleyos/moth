import type { Permission } from "../stores/backend";

/** What each permission lets an addon do. */
export const PERMISSIONS: Record<Permission, string> = {
  notifications: "Show messages in the corner of the window",
  "clipboard.read": "Read what you have copied, in any program, whenever the addon runs",
  "clipboard.write": "Replace what you have copied",
  "files.list": "See the names of files in folders you choose for it in Settings",
  "audio.play": "Play sound files from those folders",
  "images.convert": "Convert images in those folders, and save the new files in them. It cannot change or replace a file",
  "mouse.click": "Click the mouse wherever the pointer is, which can press buttons in other programs, but not in MOTH",
  "programs.open": "See which programs are installed, and open one right after you press something in the addon",
  "shortcuts.global": "Let its shortcuts work while you use other programs",
};
