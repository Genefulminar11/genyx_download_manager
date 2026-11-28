# Genyx Download Manager (GDM)

Compact, blazing fast, cross-platform IDM-style multi-segment download manager for **Windows, Linux, and Android**.

## Key Features

1. **IDM-Style Multi-Segment Engine**: Splits downloads into 4x / 8x / 16x simultaneous byte-range streams for maximum transfer speeds.
2. **Automatic Content Detection**: Automatically detects file type, MIME type, size, and extracts streaming media (video, audio, playlists) via `yt-dlp`.
3. **Torrent & Magnet Link Support**: Native integration with `aria2c` for BitTorrent and magnet link downloading with real-time speed, peer, and ETA tracking.
4. **Scheduled Downloads**: Schedule downloads to start automatically at a specific time or day.
5. **Auto-Shutdown PC**: Automatically powers off your computer once all queued downloads complete, complete with a 30-second cancellation safety window.
6. **Subtitles & Metadata Embedding**: Automatically downloads `.srt` subtitles for videos and embeds album art thumbnails & ID3 metadata into audio/music files.
7. **Native Desktop Notifications & Chimes**: Native OS notifications and subtle audio chimes alert you immediately upon download completion.
8. **Browser Extension ("Download with Genyx")**: Manifest V3 extension for Chrome, Edge, and Brave with right-click context menu and active-tab URL capture over local port `3845`.
9. **Gemini AI Rename**: Clean and format messy titles into clean filenames using Google's `gemini-3.5-flash-lite`.
10. **Built-in Media Player & Folder Routing**: Mini audio/video player for completed files, automatic routing to `Videos`, `Music`, and `Torrents` subfolders, speed limiter, and clipboard monitor.

---

## Browser Extension Installation (Chrome / Edge / Brave)

1. Open `chrome://extensions` (or `edge://extensions` / `brave://extensions`).
2. Enable **Developer mode** (top right).
3. Click **Load unpacked** (top left).
4. Select the `extension` folder located inside this repository.
5. Right-click any link, video, audio, or page to send it straight to GDM!

---

## Building from Source

### Prerequisites
- Node.js 20+
- Rust stable toolchain (`cargo`)
- `yt-dlp`, `ffmpeg`, and `aria2c` (recommended for full video, audio, and torrent capabilities)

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
