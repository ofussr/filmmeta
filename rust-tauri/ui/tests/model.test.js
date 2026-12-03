import test from 'node:test';
import assert from 'node:assert/strict';
import { basename, mergePaths, complete, selectedEntry, visibleFields } from '../model.js';

test('merges repeated paths without losing previous values or selection', () => {
  const previous = { path: 'a.jpg', state: 'ready', data: { values: { 'film.name': 'HP5' } } };
  const entries = mergePaths([previous], ['a.jpg', 'b.tif', 'b.tif']);
  assert.equal(entries.length, 2);
  assert.equal(selectedEntry(entries, 'a.jpg'), previous);
  assert.equal(selectedEntry(entries, 'removed.jpg'), null);
  assert.equal(entries[1].state, 'pending');
});
test('a failed reread removes old metadata', () => {
  const result = complete({ path: 'broken.tif', data: { values: { 'film.name': 'old' } } }, null, 'Invalid TIFF');
  assert.equal(result.data, null);
  assert.equal(result.state, 'error');
  assert.equal(result.error, 'Invalid TIFF');
});
test('field visibility and path names work on both operating systems', () => {
  const fields = [{ id: 'a', defaultVisible: true }, { id: 'b', defaultVisible: false }];
  assert.deepEqual(visibleFields(fields, false), [fields[0]]);
  assert.deepEqual(visibleFields(fields, true), fields);
  assert.equal(basename('C:\\Фото\\кадр 01.jpg'), 'кадр 01.jpg');
  assert.equal(basename('/home/Фото/кадр 01.tif'), 'кадр 01.tif');
});
