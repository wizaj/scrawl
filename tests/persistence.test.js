import test from 'node:test';
import assert from 'node:assert/strict';
import { createSaveController, formatStorageError } from '../src/lib/persistence.js';

test('formatStorageError formats structured Rust StorageError objects cleanly', () => {
  assert.equal(
    formatStorageError({
      code: 'WRITE_FAILED',
      message: 'Access is denied',
      path: 'C:\\Users\\test\\.scrawl\\content.txt',
    }),
    'Access is denied (C:\\Users\\test\\.scrawl\\content.txt)'
  );
  assert.equal(formatStorageError('disk full'), 'disk full');
});

test('createSaveController debounces edits, serializes overlapping writes, and flushes cleanly', async () => {
  const writes = [];
  let releaseFirst;

  const controller = createSaveController({
    debounceMs: 20,
    write: (content) => {
      writes.push(content);
      if (writes.length === 1) {
        return new Promise((resolve) => {
          releaseFirst = resolve;
        });
      }
      return Promise.resolve();
    },
  });

  controller.seed('initial');
  assert.equal(controller.hasUnsavedChanges(), false);

  controller.schedule('v1');
  controller.schedule('v2');
  assert.equal(controller.hasUnsavedChanges(), true);

  // Flush starts writing v2 immediately
  const flushPromise = controller.flush();
  // An edit arrives while v2 is still in flight
  controller.schedule('v3');
  releaseFirst();

  const res = await flushPromise;
  assert.deepEqual(res, { ok: true });
  assert.deepEqual(writes, ['v2', 'v3']);
  assert.equal(controller.hasUnsavedChanges(), false);
  controller.dispose();
});

test('createSaveController surfaces write errors and recovers on retry', async () => {
  let shouldFail = true;
  const states = [];
  const written = [];

  const controller = createSaveController({
    debounceMs: 10,
    onStateChange: (s) => states.push(s),
    write: async (content) => {
      if (shouldFail) {
        throw { code: 'WRITE_FAILED', message: 'Permission denied', path: 'content.txt' };
      }
      written.push(content);
    },
  });

  controller.schedule('important note');
  const failed = await controller.flush();
  assert.equal(failed.ok, false);
  assert.match(failed.error, /Permission denied/);
  assert.equal(controller.hasUnsavedChanges(), true);
  assert.equal(states.at(-1).status, 'error');

  shouldFail = false;
  const recovered = await controller.retry();
  assert.deepEqual(recovered, { ok: true });
  assert.deepEqual(written, ['important note']);
  assert.equal(controller.hasUnsavedChanges(), false);
  assert.equal(states.at(-1).status, 'saved');
  controller.dispose();
});
