/** Scores how well `query` matches `text`, or null if it does not. Higher is better. */
function scoreWord(query: string, text: string): number | null {
  const at = text.indexOf(query);
  if (at !== -1) return 100 + (at === 0 ? 50 : /\W/.test(text[at - 1]!) ? 25 : 0) - text.length / 100;

  // Otherwise the letters must appear in order: "tsb" finds "toggle sidebar".
  let score = 0;
  let from = 0;
  let previous = -2;
  for (const letter of query) {
    const found = text.indexOf(letter, from);
    if (found === -1) return null;
    if (found === previous + 1) score += 3;
    if (found === 0 || /\W/.test(text[found - 1]!)) score += 5;
    previous = found;
    from = found + 1;
  }
  return score - text.length / 100;
}

/** Filters and ranks items. Every word of the query must match. An empty query keeps them all. */
export function search<T>(items: readonly T[], query: string, textOf: (item: T) => string): T[] {
  const words = query.toLowerCase().split(/\s+/).filter(Boolean);
  if (words.length === 0) return [...items];
  return items
    .flatMap((item) => {
      const text = textOf(item).toLowerCase();
      let total = 0;
      for (const word of words) {
        const score = scoreWord(word, text);
        if (score === null) return [];
        total += score;
      }
      return [{ item, total }];
    })
    .sort((a, b) => b.total - a.total)
    .map(({ item }) => item);
}
