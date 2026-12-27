import type { Listing } from "../stores/backend";

/** The most that are shown at once. */
export const SHOWN = 50;

/** Those that contain every word of the search, in name order. */
export function search(listings: readonly Listing[], query: string): Listing[] {
  const words = query.toLowerCase().split(/\s+/).filter(Boolean);
  return listings
    .filter(({ id, name, author, description }) => {
      const text = `${id} ${name} ${author} ${description}`.toLowerCase();
      return words.every((word) => text.includes(word));
    })
    .toSorted((a, b) => a.name.localeCompare(b.name));
}

/** Whether version `a` comes after `b`. Ignores anything after the three numbers. */
export function isNewer(a: string, b: string): boolean {
  const parts = (version: string) => version.split(/[-+]/)[0]!.split(".").map(Number);
  const [left, right] = [parts(a), parts(b)];
  const at = left.findIndex((number, i) => number !== right[i]);
  return at !== -1 && left[at]! > (right[at] ?? 0);
}
