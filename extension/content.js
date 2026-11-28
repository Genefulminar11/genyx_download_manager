// Genyx Download Manager (GDM) - Floating Video Grabber Content Script

(function () {
  const attachedVideos = new WeakSet();

  function createGrabber(video) {
    if (attachedVideos.has(video)) return;
    attachedVideos.add(video);

    // Parent container setup
    const parent = video.parentElement;
    if (!parent) return;

    const pos = window.getComputedStyle(parent).position;
    if (pos === 'static') {
      parent.style.position = 'relative';
    }

    const container = document.createElement('div');
    container.className = 'gdm-video-grabber-container';

    container.innerHTML = `
      <div class="gdm-grabber-btn">
        <svg class="gdm-grabber-logo" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.5">
          <path d="M21 15v4a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2v-4"></path>
          <polyline points="7 10 12 15 17 10"></polyline>
          <line x1="12" y1="15" x2="12" y2="3"></line>
        </svg>
        <span>Download</span>
      </div>
      <div class="gdm-grabber-menu">
        <button class="gdm-menu-item" data-fmt="mp4">
          <span>🎬 Video (Full Quality)</span>
        </button>
        <button class="gdm-menu-item" data-fmt="mp3">
          <span>🎵 Audio Only (MP3)</span>
        </button>
      </div>
    `;

    // Handle clicks
    container.querySelectorAll('.gdm-menu-item').forEach((btn) => {
      btn.addEventListener('click', (e) => {
        e.stopPropagation();
        e.preventDefault();
        const fmt = btn.getAttribute('data-fmt');
        const src = video.currentSrc || video.src || window.location.href;
        triggerDownload(src, fmt);
      });
    });

    const mainBtn = container.querySelector('.gdm-grabber-btn');
    mainBtn.addEventListener('click', (e) => {
      e.stopPropagation();
      e.preventDefault();
      const src = video.currentSrc || video.src || window.location.href;
      triggerDownload(src, 'mp4');
    });

    parent.appendChild(container);
  }

  function triggerDownload(url, format) {
    chrome.runtime.sendMessage({
      action: 'download',
      url: url,
      pageUrl: window.location.href,
      format: format,
      title: document.title
    });
  }

  function scanForVideos() {
    const videos = document.querySelectorAll('video');
    videos.forEach((video) => {
      if (video.offsetWidth > 160 && video.offsetHeight > 100) {
        createGrabber(video);
      }
    });
  }

  // Scan immediately and observe dynamic video additions
  scanForVideos();
  const observer = new MutationObserver(() => scanForVideos());
  observer.observe(document.body, { childList: true, subtree: true });
})();
