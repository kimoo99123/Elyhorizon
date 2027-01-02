const assert = require('node:assert/strict');
const { test } = require('node:test');
const { serializeSession } = require('../dist/core/launch.js');

test('native client session handoff contains the Microsoft identity and token', () => {
  const session = {
    name: 'Alex',
    uuid: '00000000000000000000000000000001',
    accessToken: 'test-token',
    xuid: '1234',
    userType: 'msa',
  };

  assert.deepEqual(JSON.parse(serializeSession(session)), {
    name: 'Alex',
    uuid: '00000000000000000000000000000001',
    access_token: 'test-token',
    xuid: '1234',
    user_type: 'msa',
  });
});
