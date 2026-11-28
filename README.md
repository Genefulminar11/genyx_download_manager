# Genyx Download Manager (GDM)

Compact, blazing fast, cross-platform IDM-style multi-segment download manager for **Windows, Linux, and Android**.

## Complete Feature Suite

1. **IDM-Style Multi-Segment Engine**: Slices downloads into **4x, 8x, or 16x simultaneous byte-range connections** for maximum transfer speeds.
2. **Automatic Content Detection**: Automatically detects file type, MIME type, size, and extracts streaming media (video, audio, playlists) via `yt-dlp`.
3. **Floating Video Grabber (Browser Extension)**: On-screen floating button overlay (`[🎬 Video]`, `[🎵 Music MP3]`) appears over any HTML5 video player on YouTube, Twitter/X, Reddit, Vimeo, etc.
4. **Session Cookie & User-Agent Forwarding**: Bypasses HTTP 401/403 blocks on restricted or login-protected downloads (Google Drive large files, private sites, Patreon) by forwarding active browser cookies.
5. **BitTorrent & Magnet Link Engine**: Native integration with `aria2c` for BitTorrent and magnet link downloading with real-time speed, peer, and ETA tracking.
6. **Multi-URL Batch Downloader & Wildcard Expander**: Batch modal supporting multi-line URL pasting and range expansion (e.g. `https://example.com/episode_[01-24].mp4`).
7. **Scheduled Downloads**: Schedule downloads to start automatically at a specific time or day.
8. **Auto-Shutdown PC**: Automatically powers off your computer once all queued downloads complete, with a 30-second cancellation safety window.
9. **Checksum & Hash Integrity Verification**: Computes SHA-256 hashes automatically upon completion and verifies against user-provided hashes.
10. **Auto-Extract Archives**: Automatically unpacks `.zip`, `.tar.gz`, and `.tar` archives upon completion into a dedicated folder.
11. **Proxy & SOCKS5 Support**: Route traffic through custom HTTP, HTTPS, or SOCKS5 proxies.
12. **Subtitles & Metadata Embedding**: Automatically downloads `.srt` subtitles for videos and embeds album art thumbnails & ID3 metadata into audio/music files.
13. **System Tray & Background Running**: Minimizes to the system tray on close, with quick tray menu: *Open GDM, Pause All, Resume All, Quit*.
14. **Queue Management & Search**: Live search bar, category filter tabs (*All, Active, Completed, Scheduled, Videos, Music, Torrents, Archives*), plus *Pause All*, *Resume All*, and *Clear Finished*.
15. **Dark Mode & Light Mode**: Seamless AMOLED dark theme and light theme toggle.
16. **Live Bandwidth Sparkline Graph**: Real-time canvas speed graph tracking total network throughput across all active downloads.
17. **Gemini AI Rename**: Clean and format messy titles into clean filenames using Google's `gemini-3.5-flash-lite`.
18. **Built-in Media Player & Folder Routing**: Mini audio/video player for completed files, automatic routing to `Videos`, `Music`, and `Torrents` subfolders, speed limiter, and clipboard monitor.

---

## Browser Extension Installation (Chrome / Edge / Brave / Opera)

1. Open `chrome://extensions` (or `edge://extensions` / `brave://extensions`).
2. Enable **Developer mode** (top right toggle).
3. Click **Load unpacked** (top left).
4. Select the `extension` folder located inside this repository.
5. Enjoy the floating video grabber overlay on streaming videos and right-click context menu integration!

---

## Building from Source

### Prerequisites
- Node.js 20+
- Rust stable toolchain (`cargo`)
- `yt-dlp`, `ffmpeg`, and `aria2c` (recommended for full media & torrent capabilities)

### Development
```bash
npm install
npm run dev
```

### Build Desktop Packages (Linux / Windows)
```bash
npm run build
```
Generates `.deb`, `.rpm`, `.AppImage` (Linux) or `.msi`, `.exe` (Windows).

### Build Android APK
```bash
npx tauri android init
npx tauri android build --apk
```
Outputs APK to `src-tauri/gen/android/app/build/outputs/apk/universal/release/app-universal-release-unsigned.apk`.
