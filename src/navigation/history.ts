/** Back and forward history, as in a browser. Values are never changed in place. */
export interface History {
  readonly entries: readonly string[];
  readonly index: number;
}

const MAX_ENTRIES = 100;

export const startHistory = (id: string): History => ({ entries: [id], index: 0 });

export const currentEntry = (history: History): string => history.entries[history.index]!;

export const canStep = (history: History, by: -1 | 1): boolean =>
  history.entries[history.index + by] !== undefined;

export const step = (history: History, by: -1 | 1): History =>
  canStep(history, by) ? { ...history, index: history.index + by } : history;

/** Opens a view, dropping any forward entries. Reopening the current view does nothing. */
export function visit(history: History, id: string): History {
  if (currentEntry(history) === id) return history;
  const entries = [...history.entries.slice(0, history.index + 1), id].slice(-MAX_ENTRIES);
  return { entries, index: entries.length - 1 };
}
