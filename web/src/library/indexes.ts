// The free indexes of a monster group: the Index numbers no monster of the group has, so a
// new monster can take one without sharing (a room spawning a range of indexes picks among the
// monsters on them). NMR builders kept a list for this by hand (BNR's monster index list).

/** A monster's Index is an Integer field. */
export const INDEX_MAX = 32767;

export interface FreeIndexes {
  /** Free runs between 1 and the highest index used, as [from, to]. */
  gaps: [number, number][];
  /** The first index past the highest used: every index from it up is free. */
  above: number;
  /** The lowest free index. */
  next: number;
}

/** The free indexes of a group whose monsters have `used` (0 is no index, and never offered). */
export function freeIndexes(used: Iterable<number>): FreeIndexes {
  const taken = [...new Set([...used].filter((n) => n > 0 && n <= INDEX_MAX))].sort((a, b) => a - b);
  const gaps: [number, number][] = [];
  let at = 1;
  for (const n of taken) {
    if (n > at) gaps.push([at, n - 1]);
    at = n + 1;
  }
  const above = Math.min(at, INDEX_MAX + 1);
  return { gaps, above, next: gaps[0]?.[0] ?? above };
}

/** A run for a sentence: `7`, `12–14`. */
export const runSaid = ([a, b]: [number, number]) => (a === b ? `${a}` : `${a}–${b}`);
