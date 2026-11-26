import http from 'node:http';
import https from 'node:https';
import fs from 'node:fs';
import path from 'node:path';
import { EventEmitter } from 'node:events';
import { randomUUID } from 'node:crypto';

const DEFAULT_HEADERS = {
  'User-Agent': 'AIO-Downloader/1.0 (Cross-Platform; IDM-Engine)',
  'Accept': '*/*'
};

const CATEGORY_MAP = [
  { cat: 'video', match: /^video\//i, exts: /\.(mp4|mkv|webm|avi|mov|flv|m4v|3gp)$/i },
  { cat: 'audio', match: /^audio\//i, exts: /\.(mp3|wav|flac|aac|ogg|m4a|opus)$/i },
  { cat: 'image', match: /^image\//i, exts: /\.(png|jpe?g|gif|webp|svg|bmp|ico|avif)$/i },
  { cat: 'archive', match: /(zip|rar|7z|tar|gzip|x-bzip|x-xz|compressed)/i, exts: /\.(zip|rar|7z|tar|gz|bz2|xz|iso)$/i },
  { cat: 'software', match: /(android\.package-archive|x-msdownload|x-executable|x-apple-diskimage|x-deb|x-rpm)/i, exts: /\.(apk|exe|msi|dmg|deb|rpm|appimage|bin)$/i },
  { cat: 'document', match: /(pdf|msword|officedocument|text\/plain|csv|json|xml)/i, exts: /\.(pdf|docx?|xlsx?|pptx?|txt|csv|json|xml|md|epub)$/i },
  { cat: 'webpage', match: /^text\/html/i, exts: /\.(html?|php|asp|jsp)$/i }
];

export function detectCategory(contentType = '', filename = '') {
  for (const entry of CATEGORY_MAP) {
    if (entry.match.test(contentType) || entry.exts.test(filename)) {
      return entry.cat;
    }
  }
  return 'other';
}

export function extractFilename(headers, finalUrl) {
  const disp = headers['content-disposition'] || '';
  const utf8Match = disp.match(/filename\*\s*=\s*(?:UTF-8''|utf-8'')([^;\r\n]+)/i);
  if (utf8Match) {
    try {
      return sanitizeFilename(decodeURIComponent(utf8Match[1].trim().replace(/^["']|["']$/g, '')));
    } catch { /* ignore */ }
  }
  const plainMatch = disp.match(/filename\s*=\s*["']?([^"';\r\n]+)["']?/i);
  if (plainMatch) {
    return sanitizeFilename(plainMatch[1].trim());
  }
  try {
    const u = new URL(finalUrl);
    const base = path.basename(decodeURIComponent(u.pathname));
    if (base && base !== '/' && base.includes('.')) {
      return sanitizeFilename(base);
    }
    if (base && base !== '/') {
      return sanitizeFilename(base);
    }
  } catch { /* ignore */ }
  return `download_${Date.now()}`;
}

function sanitizeFilename(name) {
  return name.replace(/[<>:"/\\|?*\x00-\x1F]/g, '_').slice(0, 200) || `download_${Date.now()}`;
}

function requestWithRedirects(targetUrl, options = {}, maxRedirects = 5) {
  return new Promise((resolve, reject) => {
    let parsed;
    try {
      parsed = new URL(targetUrl);
    } catch {
      return reject(new Error('Invalid URL'));
    }
    const client = parsed.protocol === 'https:' ? https : http;
    const req = client.request(
      parsed,
      {
        method: options.method || 'GET',
        headers: { ...DEFAULT_HEADERS, ...(options.headers || {}) },
        timeout: options.timeout || 15000
      },
      (res) => {
        if (res.statusCode >= 300 && res.statusCode < 400 && res.headers.location && maxRedirects > 0) {
          res.resume();
          const nextUrl = new URL(res.headers.location, targetUrl).toString();
          return resolve(requestWithRedirects(nextUrl, options, maxRedirects - 1));
        }
        resolve({ res, finalUrl: targetUrl });
      }
    );
    req.on('timeout', () => {
      req.destroy(new Error('Request timed out'));
    });
    req.on('error', reject);
    req.end();
  });
}

export async function probeUrl(targetUrl) {
  let result;
  try {
    result = await requestWithRedirects(targetUrl, { method: 'HEAD' });
    result.res.resume();
    if (result.res.statusCode === 405 || result.res.statusCode === 501 || !result.res.headers['content-length']) {
      const rangeAttempt = await requestWithRedirects(result.finalUrl, {
        method: 'GET',
        headers: { Range: 'bytes=0-0' }
      });
      rangeAttempt.res.destroy();
      if (rangeAttempt.res.statusCode === 206 || rangeAttempt.res.statusCode === 200) {
        result = rangeAttempt;
      }
    }
  } catch {
    const fallback = await requestWithRedirects(targetUrl, {
      method: 'GET',
      headers: { Range: 'bytes=0-0' }
    });
    fallback.res.destroy();
    result = fallback;
  }

  const { res, finalUrl } = result;
  if (res.statusCode >= 400) {
    throw new Error(`Server responded with HTTP ${res.statusCode}`);
  }

  const headers = res.headers;
  const contentType = (headers['content-type'] || 'application/octet-stream').split(';')[0].trim();
  const filename = extractFilename(headers, finalUrl);

  let size = null;
  if (headers['content-range']) {
    const m = headers['content-range'].match(/\/(\d+|\*)$/);
    if (m && m[1] !== '*') size = parseInt(m[1], 10);
  }
  if (size === null && headers['content-length']) {
    const parsedLen = parseInt(headers['content-length'], 10);
    if (!Number.isNaN(parsedLen) && parsedLen > 0) size = parsedLen;
  }

  const supportsRanges =
    (headers['accept-ranges'] || '').toLowerCase() === 'bytes' ||
    res.statusCode === 206;

  const category = detectCategory(contentType, filename);

  return {
    url: targetUrl,
    finalUrl,
    filename,
    contentType,
    category,
    size,
    supportsRanges
  };
}

export class DownloadManager extends EventEmitter {
  constructor(downloadDir) {
    super();
    this.downloadDir = downloadDir;
    fs.mkdirSync(this.downloadDir, { recursive: true });
    this.tasks = new Map();
    this.activeRequests = new Map();
  }

  list() {
    return Array.from(this.tasks.values()).map((t) => this.serialize(t));
  }

  serialize(t) {
    return {
      id: t.id,
      url: t.url,
      finalUrl: t.finalUrl,
      filename: t.filename,
      category: t.category,
      contentType: t.contentType,
      size: t.size,
      downloaded: t.downloaded,
      progress: t.size ? Math.min(100, (t.downloaded / t.size) * 100) : 0,
      speed: t.speed,
      eta: t.eta,
      status: t.status,
      error: t.error,
      supportsRanges: t.supportsRanges,
      segments: t.segments.map((s) => ({
        index: s.index,
        start: s.start,
        end: s.end,
        downloaded: s.downloaded,
        total: s.end !== null ? s.end - s.start + 1 : null,
        status: s.status
      })),
      destPath: t.destPath,
      createdAt: t.createdAt
    };
  }

  async add(targetUrl, options = {}) {
    const info = await probeUrl(targetUrl);
    const id = randomUUID().slice(0, 8);
    const desiredName = options.filename ? sanitizeFilename(options.filename) : info.filename;
    const destPath = this.resolveUniquePath(desiredName);
    const segmentCount =
      info.supportsRanges && info.size && info.size > 65536
        ? Math.min(Math.max(parseInt(options.segments || 8, 10), 1), 16)
        : 1;

    const segments = this.buildSegments(info.size, segmentCount);
    const task = {
      id,
      url: targetUrl,
      finalUrl: info.finalUrl,
      filename: path.basename(destPath),
      category: info.category,
      contentType: info.contentType,
      size: info.size,
      downloaded: 0,
      speed: 0,
      eta: null,
      status: 'downloading',
      error: null,
      supportsRanges: info.supportsRanges,
      segments,
      destPath,
      createdAt: Date.now(),
      _lastBytes: 0,
      _lastTick: Date.now(),
      _fh: null
    };

    this.tasks.set(id, task);
    this.emitUpdate(task);
    this.runTask(task);
    return this.serialize(task);
  }

  resolveUniquePath(filename) {
    let candidate = path.join(this.downloadDir, filename);
    if (!fs.existsSync(candidate)) return candidate;
    const ext = path.extname(filename);
    const base = path.basename(filename, ext);
    let i = 1;
    while (fs.existsSync(candidate)) {
      candidate = path.join(this.downloadDir, `${base} (${i})${ext}`);
      i++;
    }
    return candidate;
  }

  buildSegments(size, count) {
    if (!size || count === 1) {
      return [{ index: 0, start: 0, end: size ? size - 1 : null, downloaded: 0, status: 'pending' }];
    }
    const chunkSize = Math.floor(size / count);
    const segments = [];
    for (let i = 0; i < count; i++) {
      const start = i * chunkSize;
      const end = i === count - 1 ? size - 1 : (i + 1) * chunkSize - 1;
      segments.push({ index: i, start, end, downloaded: 0, status: 'pending' });
    }
    return segments;
  }

  async runTask(task) {
    task.status = 'downloading';
    task.error = null;
    task._lastTick = Date.now();
    task._lastBytes = task.downloaded;

    const speedTimer = setInterval(() => {
      if (task.status !== 'downloading') {
        clearInterval(speedTimer);
        return;
      }
      const now = Date.now();
      const dt = Math.max((now - task._lastTick) / 1000, 0.1);
      const dBytes = task.downloaded - task._lastBytes;
      task.speed = Math.max(0, Math.round(dBytes / dt));
      task.eta = task.size && task.speed > 0 ? Math.ceil((task.size - task.downloaded) / task.speed) : null;
      task._lastTick = now;
      task._lastBytes = task.downloaded;
      this.emitUpdate(task);
    }, 500);

    try {
      const flags = fs.existsSync(task.destPath) ? 'r+' : 'w+';
      task._fh = await fs.promises.open(task.destPath, flags);
      const pending = task.segments.filter((s) => s.status !== 'done');
      await Promise.all(pending.map((seg) => this.downloadSegment(task, seg)));

      if (task.status === 'downloading') {
        task.status = 'completed';
        task.speed = 0;
        task.eta = 0;
        this.emitUpdate(task);
      }
    } catch (err) {
      if (task.status === 'downloading') {
        task.status = 'error';
        task.error = err.message || 'Download failed';
        task.speed = 0;
        this.emitUpdate(task);
      }
    } finally {
      clearInterval(speedTimer);
      if (task._fh) {
        await task._fh.close().catch(() => {});
        task._fh = null;
      }
    }
  }

  downloadSegment(task, seg) {
    return new Promise((resolve, reject) => {
      if (task.status !== 'downloading') return resolve();
      seg.status = 'downloading';
      const rangeStart = seg.start + seg.downloaded;
      const headers = { ...DEFAULT_HEADERS };
      if (seg.end !== null && task.supportsRanges) {
        headers.Range = `bytes=${rangeStart}-${seg.end}`;
      }

      const parsed = new URL(task.finalUrl);
      const client = parsed.protocol === 'https:' ? https : http;
      const req = client.request(parsed, { method: 'GET', headers }, (res) => {
        if (res.statusCode >= 400) {
          seg.status = 'error';
          return reject(new Error(`HTTP ${res.statusCode} on segment ${seg.index}`));
        }
        let writePos = rangeStart;
        let writeChain = Promise.resolve();
        res.on('data', (chunk) => {
          if (task.status !== 'downloading') {
            res.destroy();
            return;
          }
          res.pause();
          writeChain = writeChain
            .then(async () => {
              await task._fh.write(chunk, 0, chunk.length, writePos);
              writePos += chunk.length;
              seg.downloaded += chunk.length;
              task.downloaded += chunk.length;
              res.resume();
            })
            .catch((e) => res.destroy(e));
        });
        res.on('end', () => {
          writeChain.then(() => {
            if (task.status === 'downloading') {
              seg.status = 'done';
            }
            resolve();
          }, reject);
        });
        res.on('error', (err) => {
          if (task.status === 'downloading') {
            seg.status = 'error';
            reject(err);
          } else {
            resolve();
          }
        });
      });

      const key = `${task.id}:${seg.index}`;
      this.activeRequests.set(key, req);
      req.on('close', () => this.activeRequests.delete(key));
      req.on('error', (err) => {
        if (task.status === 'downloading') {
          seg.status = 'error';
          reject(err);
        } else {
          resolve();
        }
      });
      req.end();
    });
  }

  pause(id) {
    const task = this.tasks.get(id);
    if (!task || task.status !== 'downloading') return null;
    task.status = 'paused';
    task.speed = 0;
    this.abortRequests(id);
    this.emitUpdate(task);
    return this.serialize(task);
  }

  resume(id) {
    const task = this.tasks.get(id);
    if (!task || (task.status !== 'paused' && task.status !== 'error')) return null;
    if (!task.supportsRanges) {
      task.downloaded = 0;
      task.segments.forEach((s) => {
        s.downloaded = 0;
        s.status = 'pending';
      });
    }
    this.runTask(task);
    return this.serialize(task);
  }

  cancel(id) {
    const task = this.tasks.get(id);
    if (!task) return false;
    task.status = 'cancelled';
    this.abortRequests(id);
    if (fs.existsSync(task.destPath)) {
      fs.unlink(task.destPath, () => {});
    }
    this.tasks.delete(id);
    this.emit('removed', id);
    return true;
  }

  abortRequests(id) {
    for (const [key, req] of this.activeRequests.entries()) {
      if (key.startsWith(`${id}:`)) {
        req.destroy();
        this.activeRequests.delete(key);
      }
    }
  }

  emitUpdate(task) {
    this.emit('update', this.serialize(task));
  }
}
