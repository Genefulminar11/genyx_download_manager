import http from 'node:http';
import fs from 'node:fs';
import path from 'node:path';
import os from 'node:os';
import { fileURLToPath } from 'node:url';
import { DownloadManager, probeUrl } from './src/downloader.js';

const __dirname = path.dirname(fileURLToPath(import.meta.url));
const PUBLIC_DIR = path.join(__dirname, 'public');
const PORT = parseInt(process.env.PORT || '3845', 10);
const DOWNLOAD_DIR =
  process.env.DOWNLOAD_DIR || path.join(os.homedir(), 'Downloads', 'AIO-Downloader');

const manager = new DownloadManager(DOWNLOAD_DIR);
const sseClients = new Set();

manager.on('update', (task) => broadcast('update', task));
manager.on('removed', (id) => broadcast('removed', { id }));

function broadcast(event, data) {
  const payload = `event: ${event}\ndata: ${JSON.stringify(data)}\n\n`;
  for (const res of sseClients) {
    res.write(payload);
  }
}

const MIME_TYPES = {
  '.html': 'text/html; charset=utf-8',
  '.css': 'text/css; charset=utf-8',
  '.js': 'application/javascript; charset=utf-8',
  '.json': 'application/json; charset=utf-8',
  '.svg': 'image/svg+xml',
  '.png': 'image/png'
};

function readJsonBody(req) {
  return new Promise((resolve, reject) => {
    let body = '';
    req.on('data', (chunk) => {
      body += chunk;
      if (body.length > 65536) {
        req.destroy();
        reject(new Error('Payload too large'));
      }
    });
    req.on('end', () => {
      try {
        resolve(body ? JSON.parse(body) : {});
      } catch {
        reject(new Error('Invalid JSON'));
      }
    });
    req.on('error', reject);
  });
}

function sendJson(res, status, data) {
  res.writeHead(status, { 'Content-Type': 'application/json; charset=utf-8' });
  res.end(JSON.stringify(data));
}

export function createServer() {
  return http.createServer(async (req, res) => {
    const reqUrl = new URL(req.url, `http://${req.headers.host || 'localhost'}`);
    const pathname = reqUrl.pathname;

    try {
      if (req.method === 'GET' && pathname === '/api/events') {
        res.writeHead(200, {
          'Content-Type': 'text/event-stream',
          'Cache-Control': 'no-cache',
          Connection: 'keep-alive'
        });
        res.write(`event: init\ndata: ${JSON.stringify(manager.list())}\n\n`);
        sseClients.add(res);
        req.on('close', () => sseClients.delete(res));
        return;
      }

      if (req.method === 'GET' && pathname === '/api/downloads') {
        return sendJson(res, 200, { downloadDir: DOWNLOAD_DIR, items: manager.list() });
      }

      if (req.method === 'POST' && pathname === '/api/probe') {
        const { url } = await readJsonBody(req);
        if (!url) return sendJson(res, 400, { error: 'URL is required' });
        const info = await probeUrl(url.trim());
        return sendJson(res, 200, info);
      }

      if (req.method === 'POST' && pathname === '/api/downloads') {
        const { url, filename, segments } = await readJsonBody(req);
        if (!url) return sendJson(res, 400, { error: 'URL is required' });
        const task = await manager.add(url.trim(), { filename, segments });
        return sendJson(res, 201, task);
      }

      const pauseMatch = pathname.match(/^\/api\/downloads\/([^/]+)\/pause$/);
      if (req.method === 'POST' && pauseMatch) {
        const task = manager.pause(pauseMatch[1]);
        return task ? sendJson(res, 200, task) : sendJson(res, 404, { error: 'Not found' });
      }

      const resumeMatch = pathname.match(/^\/api\/downloads\/([^/]+)\/resume$/);
      if (req.method === 'POST' && resumeMatch) {
        const task = manager.resume(resumeMatch[1]);
        return task ? sendJson(res, 200, task) : sendJson(res, 404, { error: 'Not found' });
      }

      const deleteMatch = pathname.match(/^\/api\/downloads\/([^/]+)$/);
      if (req.method === 'DELETE' && deleteMatch) {
        const ok = manager.cancel(deleteMatch[1]);
        return ok ? sendJson(res, 200, { ok: true }) : sendJson(res, 404, { error: 'Not found' });
      }

      // Static files
      const safePath = pathname === '/' ? '/index.html' : pathname;
      const filePath = path.join(PUBLIC_DIR, path.normalize(safePath));
      if (!filePath.startsWith(PUBLIC_DIR) || !fs.existsSync(filePath)) {
        res.writeHead(404);
        return res.end('Not found');
      }
      const ext = path.extname(filePath);
      res.writeHead(200, { 'Content-Type': MIME_TYPES[ext] || 'application/octet-stream' });
      fs.createReadStream(filePath).pipe(res);
    } catch (err) {
      sendJson(res, 500, { error: err.message || 'Server error' });
    }
  });
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  const server = createServer();
  server.listen(PORT, '0.0.0.0', () => {
    console.log(`AIO Downloader running at http://localhost:${PORT}`);
    console.log(`Saving downloads to: ${DOWNLOAD_DIR}`);
  });
}
