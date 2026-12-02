// A room's description: the seven lines players read when they look (Rooms `Desc 0` to `Desc 6`).
// The map's Select and Paint and the room card's shared-description editor share these.

/** The Rooms columns of a description's lines. */
export const DESC_COLUMNS = Array.from({ length: 7 }, (_, i) => `Desc ${i}`);

/** The longest line of a description (the columns hold 71 bytes, the last a NUL). */
export const DESC_LINE_MAX = 70;

/** A description typed as text, as its seven lines (cut at the longest line; more lines are dropped). */
export function descLines(text: string): string[] {
  const lines = text.replace(/\r/g, '').split('\n').map((l) => l.replace(/\s+$/, '').slice(0, DESC_LINE_MAX));
  while (lines.length && !lines.at(-1)!.trim()) lines.pop();
  return DESC_COLUMNS.map((_, i) => lines[i] ?? '');
}

/** A description's lines as one text for a box: the blank lines at its end left out. */
export const descText = (lines: readonly string[]): string => descLines(lines.join('\n')).join('\n').replace(/\n+$/, '');

/** What is wrong with a description typed, if anything. */
export function descProblem(text: string): string {
  const lines = text.replace(/\r/g, '').replace(/\s+$/, '').split('\n');
  if (lines.length > DESC_COLUMNS.length) return `A description has at most ${DESC_COLUMNS.length} lines.`;
  const long = lines.findIndex((l) => l.replace(/\s+$/, '').length > DESC_LINE_MAX);
  return long < 0 ? '' : `Line ${long + 1} is over ${DESC_LINE_MAX} letters.`;
}
