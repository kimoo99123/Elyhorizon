const assert = require('node:assert/strict');
const { test } = require('node:test');
const { buildDiscordActivity } = require('../dist/main/discordActivity.js');

test('launcher presence identifies King Client and the selected player', () => {
  const activity = buildDiscordActivity(false, 'Alex', 0, 'en');
  assert.equal(activity.details, 'In launcher menus');
  assert.equal(activity.state, 'Player: Alex');
  assert.equal(activity.assets.large_image, 'kingclient');
  assert.equal(activity.assets.large_text, 'King Client');
  assert.equal('timestamps' in activity, false);
});

test('in-game presence keeps the player name and records the game start', () => {
  const activity = buildDiscordActivity(true, 'Alex', 123, 'en');
  assert.equal(activity.details, 'In Game');
  assert.equal(activity.state, 'Player: Alex');
  assert.deepEqual(activity.timestamps, { start: 123 });
});
