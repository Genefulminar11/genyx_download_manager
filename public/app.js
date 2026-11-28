// Genyx Download Manager (GDM) - Frontend Application Engine
const urlInput = document.getElementById('urlInput');
const probeForm = document.getElementById('probeForm');
const detectBtn = document.getElementById('detectBtn');
const previewBox = document.getElementById('previewBox');
const prevCat = document.getElementById('prevCat');
const prevName = document.getElementById('prevName');
const prevSize = document.getElementById('prevSize');
const prevType = document.getElementById('prevType');
const prevRange = document.getElementById('prevRange');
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
const settingsBtn = document.getElementById('settingsBtn');
const settingsModal = document.getElementById('settingsModal');
const closeSettingsBtn = document.getElementById('closeSettingsBtn');
const saveSettingsBtn = document.getElementById('saveSettingsBtn');
const setDownloadDir = document.getElementById('setDownloadDir');
const setSeparateFolders = document.getElementById('setSeparateFolders');
const setClipboardMonitor = document.getElementById('setClipboardMonitor');
const setDownloadSubtitles = document.getElementById('setDownloadSubtitles');
const setEmbedMetadata = document.getElementById('setEmbedMetadata');
const setAutoShutdown = document.getElementById('setAutoShutdown');
const setMaxSpeed = document.getElementById('setMaxSpeed');
const setMaxConcurrent = document.getElementById('setMaxConcurrent');
const setGeminiKey = document.getElementById('setGeminiKey');
const setGeminiModel = document.getElementById('setGeminiModel');
const doneModal = document.getElementById('doneModal');
const closeDoneBtn = document.getElementById('closeDoneBtn');
const doneFileName = document.getElementById('doneFileName');
const doneFilePath = document.getElementById('doneFilePath');
const miniPlayer = document.getElementById('miniPlayer');
const openFileBtn = document.getElementById('openFileBtn');
const openFolderBtn = document.getElementById('openFolderBtn');
const shutdownModal = document.getElementById('shutdownModal');
const shutdownCountdown = document.getElementById('shutdownCountdown');
const cancelShutdownBtn = document.getElementById('cancelShutdownBtn');
const confirmShutdownBtn = document.getElementById('confirmShutdownBtn');
const downloadBtn = document.getElementById('downloadBtn');
const probeError = document.getElementById('probeError');
const queueList = document.getElementById('queueList');
const queueCount = document.getElementById('queueCount');
const saveDir = document.getElementById('saveDir');
const connStatus = document.getElementById('connStatus');

const tasks = new Map();
let lastProbedUrl = '';
let lastProbeData = null;
let clipboardEnabled = true;
let lastClipboardUrl = '';
let shutdownInterval = null;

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

function playCompletionSound() {
  try {
    const AudioCtx = window.AudioContext || window.webkitAudioContext;
    if (!AudioCtx) return;
    const ctx = new AudioCtx();
    const osc = ctx.createOscillator();
    const gain = ctx.createGain();
    osc.type = 'sine';
    osc.frequency.setValueAtTime(587.33, ctx.currentTime); // D5
    osc.frequency.setValueAtTime(880.00, ctx.currentTime + 0.12); // A5
    gain.gain.setValueAtTime(0.15, ctx.currentTime);
    gain.gain.exponentialRampToValueAtTime(0.0001, ctx.currentTime + 0.4);
    osc.connect(gain);
    gain.connect(ctx.destination);
    osc.start();
    osc.stop(ctx.currentTime + 0.45);
  } catch (e) {
    // Audio context may require user gesture on some browsers
  }
}

function notifyUser(title, body) {
  if ('Notification' in window && Notification.permission === 'granted') {
    new Notification(title, {
      body: body,
      icon: '/icons/icon-128.png'
    });
  }
}

const inTauriApp = Boolean(window.__TAURI__?.core?.invoke);
const invoke = (cmd, args) => window.__TAURI__.core.invoke(cmd, args);
const listen = (evt, cb) => window.__TAURI__.event.listen(evt, cb);

async function detectUrl(url) {
  if (!url) return;
  probeError.classList.add('hidden');
  detectBtn.disabled = true;
  detectBtn.textContent = 'Detecting...';
  try {
    let data;
    if (inTauriApp) {
      data = await invoke('probe_url', { url });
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

downloadBtn.addEventListener('click', async () => {
  const url = urlInput.value.trim() || lastProbedUrl;
  if (!url) return;
  downloadBtn.disabled = true;
  try {
    const segs = parseInt(segCount.value, 10);
    const fmt = formatSelect.value;
    const maxH = resSelect.value ? parseInt(resSelect.value, 10) : null;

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
          scheduleTime: scheduleTime
        }).catch(() => {});
      }
      urlInput.value = '';
      schedTime.value = '';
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
        scheduleTime: scheduleTime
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
    previewBox.classList.add('hidden');
  } catch (err) {
    probeError.textContent = err.message || String(err);
    probeError.classList.remove('hidden');
  } finally {
    downloadBtn.disabled = false;
  }
});

formatSelect.addEventListener('change', () => {
  if (formatSelect.value === 'mp3') {
    resWrap.classList.add('hidden');
  } else if (lastProbeData?.resolutions?.length) {
    resWrap.classList.remove('hidden');
  }
});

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

aiRenameBtn.addEventListener('click', async () => {
  if (!inTauriApp || !prevName.value.trim()) return;
  aiRenameBtn.disabled = true;
  aiRenameBtn.textContent = '...';
  try {
    const cleaned = await invoke('ai_rename', {
      title: prevName.value.trim(),
      category: prevCat.textContent.toLowerCase()
    });
    const extMatch = prevName.value.match(/(\.[a-z0-9]{2,5})$/i);
    prevName.value = extMatch && !cleaned.endsWith(extMatch[1]) ? `${cleaned}${extMatch[1]}` : cleaned;
  } catch (err) {
    probeError.textContent = err;
    probeError.classList.remove('hidden');
  } finally {
    aiRenameBtn.disabled = false;
    aiRenameBtn.textContent = '✨ AI Rename';
  }
});

settingsBtn.addEventListener('click', async () => {
  if (inTauriApp) {
    const s = await invoke('get_settings');
    setDownloadDir.value = s.downloadDir;
    setSeparateFolders.checked = s.separateFolders;
    setClipboardMonitor.checked = s.clipboardMonitor;
    setDownloadSubtitles.checked = s.downloadSubtitles;
    setEmbedMetadata.checked = s.embedMetadata;
    setAutoShutdown.checked = s.autoShutdown;
    setMaxSpeed.value = s.maxSpeedKbps;
    setMaxConcurrent.value = s.maxConcurrent;
    setGeminiKey.value = s.geminiApiKey;
    setGeminiModel.value = s.geminiModel;
  }
  settingsModal.classList.remove('hidden');
});

closeSettingsBtn.addEventListener('click', () => settingsModal.classList.add('hidden'));

saveSettingsBtn.addEventListener('click', async () => {
  if (inTauriApp) {
    const saved = await invoke('save_settings', {
      settings: {
        downloadDir: setDownloadDir.value.trim(),
        separateFolders: setSeparateFolders.checked,
        clipboardMonitor: setClipboardMonitor.checked,
        downloadSubtitles: setDownloadSubtitles.checked,
        embedMetadata: setEmbedMetadata.checked,
        autoShutdown: setAutoShutdown.checked,
        maxSpeedKbps: parseInt(setMaxSpeed.value || '0', 10),
        maxConcurrent: parseInt(setMaxConcurrent.value || '3', 10),
        geminiApiKey: setGeminiKey.value.trim(),
        geminiModel: 'gemini-3.5-flash-lite'
      }
    });
    clipboardEnabled = saved.clipboardMonitor;
    saveDir.textContent = `Save to: ${saved.downloadDir}`;
  }
  settingsModal.classList.add('hidden');
});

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
  } catch { /* clipboard permission not granted */ }
});

closeDoneBtn.addEventListener('click', () => {
  miniPlayer.innerHTML = '';
  doneModal.classList.add('hidden');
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

function renderQueue() {
  const list = Array.from(tasks.values()).sort((a, b) => b.createdAt - a.createdAt);
  queueCount.textContent = list.length;

  if (list.length === 0) {
    queueList.innerHTML = '<div class="empty-state">Paste a link above to detect &amp; download.</div>';
    return;
  }

  queueList.innerHTML = list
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

      return `
        <div class="dl-item">
          <div class="dl-top">
            <div class="dl-title">
              <span class="badge ${isTorrent ? 'badge-torrent' : ''}">${t.category}</span>
              <span class="dl-name" title="${t.filename}">${t.filename}</span>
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

async function init() {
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

    await listen('extension-add-url', (e) => {
      if (e.payload?.url) {
        urlInput.value = e.payload.url;
        detectUrl(e.payload.url);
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
