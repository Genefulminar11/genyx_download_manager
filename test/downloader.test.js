import test from 'node:test';
import assert from 'node:assert/strict';
import http from 'node:http';
import fs from 'node:fs';
import path from 'node:path';
import os from 'node:os';
import { createHash, randomBytes } from 'node:crypto';
import { probeUrl, DownloadManager } from '../src/downloader.js';

function startMockServer(payload) {
  return new Promise((resolve) => {
    const server = http.createServer((req, res) => {
      const range = req.headers.range;
      res.setHeader('Accept-Ranges', 'bytes');
      res.setHeader('Content-Type', 'video/mp4');
      res.setHeader('Content-Disposition', 'attachment; filename="sample-video.mp4"');

      if (req.method === 'HEAD') {
        res.setHeader('Content-Length', payload.length);
        res.writeHead(200);
        return res.end();
      }

      if (range) {
        const match = range.match(/bytes=(\d+)-(\d*)/);
        const start = parseInt(match[1], 10);
        const end = match[2] ? parseInt(match[2], 10) : payload.length - 1;
        res.setHeader('Content-Range', `bytes ${start}-${end}/${payload.length}`);
        res.setHeader('Content-Length', end - start + 1);
        res.writeHead(206);
        return res.end(payload.subarray(start, end + 1));
      }

      res.setHeader('Content-Length', payload.length);
      res.writeHead(200);
      res.end(payload);
    });

    server.listen(0, '127.0.0.1', () => {
      const { port } = server.address();
      resolve({ server, url: `http://127.0.0.1:${port}/video` });
    });
  });
}

test('probeUrl and 8-segment IDM download match exact SHA-256', async () => {
  const payload = randomBytes(512 * 1024); // 512 KB
  const expectedHash = createHash('sha256').update(payload).digest('hex');
  const { server, url } = await startMockServer(payload);
  const tmpDir = fs.mkdtempSync(path.join(os.tmpdir(), 'aio-dl-test-'));

  try {
    const info = await probeUrl(url);
    assert.equal(info.filename, 'sample-video.mp4');
    assert.equal(info.category, 'video');
    assert.equal(info.size, payload.length);
    assert.equal(info.supportsRanges, true);

    const manager = new DownloadManager(tmpDir);
    const completed = new Promise((resolve, reject) => {
      manager.on('update', (t) => {
        if (t.status === 'completed') resolve(t);
        if (t.status === 'error') reject(new Error(t.error));
      });
    });

    const task = await manager.add(url, { segments: 8 });
    assert.equal(task.segments.length, 8);

    const doneTask = await completed;
    assert.equal(doneTask.downloaded, payload.length);

    const actualBuf = fs.readFileSync(doneTask.destPath);
    const actualHash = createHash('sha256').update(actualBuf).digest('hex');
    assert.equal(actualHash, expectedHash);
  } finally {
    server.close();
    fs.rmSync(tmpDir, { recursive: true, force: true });
  }
});
