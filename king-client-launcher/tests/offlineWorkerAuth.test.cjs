const assert = require('node:assert/strict');
const { test } = require('node:test');
const { signInOfflineWorker } = require('../dist/core/offlineWorkerAuth.js');

test('persists a registration key before retrying for a session', async () => {
  const requests = [];
  const saved = [];
  let savedAtRetry = [];
  const auth = await signInOfflineWorker(
    'Player',
    undefined,
    async (body) => {
      requests.push(body);
      if (requests.length === 2) savedAtRetry = saved.slice();
      return requests.length === 1 ? { key: 'worker-key' } : { session: 'session-token' };
    },
    (key) => saved.push(key),
  );

  assert.deepEqual(requests, [{ name: 'Player' }, { name: 'Player', key: 'worker-key' }]);
  assert.deepEqual(savedAtRetry, ['worker-key']);
  assert.deepEqual(saved, ['worker-key']);
  assert.deepEqual(auth, { session: 'session-token', expiresIn: 3600 });
});

test('saves a rotated key returned with an existing session', async () => {
  const requests = [];
  const saved = [];
  const auth = await signInOfflineWorker(
    'Player',
    'old-key',
    async (body) => {
      requests.push(body);
      return { session: 'session-token', key: 'new-key', expires_in: 120 };
    },
    (key) => saved.push(key),
  );

  assert.deepEqual(requests, [{ name: 'Player', key: 'old-key' }]);
  assert.deepEqual(saved, ['new-key']);
  assert.deepEqual(auth, { session: 'session-token', expiresIn: 120 });
});

test('does not invent a session when the Worker returns neither a key nor a session', async () => {
  const saved = [];
  await assert.rejects(
    signInOfflineWorker('Player', undefined, async () => ({}), (key) => saved.push(key)),
    /returned no session/,
  );
  assert.deepEqual(saved, []);
});
