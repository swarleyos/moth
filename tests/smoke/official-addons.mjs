import { resolve } from "node:path";

/** The repository of official addons, next to this one unless MOTH_ADDONS says otherwise. */
export const OFFICIAL_ADDONS = resolve(process.env.MOTH_ADDONS ?? "../moth-addons");
