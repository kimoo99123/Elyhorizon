const assert = require('node:assert/strict');
const { createServer } = require('node:http');
const { mkdtemp, readFile, rm } = require('node:fs/promises');
const { tmpdir } = require('node:os');
const { join } = require('node:path');
const { once } = require('node:events');
const { test } = require('node:test');
const { downloadFile } = require('../dist/core/http.js');

test('downloadFile reports received bytes and saves the complete response', async (t) => {
  const contents = Buffer.alloc(64 * 1024, 0x42);
  const server = createServer((_request, response) => {
    response.writeHead(200, { 'content-length': contents.length });
    response.write(contents.subarray(0, 32 * 1024));
    setTimeout(() => response.end(contents.subarray(32 * 1024)), 20);
  });
  server.listen(0, '127.0.0.1');
  await once(server, 'listening');
  const address = server.address();
  assert.ok(address && typeof address !== 'string');
  const directory = await mkdtemp(join(tmpdir(), 'king-client-download-'));
  t.after(async () => {
    server.closeAllConnections();
    await new Promise((resolve) => server.close(resolve));
    await rm(directory, { recursive: true, force: true });
  });

  const reports = [];
  const destination = join(directory, 'client.zip');
  await downloadFile({
    url: `http://127.0.0.1:${address.port}/client.zip`,
    path: destination,
    onProgress: (received, total) => reports.push([received, total]),
  });

  assert.deepEqual(await readFile(destination), contents);
  assert.deepEqual(reports.at(-1), [contents.length, contents.length]);
});
