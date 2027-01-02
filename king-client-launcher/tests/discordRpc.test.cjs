const assert = require('node:assert/strict');
const { test } = require('node:test');

test('does not use another Discord application when King Client has no app ID', () => {
  const { discordApplicationId } = require('../dist/main/discordConfig.js');
  assert.equal(discordApplicationId(undefined), null);
  assert.equal(discordApplicationId('  '), null);
  assert.equal(discordApplicationId('king-client-app-id'), 'king-client-app-id');
});
