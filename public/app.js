// Genyx Download Manager (GDM) - Comprehensive Frontend Engine

// Platform & Safe Area Detection
const isAndroid = /android/i.test(navigator.userAgent);
if (isAndroid) {
  document.documentElement.classList.add('platform-android');
}

// DOM Element References
const urlInput = document.getElementById('urlInput');
const probeForm = document.getElementById('probeForm');
const detectBtn = document.getElementById('detectBtn');
const batchOpenBtn = document.getElementById('batchOpenBtn');
const browseFolderBtn = document.getElementById('browseFolderBtn');
const previewBox = document.getElementById('previewBox');
const prevCat = document.getElementById('prevCat');
const prevName = document.getElementById('prevName');
const prevSize = document.getElementById('prevSize');
const prevType = document.getElementById('prevType');
const prevRange = document.getElementById('prevRange');
const prevHash = document.getElementById('prevHash');
const segCount = document.getElementById('segCount');
const schedTime = document.getElementById('schedTime');
const formatSelect = document.getElementById('formatSelect');
const resWrap = document.getElementById('resWrap');
const resSelect = document.getElementById('resSelect');
const aiRenameBtn = document.getElementById('aiRenameBtn');
const playlistBox = document.getElementById('playlistBox');
const playlistItems = document.getElementById('playlistItems');
const selAllBtn = document.getElementById('selAllBtn');
const selNoneBtn = document.getElementById('selNoneBtn');
const downloadBtn = document.getElementById('downloadBtn');
const probeError = document.getElementById('probeError');

// Queue & Filter Controls
const queueList = document.getElementById('queueList');
const queueCount = document.getElementById('queueCount');
const queueSearch = document.getElementById('queueSearch');
const filterTabs = document.getElementById('filterTabs');
const pauseAllBtn = document.getElementById('pauseAllBtn');
const resumeAllBtn = document.getElementById('resumeAllBtn');
const clearCompletedBtn = document.getElementById('clearCompletedBtn');
const saveDir = document.getElementById('saveDir');
const connStatus = document.getElementById('connStatus');

// Speed Meter & Theme
const speedCanvas = document.getElementById('speedCanvas');
const totalSpeedLabel = document.getElementById('totalSpeedLabel');
const themeToggle = document.getElementById('themeToggle');

// Modals
const batchModal = document.getElementById('batchModal');
const closeBatchBtn = document.getElementById('closeBatchBtn');
const cancelBatchBtn = document.getElementById('cancelBatchBtn');
const startBatchBtn = document.getElementById('startBatchBtn');
const batchText = document.getElementById('batchText');
const batchCountLabel = document.getElementById('batchCountLabel');
const batchSegSelect = document.getElementById('batchSegSelect');

const settingsBtn = document.getElementById('settingsBtn');
const settingsModal = document.getElementById('settingsModal');
const closeSettingsBtn = document.getElementById('closeSettingsBtn');
const saveSettingsBtn = document.getElementById('saveSettingsBtn');
const setDownloadDir = document.getElementById('setDownloadDir');
const setSeparateFolders = document.getElementById('setSeparateFolders');
const setClipboardMonitor = document.getElementById('setClipboardMonitor');
const setDownloadSubtitles = document.getElementById('setDownloadSubtitles');
const setEmbedMetadata = document.getElementById('setEmbedMetadata');
const setAutoExtract = document.getElementById('setAutoExtract');
const setAutoShutdown = document.getElementById('setAutoShutdown');
const setProxyUrl = document.getElementById('setProxyUrl');
const setMaxSpeed = document.getElementById('setMaxSpeed');
const setMaxConcurrent = document.getElementById('setMaxConcurrent');
const setGeminiKey = document.getElementById('setGeminiKey');
const setGeminiModel = document.getElementById('setGeminiModel');

const doneModal = document.getElementById('doneModal');
const closeDoneBtn = document.getElementById('closeDoneBtn');
const doneFileName = document.getElementById('doneFileName');
const doneFilePath = document.getElementById('doneFilePath');
const doneHashVal = document.getElementById('doneHashVal');
const doneHashBadge = document.getElementById('doneHashBadge');
const copyHashBtn = document.getElementById('copyHashBtn');
const miniPlayer = document.getElementById('miniPlayer');
const openFileBtn = document.getElementById('openFileBtn');
const openFolderBtn = document.getElementById('openFolderBtn');

const shutdownModal = document.getElementById('shutdownModal');
const shutdownCountdown = document.getElementById('shutdownCountdown');
const cancelShutdownBtn = document.getElementById('cancelShutdownBtn');
const confirmShutdownBtn = document.getElementById('confirmShutdownBtn');

// State
const tasks = new Map();
let currentFilter = 'all';
let searchQuery = '';
let lastProbedUrl = '';
let lastProbeData = null;
let clipboardEnabled = true;
let lastClipboardUrl = '';
let shutdownInterval = null;
let incomingCookies = null;
let incomingUA = null;

// Speed Graph History Buffer
const speedHistory = new Array(25).fill(0);
const ctx = speedCanvas?.getContext('2d');

function formatBytes(bytes) {
  if (bytes === null || bytes === undefined) return 'Unknown size';
  if (bytes === 0) return '0 B';
  const units = ['B', 'KB', 'MB', 'GB', 'TB'];
  const i = Math.floor(Math.log(bytes) / Math.log(1024));
  return `${(bytes / Math.pow(1024, i)).toFixed(i === 0 ? 0 : 1)} ${units[i]}`;
}

function formatEta(sec) {
  if (sec === null || sec === undefined) return '--';
  if (sec < 60) return `${sec}s`;
  const m = Math.floor(sec / 60);
  const s = sec % 60;
  return `${m}m ${s}s`;
}

// Sound & Notification
function playCompletionSound() {
  try {
    const AudioCtx = window.AudioContext || window.webkitAudioContext;
    if (!AudioCtx) return;
    const ac = new AudioCtx();
    const osc = ac.createOscillator();
    const gain = ac.createGain();
    osc.type = 'sine';
    osc.frequency.setValueAtTime(587.33, ac.currentTime); // D5
    osc.frequency.setValueAtTime(880.00, ac.currentTime + 0.12); // A5
    gain.gain.setValueAtTime(0.15, ac.currentTime);
    gain.gain.exponentialRampToValueAtTime(0.0001, ac.currentTime + 0.4);
    osc.connect(gain);
    gain.connect(ac.destination);
    osc.start();
    osc.stop(ac.currentTime + 0.45);
  } catch (e) {}
}

function notifyUser(title, body) {
  if ('Notification' in window && Notification.permission === 'granted') {
    new Notification(title, {
      body: body,
      icon: '/icons/icon-128.png'
    });
  }
}

// Dark / Light Theme
function initTheme() {
  const saved = localStorage.getItem('gdm-theme') || (window.matchMedia('(prefers-color-scheme: dark)').matches ? 'dark' : 'light');
  document.documentElement.setAttribute('data-theme', saved);
}

themeToggle.addEventListener('click', () => {
  const current = document.documentElement.getAttribute('data-theme') || 'light';
  const next = current === 'dark' ? 'light' : 'dark';
  document.documentElement.setAttribute('data-theme', next);
  localStorage.setItem('gdm-theme', next);
});

// Speed Graph Drawer
function updateSpeedMeter() {
  let totalSpeed = 0;
  for (const t of tasks.values()) {
    if (t.status === 'downloading') {
      totalSpeed += t.speed || 0;
    }
  }

  totalSpeedLabel.textContent = `${formatBytes(totalSpeed)}/s`;

  speedHistory.push(totalSpeed);
  speedHistory.shift();

  if (ctx && speedCanvas) {
    const w = speedCanvas.width;
    const h = speedCanvas.height;
    ctx.clearRect(0, 0, w, h);

    const maxSpeed = Math.max(...speedHistory, 1024 * 1024);
    const step = w / (speedHistory.length - 1);

    ctx.beginPath();
    ctx.moveTo(0, h);
    for (let i = 0; i < speedHistory.length; i++) {
      const x = i * step;
      const y = h - (speedHistory[i] / maxSpeed) * (h - 4);
      if (i === 0) ctx.lineTo(x, y);
      else ctx.lineTo(x, y);
    }

    ctx.strokeStyle = '#2563eb';
    ctx.lineWidth = 1.8;
    ctx.stroke();

    ctx.lineTo(w, h);
    ctx.closePath();
    ctx.fillStyle = 'rgba(37, 99, 235, 0.15)';
    ctx.fill();
  }
}

setInterval(updateSpeedMeter, 500);

const inTauriApp = Boolean(window.__TAURI__?.core?.invoke);
const invoke = (cmd, args) => window.__TAURI__.core.invoke(cmd, args);
const listen = (evt, cb) => window.__TAURI__.event.listen(evt, cb);

// Detect Link
async function detectUrl(url, cookies = null, ua = null) {
  if (!url) return;
  probeError.classList.add('hidden');
  detectBtn.disabled = true;
  detectBtn.textContent = 'Detecting...';
  try {
    let data;
    if (inTauriApp) {
      data = await invoke('probe_url', {
        url,
        cookies: cookies || incomingCookies,
        userAgent: ua || incomingUA
      });
    } else {
      const res = await fetch('/api/probe', {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({ url })
      });
      data = await res.json();
      if (!res.ok) throw new Error(data.error || 'Failed to detect content');
    }

    lastProbedUrl = url;
    lastProbeData = data;
    prevCat.textContent = data.category.toUpperCase();
    prevName.value = data.filename;
    prevSize.textContent = data.isPlaylist
      ? `${data.entries.length} items`
      : formatBytes(data.size);
    prevType.textContent = data.contentType;
    prevRange.textContent = data.category === 'torrent'
      ? 'BitTorrent P2P'
      : data.supportsRanges
        ? 'Multi-segment ready'
        : 'Single stream';

    segCount.disabled = !data.supportsRanges || data.category === 'torrent';

    if (data.resolutions?.length) {
      resSelect.innerHTML = data.resolutions
        .map((h) => `<option value="${h}" ${h === 720 ? 'selected' : ''}>${h}p</option>`)
        .join('');
      resWrap.classList.remove('hidden');
    } else {
      resWrap.classList.add('hidden');
    }

    if (data.isPlaylist && data.entries?.length) {
      playlistItems.innerHTML = data.entries
        .map(
          (item, i) => `
          <label class="pl-item">
            <input type="checkbox" class="pl-chk" data-idx="${i}" checked />
            <span>${i + 1}. ${item.title}</span>
          </label>`
        )
        .join('');
      playlistBox.classList.remove('hidden');
      downloadBtn.textContent = `Download Selected (${data.entries.length})`;
    } else {
      playlistBox.classList.add('hidden');
      downloadBtn.textContent = 'Download';
    }

    previewBox.classList.remove('hidden');
  } catch (err) {
    previewBox.classList.add('hidden');
    probeError.textContent = err.message || String(err);
    probeError.classList.remove('hidden');
  } finally {
    detectBtn.disabled = false;
    detectBtn.textContent = 'Detect';
  }
}

urlInput.addEventListener('paste', () => {
  setTimeout(() => {
    const val = urlInput.value.trim();
    if (val.startsWith('http://') || val.startsWith('https://') || val.startsWith('magnet:')) {
      detectUrl(val);
    }
  }, 30);
});

probeForm.addEventListener('submit', (e) => {
  e.preventDefault();
  detectUrl(urlInput.value.trim());
});

// Single Download Trigger
downloadBtn.addEventListener('click', async () => {
  const url = urlInput.value.trim() || lastProbedUrl;
  if (!url) return;
  downloadBtn.disabled = true;
  try {
    const segs = parseInt(segCount.value, 10);
    const fmt = formatSelect.value;
    const maxH = resSelect.value ? parseInt(resSelect.value, 10) : null;
    const expHash = prevHash.value.trim() || null;

    let scheduleTime = null;
    if (schedTime.value) {
      const parts = schedTime.value.split(':').map(Number);
      if (parts.length === 2 && !isNaN(parts[0]) && !isNaN(parts[1])) {
        const d = new Date();
        d.setHours(parts[0], parts[1], 0, 0);
        if (d.getTime() <= Date.now()) {
          d.setDate(d.getDate() + 1);
        }
        scheduleTime = d.getTime();
      }
    }

    if (lastProbeData?.isPlaylist && lastProbeData.entries?.length > 0 && inTauriApp) {
      const checked = Array.from(document.querySelectorAll('.pl-chk:checked')).map(
        (el) => lastProbeData.entries[parseInt(el.dataset.idx, 10)]
      );
      for (const entry of checked) {
        invoke('start_download', {
          url: entry.url,
          filename: null,
          segments: segs,
          formatChoice: fmt,
          maxHeight: maxH,
          scheduleTime: scheduleTime,
          cookies: incomingCookies,
          userAgent: incomingUA,
          expectedHash: null
        }).catch(() => {});
      }
      urlInput.value = '';
      schedTime.value = '';
      prevHash.value = '';
      previewBox.classList.add('hidden');
      playlistBox.classList.add('hidden');
      return;
    }

    let data;
    if (inTauriApp) {
      data = await invoke('start_download', {
        url,
        filename: prevName.value.trim() || null,
        segments: segs,
        formatChoice: fmt,
        maxHeight: maxH,
        scheduleTime: scheduleTime,
        cookies: incomingCookies,
        userAgent: incomingUA,
        expectedHash: expHash
      });
    } else {
      const res = await fetch('/api/downloads', {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({
          url,
          filename: prevName.value.trim() || undefined,
          segments: segs
        })
      });
      data = await res.json();
      if (!res.ok) throw new Error(data.error || 'Download failed');
    }

    tasks.set(data.id, data);
    renderQueue();
    urlInput.value = '';
    schedTime.value = '';
    prevHash.value = '';
    previewBox.classList.add('hidden');
  } catch (err) {
    probeError.textContent = err.message || String(err);
    probeError.classList.remove('hidden');
  } finally {
    downloadBtn.disabled = false;
  }
});

// Wildcard Expansion Logic for Batch Modal
function expandWildcardUrls(text) {
  const lines = text.split('\n').map((l) => l.trim()).filter((l) => l.length > 0);
  const result = [];

  for (const line of lines) {
    const match = line.match(/\[(\d+)-(\d+)\]/);
    if (match) {
      const start = parseInt(match[1], 10);
      const end = parseInt(match[2], 10);
      const padLen = match[1].length;
      const [before, after] = line.split(match[0]);

      if (start <= end && end - start <= 100) {
        for (let i = start; i <= end; i++) {
          const numStr = String(i).padStart(padLen, '0');
          result.push(`${before}${numStr}${after}`);
        }
      } else {
        result.push(line);
      }
    } else {
      result.push(line);
    }
  }
  return result;
}

batchText.addEventListener('input', () => {
  const urls = expandWildcardUrls(batchText.value);
  batchCountLabel.textContent = `${urls.length} items to queue`;
});

batchOpenBtn.addEventListener('click', () => {
  batchModal.classList.remove('hidden');
  batchText.focus();
});

closeBatchBtn.addEventListener('click', () => batchModal.classList.add('hidden'));
cancelBatchBtn.addEventListener('click', () => batchModal.classList.add('hidden'));

startBatchBtn.addEventListener('click', async () => {
  const urls = expandWildcardUrls(batchText.value);
  if (urls.length === 0) return;

  startBatchBtn.disabled = true;
  startBatchBtn.textContent = 'Queueing...';

  const items = urls.map((u) => ({ url: u, filename: null }));
  const segs = parseInt(batchSegSelect.value, 10);

  if (inTauriApp) {
    await invoke('batch_start_download', {
      items: items,
      segments: segs,
      formatChoice: null,
      maxHeight: null,
      scheduleTime: null,
      cookies: incomingCookies,
      userAgent: incomingUA
    });
  } else {
    for (const u of urls) {
      fetch('/api/downloads', {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({ url: u, segments: segs })
      }).catch(() => {});
    }
  }

  batchModal.classList.add('hidden');
  batchText.value = '';
  batchCountLabel.textContent = '0 items to queue';
  startBatchBtn.disabled = false;
  startBatchBtn.textContent = 'Start Batch Download';
});

// Format changes
formatSelect.addEventListener('change', () => {
  if (formatSelect.value === 'mp3') {
    resWrap.classList.add('hidden');
  } else if (lastProbeData?.resolutions?.length) {
    resWrap.classList.remove('hidden');
  }
});

// Playlist checkboxes
selAllBtn.addEventListener('click', () => {
  document.querySelectorAll('.pl-chk').forEach((c) => (c.checked = true));
  downloadBtn.textContent = `Download Selected (${document.querySelectorAll('.pl-chk:checked').length})`;
});

selNoneBtn.addEventListener('click', () => {
  document.querySelectorAll('.pl-chk').forEach((c) => (c.checked = false));
  downloadBtn.textContent = `Download Selected (0)`;
});

playlistItems.addEventListener('change', () => {
  downloadBtn.textContent = `Download Selected (${document.querySelectorAll('.pl-chk:checked').length})`;
});

// Toast notification
function showToast(message, duration = 3200) {
  let toast = document.getElementById('gdmToast');
  if (!toast) {
    toast = document.createElement('div');
    toast.id = 'gdmToast';
    toast.style.cssText = `
      position: fixed;
      bottom: 24px;
      left: 50%;
      transform: translateX(-50%) translateY(20px);
      background: var(--surface);
      color: var(--text);
      border: 1px solid var(--border);
      padding: 8px 18px;
      border-radius: 8px;
      font-size: 12px;
      font-weight: 500;
      box-shadow: 0 4px 20px rgba(0,0,0,0.3);
      z-index: 9999;
      opacity: 0;
      transition: transform 0.2s ease, opacity 0.2s ease;
      pointer-events: none;
      white-space: nowrap;
    `;
    document.body.appendChild(toast);
  }
  toast.textContent = message;
  toast.style.opacity = '1';
  toast.style.transform = 'translateX(-50%) translateY(0)';
  clearTimeout(toast._timeout);
  toast._timeout = setTimeout(() => {
    toast.style.opacity = '0';
    toast.style.transform = 'translateX(-50%) translateY(20px)';
  }, duration);
}

// Built-in Smart Cleaner for titles
function smartCleanTitle(title, category = 'video') {
  if (!title) return '';
  let cleaned = title.trim();
  const clutterInner = 
    'official\\s*(?:music\\s*)?video|official\\s*audio|lyrics?(?:\\s*video)?|audio|' +
    'hd|4k|1080p|720p|480p|2160p|60fps|remaster(?:ed)?|mv|teaser|trailer|' +
    'full\\s*(?:episode|movie|album)|visualizer|clip|free\\s*download|hq|remix|' +
    'live(?:\\s*at\\s*[^\]\)]+)?|rarbg|yts|eztv|ettv|tgx|bluray|web-?dl|webrip|x264|x265|hevc|aac|dts';

  cleaned = cleaned.replace(new RegExp(`\\[\\s*(?:${clutterInner})[\\s,\\|\\-]*(?:${clutterInner})*\\s*\\]`, 'gi'), '');
  cleaned = cleaned.replace(new RegExp(`\\(\\s*(?:${clutterInner})[\\s,\\|\\-]*(?:${clutterInner})*\\s*\\)`, 'gi'), '');
  cleaned = cleaned.replace(/#(?:shorts?|viral|trending|ytshorts)\b/gi, '');
  cleaned = cleaned.replace(/\b(?:1080p|720p|480p|2160p|4k|60fps|bluray|web-?dl|webrip|x264|x265|hevc)\b/gi, '');
  cleaned = cleaned.replace(/\[\s*\]|\(\s*\)|\{\s*\}/g, '');
  cleaned = cleaned.replace(/(?<=[a-zA-Z0-9])[\._]+(?=[a-zA-Z0-9])/g, ' ');
  cleaned = cleaned.replace(/_+/g, ' ');
  cleaned = cleaned.replace(/[\s\-_|~]+[\-|~][\s\-_|~]+/g, ' - ');
  cleaned = cleaned.replace(/\|/g, ' - ');
  
  const parts = cleaned.split(/\s+[-–—]\s+/).map(p => p.trim()).filter(Boolean);
  if (parts.length > 1) {
    const last = parts[parts.length - 1].toLowerCase();
    if (last.length > 3 && parts.slice(0, -1).some(p => p.toLowerCase().includes(last))) {
      parts.pop();
    }
    cleaned = parts.join(' - ');
  } else if (parts.length === 1) {
    cleaned = parts[0];
  }
  cleaned = cleaned.replace(/\s+/g, ' ').trim();
  
  const alphaChars = cleaned.replace(/[^a-zA-Z]/g, '');
  if (alphaChars.length > 0) {
    const upperCount = (alphaChars.match(/[A-Z]/g) || []).length;
    if (upperCount / alphaChars.length > 0.65) {
      const smallWords = new Set(['a', 'an', 'and', 'as', 'at', 'but', 'by', 'for', 'in', 'nor', 'of', 'on', 'or', 'so', 'the', 'to', 'up', 'yet']);
      const words = cleaned.split(' ');
      cleaned = words.map((w, idx) => {
        const lower = w.toLowerCase();
        if (idx > 0 && idx < words.length - 1 && smallWords.has(lower)) {
          return lower;
        }
        return lower.charAt(0).toUpperCase() + lower.slice(1);
      }).join(' ');
    }
  }
  cleaned = cleaned.replace(/[\\/:*?"<>|]/g, '');
  cleaned = cleaned.replace(/\.{2,}/g, '.');
  cleaned = cleaned.replace(/-{2,}/g, '-');
  return cleaned.replace(/^[\s\-._]+|[\s\-._]+$/g, '');
}

// AI / Smart Auto Rename
aiRenameBtn.addEventListener('click', async () => {
  const currentTitle = prevName.value.trim();
  if (!currentTitle) return;
  aiRenameBtn.disabled = true;
  aiRenameBtn.textContent = '...';

  const extMatch = currentTitle.match(/(\.[a-zA-Z0-9]{2,5})$/);
  const ext = extMatch ? extMatch[1] : '';
  const baseTitle = ext ? currentTitle.slice(0, -ext.length) : currentTitle;
  const category = (prevCat?.textContent || 'video').toLowerCase();

  try {
    let cleaned = '';
    let usedGemini = false;

    if (inTauriApp) {
      try {
        const res = await invoke('ai_rename', {
          title: baseTitle,
          category: category
        });
        if (res && typeof res === 'string' && res.trim()) {
          cleaned = res.trim();
          usedGemini = true;
        }
      } catch (geminiErr) {
        console.warn('Gemini API call skipped or failed, using Smart Cleaner fallback:', geminiErr);
      }
    }

    // Built-in Smart Cleaner fallback (runs if Gemini unavailable or failed)
    if (!cleaned) {
      cleaned = smartCleanTitle(baseTitle, category);
    }

    if (cleaned) {
      prevName.value = ext && !cleaned.endsWith(ext) ? `${cleaned}${ext}` : cleaned;
      probeError.classList.add('hidden');
      if (usedGemini) {
        showToast('✨ Cleaned with Gemini AI');
      } else {
        showToast('✨ Cleaned with Smart Auto-Rename');
      }
    }
  } catch (err) {
    probeError.textContent = err.message || err;
    probeError.classList.remove('hidden');
  } finally {
    aiRenameBtn.disabled = false;
    aiRenameBtn.textContent = '✨ AI Rename';
  }
});

// Settings Dialog
settingsBtn.addEventListener('click', async () => {
  if (inTauriApp) {
    const s = await invoke('get_settings');
    let dir = s.downloadDir;
    if (!dir || dir.startsWith('.')) {
      dir = isAndroid ? '/storage/emulated/0/Download/Genyx-Downloads' : (dir || '');
    }
    setDownloadDir.value = dir;
    setSeparateFolders.checked = s.separateFolders;
    setClipboardMonitor.checked = s.clipboardMonitor;
    setDownloadSubtitles.checked = s.downloadSubtitles;
    setEmbedMetadata.checked = s.embedMetadata;
    setAutoExtract.checked = s.autoExtract;
    setAutoShutdown.checked = s.autoShutdown;
    setProxyUrl.value = s.proxyUrl || '';
    setMaxSpeed.value = s.maxSpeedKbps;
    setMaxConcurrent.value = s.maxConcurrent;
    setGeminiKey.value = (s.geminiApiKey === 'AQ.Ab8RN6JdSwc4eIPRn2BOh8xRICuo1jiQL-48C47uBTgWXhcA2A') ? '' : (s.geminiApiKey || '');
    setGeminiModel.value = (s.geminiModel === 'gemini-3.5-flash-lite' || !s.geminiModel) ? 'gemini-2.0-flash' : s.geminiModel;
  }
  settingsModal.classList.remove('hidden');
});

closeSettingsBtn.addEventListener('click', () => settingsModal.classList.add('hidden'));

// Folder Picker Action
if (browseFolderBtn) {
  browseFolderBtn.addEventListener('click', async () => {
    if (inTauriApp) {
      try {
        const chosen = await invoke('pick_folder');
        if (chosen && typeof chosen === 'string' && chosen.trim()) {
          setDownloadDir.value = chosen.trim();
          showToast(`📁 Selected: ${chosen.trim()}`);
        }
      } catch (e) {
        console.warn('Folder picker note:', e);
        setDownloadDir.focus();
      }
    } else {
      setDownloadDir.focus();
    }
  });
}

// Preset Folder Action
document.querySelectorAll('.preset-folder-btn').forEach((btn) => {
  btn.addEventListener('click', () => {
    const preset = btn.dataset.preset;
    if (isAndroid) {
      switch (preset) {
        case 'downloads':
          setDownloadDir.value = '/storage/emulated/0/Download/Genyx-Downloads';
          break;
        case 'movies':
          setDownloadDir.value = '/storage/emulated/0/Movies/Genyx-Downloads';
          break;
        case 'music':
          setDownloadDir.value = '/storage/emulated/0/Music/Genyx-Downloads';
          break;
        case 'app':
          setDownloadDir.value = '/storage/emulated/0/Android/data/com.genyx.gdm/files/Genyx-Downloads';
          break;
      }
    } else {
      const current = setDownloadDir.value || '';
      let base = '/home/gene';
      if (current.includes('/Downloads')) {
        base = current.split('/Downloads')[0];
      } else if (current.includes('/Videos')) {
        base = current.split('/Videos')[0];
      } else if (current.includes('/Music')) {
        base = current.split('/Music')[0];
      }
      switch (preset) {
        case 'downloads':
          setDownloadDir.value = `${base}/Downloads/Genyx-Downloads`;
          break;
        case 'movies':
          setDownloadDir.value = `${base}/Videos/Genyx-Downloads`;
          break;
        case 'music':
          setDownloadDir.value = `${base}/Music/Genyx-Downloads`;
          break;
        case 'app':
          setDownloadDir.value = `${base}/Downloads/Genyx-Downloads`;
          break;
      }
    }
    showToast(`📁 Target set to: ${setDownloadDir.value}`);
  });
});

saveSettingsBtn.addEventListener('click', async () => {
  if (inTauriApp) {
    const saved = await invoke('save_settings', {
      settings: {
        downloadDir: setDownloadDir.value.trim(),
        separateFolders: setSeparateFolders.checked,
        clipboardMonitor: setClipboardMonitor.checked,
        downloadSubtitles: setDownloadSubtitles.checked,
        embedMetadata: setEmbedMetadata.checked,
        autoExtract: setAutoExtract.checked,
        autoShutdown: setAutoShutdown.checked,
        proxyUrl: setProxyUrl.value.trim(),
        maxSpeedKbps: parseInt(setMaxSpeed.value || '0', 10),
        maxConcurrent: parseInt(setMaxConcurrent.value || '3', 10),
        geminiApiKey: setGeminiKey.value.trim(),
        geminiModel: setGeminiModel.value || 'gemini-2.0-flash'
      }
    });
    clipboardEnabled = saved.clipboardMonitor;
    saveDir.textContent = `Save to: ${saved.downloadDir}`;
    showToast('⚙️ Settings saved');
  }
  settingsModal.classList.add('hidden');
});

// Clipboard Monitor
window.addEventListener('focus', async () => {
  if (!clipboardEnabled || !navigator.clipboard?.readText) return;
  try {
    const text = (await navigator.clipboard.readText()).trim();
    if (
      (text.startsWith('http://') || text.startsWith('https://') || text.startsWith('magnet:')) &&
      text !== lastClipboardUrl &&
      text !== urlInput.value.trim()
    ) {
      lastClipboardUrl = text;
      urlInput.value = text;
      detectUrl(text);
    }
  } catch { /* clipboard permission */ }
});

// Modal Completion Handlers
closeDoneBtn.addEventListener('click', () => {
  miniPlayer.innerHTML = '';
  doneModal.classList.add('hidden');
});

copyHashBtn.addEventListener('click', () => {
  if (doneHashVal.value) {
    navigator.clipboard.writeText(doneHashVal.value);
    copyHashBtn.textContent = 'Copied!';
    setTimeout(() => (copyHashBtn.textContent = 'Copy'), 1500);
  }
});

openFileBtn.addEventListener('click', async () => {
  if (inTauriApp && doneFilePath.textContent) {
    await invoke('open_file', { path: doneFilePath.textContent });
  }
  doneModal.classList.add('hidden');
});

openFolderBtn.addEventListener('click', async () => {
  if (inTauriApp && doneFilePath.textContent) {
    await invoke('open_folder', { path: doneFilePath.textContent });
  }
  doneModal.classList.add('hidden');
});

// Auto-Shutdown Handlers
cancelShutdownBtn.addEventListener('click', () => {
  if (shutdownInterval) clearInterval(shutdownInterval);
  shutdownModal.classList.add('hidden');
});

confirmShutdownBtn.addEventListener('click', async () => {
  if (shutdownInterval) clearInterval(shutdownInterval);
  shutdownModal.classList.add('hidden');
  if (inTauriApp) {
    await invoke('shutdown_pc');
  }
});

// Queue Actions
async function action(id, type) {
  if (inTauriApp) {
    if (type === 'cancel') return invoke('cancel_download', { id });
    if (type === 'pause') return invoke('pause_download', { id });
    if (type === 'resume') return invoke('resume_download', { id });
    return;
  }
  if (type === 'cancel') {
    await fetch(`/api/downloads/${id}`, { method: 'DELETE' });
  } else {
    await fetch(`/api/downloads/${id}/${type}`, { method: 'POST' });
  }
}

window.dlAction = action;

// Global Queue Buttons
pauseAllBtn.addEventListener('click', async () => {
  if (inTauriApp) await invoke('pause_all');
});

resumeAllBtn.addEventListener('click', async () => {
  if (inTauriApp) await invoke('resume_all');
});

clearCompletedBtn.addEventListener('click', async () => {
  if (inTauriApp) await invoke('clear_completed');
});

// Filter Tabs & Search
filterTabs.addEventListener('click', (e) => {
  if (e.target.classList.contains('filter-tab')) {
    filterTabs.querySelectorAll('.filter-tab').forEach((t) => t.classList.remove('active'));
    e.target.classList.add('active');
    currentFilter = e.target.getAttribute('data-filter');
    renderQueue();
  }
});

queueSearch.addEventListener('input', () => {
  searchQuery = queueSearch.value.trim().toLowerCase();
  renderQueue();
});

// Queue Renderer
function renderQueue() {
  const allList = Array.from(tasks.values()).sort((a, b) => b.createdAt - a.createdAt);
  queueCount.textContent = allList.length;

  let filtered = allList;

  // Apply Filter Tab
  if (currentFilter === 'downloading') {
    filtered = filtered.filter((t) => t.status === 'downloading');
  } else if (currentFilter === 'completed') {
    filtered = filtered.filter((t) => t.status === 'completed');
  } else if (currentFilter === 'scheduled') {
    filtered = filtered.filter((t) => t.status === 'scheduled');
  } else if (currentFilter !== 'all') {
    filtered = filtered.filter((t) => t.category === currentFilter);
  }

  // Apply Search
  if (searchQuery) {
    filtered = filtered.filter((t) => t.filename.toLowerCase().includes(searchQuery));
  }

  if (filtered.length === 0) {
    queueList.innerHTML = `<div class="empty-state">${
      allList.length === 0 ? 'Paste a link above or use Batch Add to begin downloading.' : 'No downloads match the current filter or search.'
    }</div>`;
    return;
  }

  queueList.innerHTML = filtered
    .map((t) => {
      const isTorrent = t.category === 'torrent';
      const isScheduled = t.status === 'scheduled';
      const segsHtml = isTorrent
        ? `<div class="seg-track"><div class="seg-fill ${t.status === 'completed' ? 'done' : ''}" style="width:${t.progress.toFixed(1)}%"></div></div>`
        : t.segments
            .map((s) => {
              const pct = s.total ? Math.min(100, (s.downloaded / s.total) * 100) : t.status === 'completed' ? 100 : 0;
              const cls = t.status === 'completed' ? 'done' : t.status === 'paused' ? 'paused' : t.status === 'error' ? 'error' : '';
              return `<div class="seg-track"><div class="seg-fill ${cls}" style="width:${pct.toFixed(1)}%"></div></div>`;
            })
            .join('');

      const canPause = t.status === 'downloading';
      const canResume = t.status === 'paused' || t.status === 'error' || t.status === 'scheduled';

      const schedLabel = isScheduled && t.scheduleTime
        ? `SCHEDULED (${new Date(t.scheduleTime).toLocaleTimeString([], { hour: '2-digit', minute: '2-digit' })})`
        : null;

      const hashStatus = t.verifiedHash === true
        ? '<span class="hash-badge verified">✔ Hash Verified</span>'
        : t.verifiedHash === false
          ? '<span class="hash-badge mismatch">❌ Mismatch</span>'
          : '';

      return `
        <div class="dl-item">
          <div class="dl-top">
            <div class="dl-title">
              <span class="badge ${isTorrent ? 'badge-torrent' : ''}">${t.category}</span>
              <span class="dl-name" title="${t.filename}">${t.filename}</span>
              ${hashStatus}
            </div>
            <div class="dl-actions">
              ${canPause ? `<button class="btn btn-secondary btn-sm" onclick="dlAction('${t.id}','pause')">Pause</button>` : ''}
              ${canResume ? `<button class="btn btn-primary btn-sm" onclick="dlAction('${t.id}','resume')">${isScheduled ? 'Start Now' : 'Resume'}</button>` : ''}
              <button class="btn btn-danger btn-sm" onclick="dlAction('${t.id}','cancel')">Remove</button>
            </div>
          </div>
          <div class="seg-bar">${segsHtml}</div>
          <div class="dl-stats">
            <span>${formatBytes(t.downloaded)} / ${formatBytes(t.size)} (${t.progress.toFixed(1)}%) ${isTorrent ? '• P2P' : `• ${t.segments.length} seg`}</span>
            <span>${
              t.status === 'downloading'
                ? `${formatBytes(t.speed)}/s • ETA ${formatEta(t.eta)}`
                : schedLabel || (t.status === 'error' ? `Error: ${t.error}` : t.status.toUpperCase())
            }</span>
          </div>
        </div>
      `;
    })
    .join('');
}

// Initialization
async function init() {
  initTheme();

  if ('Notification' in window && Notification.permission === 'default') {
    Notification.requestPermission();
  }

  if (inTauriApp) {
    const data = await invoke('list_downloads');
    saveDir.textContent = `Save to: ${data.downloadDir}`;
    data.items.forEach((t) => tasks.set(t.id, t));
    renderQueue();
    connStatus.textContent = 'Native App';

    await listen('download-update', (e) => {
      const prev = tasks.get(e.payload.id);
      tasks.set(e.payload.id, e.payload);
      renderQueue();

      if (e.payload.status === 'completed' && prev?.status !== 'completed') {
        notifyUser('Download Complete', e.payload.filename);
        playCompletionSound();

        doneFileName.textContent = e.payload.filename;
        doneFilePath.textContent = e.payload.destPath;

        if (e.payload.computedHash) {
          doneHashVal.value = e.payload.computedHash;
          if (e.payload.verifiedHash === true) {
            doneHashBadge.className = 'hash-badge verified';
            doneHashBadge.textContent = '✔ Verified Match';
          } else if (e.payload.verifiedHash === false) {
            doneHashBadge.className = 'hash-badge mismatch';
            doneHashBadge.textContent = '❌ Mismatch';
          } else {
            doneHashBadge.className = 'hash-badge';
            doneHashBadge.textContent = 'Calculated';
          }
        } else {
          doneHashVal.value = '';
          doneHashBadge.textContent = '';
        }

        const src = window.__TAURI__?.core?.convertFileSrc
          ? window.__TAURI__.core.convertFileSrc(e.payload.destPath)
          : '';
        if (src && /\.(mp4|webm|mkv|mov)$/i.test(e.payload.filename)) {
          miniPlayer.innerHTML = `<video src="${src}" controls style="width:100%;max-height:200px;border-radius:8px;margin-top:6px;"></video>`;
        } else if (src && /\.(mp3|m4a|wav|ogg|flac)$/i.test(e.payload.filename)) {
          miniPlayer.innerHTML = `<audio src="${src}" controls style="width:100%;margin-top:6px;"></audio>`;
        } else {
          miniPlayer.innerHTML = '';
        }
        doneModal.classList.remove('hidden');
      }
    });

    await listen('download-removed', (e) => {
      tasks.delete(e.payload);
      renderQueue();
    });

    await listen('queue-refresh', () => {
      invoke('list_downloads').then((d) => {
        tasks.clear();
        d.items.forEach((t) => tasks.set(t.id, t));
        renderQueue();
      });
    });

    await listen('tray-pause-all', () => invoke('pause_all'));
    await listen('tray-resume-all', () => invoke('resume_all'));

    await listen('extension-add-url', (e) => {
      if (e.payload?.url) {
        incomingCookies = e.payload.cookies || null;
        incomingUA = e.payload.userAgent || null;
        urlInput.value = e.payload.url;
        detectUrl(e.payload.url, incomingCookies, incomingUA);
      }
    });

    await listen('auto-shutdown-trigger', (e) => {
      let timeLeft = typeof e.payload === 'number' ? e.payload : 30;
      shutdownCountdown.textContent = timeLeft;
      shutdownModal.classList.remove('hidden');
      if (shutdownInterval) clearInterval(shutdownInterval);
      shutdownInterval = setInterval(async () => {
        timeLeft--;
        shutdownCountdown.textContent = timeLeft;
        if (timeLeft <= 0) {
          clearInterval(shutdownInterval);
          shutdownModal.classList.add('hidden');
          if (inTauriApp) {
            await invoke('shutdown_pc');
          }
        }
      }, 1000);
    });

    return;
  }

  // Web fallback (PWA / Browser mode)
  const res = await fetch('/api/downloads');
  const data = await res.json();
  saveDir.textContent = `Save to: ${data.downloadDir}`;
  data.items.forEach((t) => tasks.set(t.id, t));
  renderQueue();

  const evt = new EventSource('/api/events');
  evt.onopen = () => {
    connStatus.textContent = 'Connected';
    connStatus.classList.remove('offline');
  };
  evt.onerror = () => {
    connStatus.textContent = 'Reconnecting...';
    connStatus.classList.add('offline');
  };
  evt.addEventListener('init', (e) => {
    tasks.clear();
    JSON.parse(e.data).forEach((t) => tasks.set(t.id, t));
    renderQueue();
  });
  evt.addEventListener('update', (e) => {
    const t = JSON.parse(e.data);
    tasks.set(t.id, t);
    renderQueue();
  });
  evt.addEventListener('removed', (e) => {
    const { id } = JSON.parse(e.data);
    tasks.delete(id);
    renderQueue();
  });
}

init();
