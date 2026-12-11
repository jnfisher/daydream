// The free indexes of a monster group (indexes.ts), with `npm test`.
import assert from 'node:assert/strict';
import { test } from 'node:test';
import { freeIndexes, INDEX_MAX, runSaid } from './indexes.ts';

test('the gaps between used indexes, the first free one, and every index past the highest', () => {
  assert.deepEqual(freeIndexes([1, 2, 5, 6, 7, 10, 2]), { gaps: [[3, 4], [8, 9]], above: 11, next: 3 });
  assert.deepEqual(freeIndexes([3]), { gaps: [[1, 2]], above: 4, next: 1 });
  // no gaps: the next is past the highest
  assert.deepEqual(freeIndexes([1, 2, 3]), { gaps: [], above: 4, next: 4 });
  // an empty group: everything from 1, and 0 (no index) is never counted or offered
  assert.deepEqual(freeIndexes([]), { gaps: [], above: 1, next: 1 });
  assert.deepEqual(freeIndexes([0, 0, 2]), { gaps: [[1, 1]], above: 3, next: 1 });
  // the field's top: nothing above it
  assert.equal(freeIndexes([INDEX_MAX]).above, INDEX_MAX + 1);
  assert.equal(runSaid([7, 7]), '7');
  assert.equal(runSaid([12, 14]), '12–14');
});
