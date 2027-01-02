const assert = require('node:assert/strict');
const { test } = require('node:test');
const { isSkinPng, isWorkerSkinPng } = require('../dist/core/skinPng.js');

function png(width, height, size = 24) {
  const bytes = Buffer.alloc(size);
  Buffer.from([0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a]).copy(bytes);
  bytes.write('IHDR', 12, 'ascii');
  bytes.writeUInt32BE(width, 16);
  bytes.writeUInt32BE(height, 20);
  return bytes;
}

test('Worker accepts supported skin dimensions but caps uploads at 512 KiB', () => {
  for (const [width, height] of [[64, 64], [64, 32], [128, 128]]) {
    assert.equal(isWorkerSkinPng(png(width, height)), true);
  }
  assert.equal(isWorkerSkinPng(png(128, 128, 512 * 1024)), true);
  assert.equal(isWorkerSkinPng(png(128, 128, 512 * 1024 + 1)), false);
  assert.equal(isWorkerSkinPng(png(128, 64)), false);
});

test('local offline skins keep their existing dimensions and size allowance', () => {
  assert.equal(isSkinPng(png(64, 32)), true);
  assert.equal(isSkinPng(png(128, 128)), false);
  assert.equal(isSkinPng(png(64, 64, 2 * 1024 * 1024 + 1)), false);
});
