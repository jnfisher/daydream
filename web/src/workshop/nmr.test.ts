import assert from 'node:assert/strict';
import { test } from 'node:test';
import { exportName } from './nmr.ts';

test("the export is named for the world and the day", () => {
  const day = new Date(2026, 11, 7);
  assert.equal(exportName('Stock 1.11p', day, 'mdb'), 'Stock-1.11p-2026-12-07.mdb');
  assert.equal(exportName('  My BBS: realm/1 ', day, 'json'), 'My-BBS-realm-1-2026-12-07.json');
  assert.equal(exportName('', day, 'json'), 'world-2026-12-07.json');
  assert.equal(exportName('***', day, 'mdb'), 'world-2026-12-07.mdb');
});
