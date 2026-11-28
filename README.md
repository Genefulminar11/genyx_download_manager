<div align="center">

# ⚡ Genyx Download Manager (GDM)

**The modern, blazing fast, all-in-one download manager for Windows, Linux, and Android.**

[![Platform](https://img.shields.io/badge/Platform-Windows%20%7C%20Linux%20%7C%20Android-blue.svg)](#downloads--installation)
[![Built with Tauri v2](https://img.shields.io/badge/Engine-Tauri%20v2%20%2B%20Rust-orange.svg)](https://tauri.app/)
[![License: MIT](https://img.shields.io/badge/License-MIT-green.svg)](LICENSE)
[![GitHub Actions CI](https://github.com/Genefulminar11/genyx_download_manager/actions/workflows/build.yml/badge.svg)](https://github.com/Genefulminar11/genyx_download_manager/actions)

<p align="center">
  <b>IDM-Style Multi-Segment Streaming</b> • 
  <b>Floating Video Grabber</b> • 
  <b>BitTorrent & Magnet Links</b> • 
  <b>Batch Downloader</b> • 
  <b>Gemini AI Renaming</b> • 
  <b>Scheduled Downloads</b> • 
  <b>System Tray & Auto-Shutdown</b>
</p>

---

</div>

## 📑 Table of Contents
- [Overview](#-overview)
- [Feature Breakdown](#-feature-breakdown)
  - [1. High-Speed Multi-Segment Engine](#1-high-speed-multi-segment-engine)
  - [2. Streaming Media & YouTube Extractor](#2-streaming-media--youtube-extractor)
  - [3. Browser Extension & Floating Video Grabber](#3-browser-extension--floating-video-grabber)
  - [4. BitTorrent & Magnet Link Engine](#4-bittorrent--magnet-link-engine)
  - [5. Batch Downloader & Wildcard Generator](#5-batch-downloader--wildcard-generator)
  - [6. Gemini AI Assistant (✨ AI Rename)](#6-gemini-ai-assistant--ai-rename)
  - [7. Scheduled Downloads & Auto-Shutdown](#7-scheduled-downloads--auto-shutdown)
  - [8. Checksum & SHA-256 Integrity Verification](#8-checksum--sha-256-integrity-verification)
  - [9. Safe Archive Auto-Extraction](#9-safe-archive-auto-extraction)
  - [10. Proxy & SOCKS5 Integration](#10-proxy--socks5-integration)
  - [11. Subtitles & Music Metadata Embedding](#11-subtitles--music-metadata-embedding)
  - [12. System Tray & Background Downloading](#12-system-tray--background-downloading)
  - [13. Queue Filters, Live Search & Queue Controls](#13-queue-filters-live-search--queue-controls)
  - [14. Live Bandwidth Sparkline Graph](#14-live-bandwidth-sparkline-graph)
  - [15. AMOLED Dark Mode & Light Mode](#15-amoled-dark-mode--light-mode)
  - [16. Auto-Sorting & Mini Media Player](#16-auto-sorting--mini-media-player)
- [How to Use GDM (Step-by-Step Guide)](#-how-to-use-gdm-step-by-step-guide)
  - [Downloading Direct Links](#downloading-direct-links)
  - [Downloading Videos & Playlists](#downloading-videos--playlists)
  - [Extracting Audio & Music](#extracting-audio--music)
  - [Downloading Torrents & Magnet Links](#downloading-torrents--magnet-links)
  - [Using the Batch Downloader](#using-the-batch-downloader)
  - [Scheduling Downloads](#scheduling-downloads)
  - [Verifying Checksums](#verifying-checksums)
  - [Using Auto-Shutdown Safely](#using-auto-shutdown-safely)
- [Browser Extension Installation](#-browser-extension-installation)
- [Configuration & Settings](#-configuration--settings)
- [Downloads & Installation](#-downloads--installation)
- [Building from Source](#-building-from-source)
- [Architecture & Tech Stack](#-architecture--tech-stack)

---

## 💡 Overview

**Genyx Download Manager (GDM)** is an open-source, resource-light alternative to legacy download managers like Internet Download Manager (IDM) and JDownloader. 

Engineered with **Rust (Tauri v2)** and an asynchronous Tokio network core, GDM delivers maximum transfer speeds with virtually zero memory bloat. Whether you are downloading massive ISOs, multi-gigabyte torrents, YouTube 4K videos, full music albums with cover art, or batches of files, GDM gives you complete control with a clean, modern user interface.

---

## ✨ Feature Breakdown

### 1. High-Speed Multi-Segment Engine
* **Concurrent Byte-Range Slicing**: Splits files into **4x, 8x, or 16x simultaneous connections**. By opening multiple parallel streams to the server, GDM overcomes ISP and server bandwidth throttling, maximizing your network connection speed.
* **Pause, Resume, and Cancel**: Downloads can be paused or resumed at any moment without file corruption.
* **Automatic Fallback**: Automatically detects whether a server supports HTTP `Accept-Ranges`. If range splitting is unsupported, GDM seamlessly downloads the file as a robust single stream.
* **Real-time Metrics**: Displays live transfer rate (KB/s, MB/s), progress percentage, individual segment indicators, and dynamic ETA calculation.

### 2. Streaming Media & YouTube Extractor
* **Powered by `yt-dlp`**: Automatically parses YouTube, Vimeo, Reddit, Twitter/X, Twitch, and thousands of other web media sources.
* **Resolution Picker**: Choose your preferred quality before starting (**4K, 1080p, 720p, 480p, 360p**).
* **Full Playlist Support**: When pasting a playlist URL, GDM loads an interactive checklist of every video. Select all, none, or pick individual tracks to batch download.

### 3. Browser Extension & Floating Video Grabber
* **Floating Video Button Overlay**: Injects an on-screen floating pill directly onto HTML5 video players across the web. Hover to select **`🎬 Video`** or **`🎵 Music (MP3)`** for instant 1-click downloading.
* **Right-Click Context Menus**:
  * *“Download with Genyx (GDM)”* on any hyperlink.
  * *“Download Media with Genyx”* on images, audio, and videos.
  * *“Download Current Page / Video with Genyx”* on active tabs.
* **Session Cookie & User-Agent Forwarding**: Bypasses `401 Unauthorized` and `403 Forbidden` errors on restricted sites (Google Drive large files, Patreon, private communities) by transmitting the browser's active login session cookies to GDM over secure local port `127.0.0.1:3845`.

### 4. BitTorrent & Magnet Link Engine
* **Native `aria2c` Integration**: Paste `magnet:?xt=...` links or point to `.torrent` URLs.
* **P2P Transfer Stats**: Live tracking of peers, seed speed, download speed, and piece verification.
* **Torrents Subfolder Routing**: Automatically places torrent payloads in a dedicated `Torrents` folder.

### 5. Batch Downloader & Wildcard Generator
* **Multi-Line Link Importer**: Paste dozens of URLs simultaneously to queue them all at once.
* **Wildcard Syntax Expansion**: Supports numerical range expressions like `https://example.com/episode_[01-24].mp4` or `https://example.com/file_[1-10].zip`. GDM expands brackets automatically and adds every item to the queue.

### 6. Gemini AI Assistant & Smart Cleaner (✨ AI Rename)
* **Hybrid Dual-Engine Renamer**: Powered by Google's **`gemini-2.0-flash`** model with an instant **Built-in Smart Cleaner fallback**.
* **1-Click Cleanup**: Cleans messy clickbait titles, resolution tags (`[1080p BluRay x264]`), bracket clutter (`(Official Music Video)`, `[HD]`), duplicate trailing descriptors, and illegal characters into clean, readable filenames.
* **Zero Configuration Required**: Works out of the box with the local smart cleaner, or connect your free Google AI Studio key (`AIzaSy...`) in Settings to unlock deep semantic Gemini AI renaming.

### 7. Scheduled Downloads & Auto-Shutdown
* **Time-Based Scheduling**: Select a target time (`HH:MM`) when adding a download. GDM holds the task in a `SCHEDULED` state and automatically starts downloading when the time arrives.
* **Auto-Shutdown Computer**: Turn on *"Auto-shutdown PC when all queue downloads finish"*. When the final active download completes, GDM displays a **30-second warning countdown** with a prominent **"Keep PC Running"** abort button before issuing an OS-level power off (`systemctl poweroff` on Linux, `shutdown /s /t 30` on Windows).

### 8. Checksum & SHA-256 Integrity Verification
* **Pre-Verification**: Input an expected SHA-256 checksum in the download preview box.
* **Streaming Hash Calculation**: GDM streams completed files through Rust's `sha2::Sha256` hasher.
* **Match Status**: Displays a green `✔ Hash Verified` or red `❌ Mismatch` badge, plus a 1-click **"Copy Hash"** button in the completion dialog.

### 9. Safe Archive Auto-Extraction
* **Automatic Unpacking**: Enable *"Auto-extract archives (.zip, .tar.gz)"* in Settings.
* **Protected Extraction**: Safely extracts files into a subfolder named after the archive, guarding against malicious zip-slip vulnerabilities.

### 10. Proxy & SOCKS5 Integration
* **Custom Network Routing**: Configure HTTP, HTTPS, or SOCKS5 proxies (e.g. `socks5://127.0.0.1:1080` or `http://127.0.0.1:8080`) in Settings.
* **Full Pipeline Support**: Applied to standard HTTP downloads, `yt-dlp` stream extraction, and `aria2c` torrent connections.

### 11. Subtitles & Music Metadata Embedding
* **Subtitle Downloads**: Automatically fetches matching `.srt` subtitle files alongside videos.
* **Album Art & ID3 Tags**: When extracting music (MP3/M4A), GDM automatically embeds official high-resolution album thumbnails and ID3 artist/title metadata into the audio file.

### 12. System Tray & Background Downloading
* **Close to Tray**: Closing the window on Linux or Windows minimizes GDM to the system notification tray, keeping downloads active without taking up space on your taskbar.
* **Tray Controls**: Right-click the tray icon to *Open GDM*, *Pause All*, *Resume All*, or *Quit GDM*.

### 13. Queue Filters, Live Search & Queue Controls
* **Category Filters**: Filter downloads by **All**, **Active**, **Completed**, **Scheduled**, **Videos**, **Music**, **Torrents**, or **Archives**.
* **Instant Search Bar**: Filter through hundreds of past downloads by filename in real-time.
* **Global Queue Actions**: 1-click buttons for **Pause All**, **Resume All**, and **Clear Finished**.

### 14. Live Bandwidth Sparkline Graph
* **Real-time Canvas Graph**: A sleek rolling sparkline graph in the header displaying your total live network throughput across all active concurrent streams.

### 15. AMOLED Dark Mode & Light Mode
* **Modern Aesthetic**: Easily toggle between clean light mode and high-contrast AMOLED dark slate (`#0b0f19` / `#131b2e`) via the top bar `🌓 Theme` button.

### 16. Auto-Sorting & Mini Media Player
* **Folder Sorting**:
  * 🎥 `Videos/`
  * 🎵 `Music/`
  * 🧲 `Torrents/`
  * 📄 Base folder for software, documents, and archives.
* **Built-in Mini Player**: Preview downloaded audio and video files directly in GDM without leaving the app.

---

## 📖 How to Use GDM (Step-by-Step Guide)

### Downloading Direct Links
1. Copy any download link to your clipboard. If **Clipboard Monitor** is enabled, GDM automatically detects and pastes the URL.
2. Click **Detect** (or press Enter). GDM inspects the headers to determine filename, file size, MIME type, and range capability.
3. Choose the number of concurrent connections (**4x, 8x, or 16x**).
4. Click **Download**.

### Downloading Videos & Playlists
1. Paste a video link (e.g. YouTube, Vimeo, Reddit) into the URL bar and click **Detect**.
2. **Video Resolution**: Choose your quality (**1080p, 720p, 480p, etc.**).
3. **Playlists**: If the URL is a playlist, an interactive checklist will appear. Check or uncheck tracks, or click **All** / **None**, then click **Download Selected**.

### Extracting Audio & Music
1. Paste any video or music link into the URL input.
2. Under the **Format** dropdown, select **MP3 / M4A (Music)**.
3. Click **Download**. GDM will extract the highest quality audio, embed official album art as the thumbnail, tag the metadata, and save it in your `Music` folder.

### Downloading Torrents & Magnet Links
1. Paste a `magnet:?xt=urn:btih:...` link or `.torrent` URL into the URL input and click **Detect**.
2. Click **Download**. GDM connects to the swarm via `aria2c`, tracking live peers, speed, and percentage. Files are saved in `Torrents`.

### Using the Batch Downloader
1. Click the **📁 Batch** button next to Detect.
2. In the textarea, either:
   - Paste multiple individual links (one per line).
   - Enter a wildcard pattern, e.g.:
     ```text
     https://example.com/files/document_[01-20].pdf
     https://example.com/videos/episode_[1-12].mp4
     ```
3. Watch the counter update (e.g. `20 items to queue`).
4. Select segment count and click **Start Batch Download**.

### Scheduling Downloads
1. In the download preview box, click the **Schedule** time picker and select a time (e.g. `02:30` AM).
2. Click **Download**. The download enters the queue with a `SCHEDULED (02:30 AM)` badge.
3. GDM's background scheduler will automatically start the task when that time is reached. You can also click **Start Now** at any time to override the timer.

### Verifying Checksums
1. When downloading software, ISOs, or ROMs, paste the author's SHA-256 hash into the **Verify Checksum (optional)** input in the preview box.
2. Click **Download**.
3. When finished, GDM computes the hash and displays **`✔ Hash Verified`** or **`❌ Mismatch`**.

### Using Auto-Shutdown Safely
1. Open **⚙ Settings** and check **Auto-shutdown PC when all queue downloads finish**.
2. When the last download completes, an alert modal appears with a 30-second countdown.
3. If you are at your desk, click **Keep PC Running** to cancel the shutdown. If away, your computer safely powers off.

---

## 🧩 Browser Extension Installation

The extension connects Chrome, Microsoft Edge, Brave, and Opera directly to GDM.

1. Open your browser's extension management page:
   - **Chrome**: `chrome://extensions`
   - **Edge**: `edge://extensions`
   - **Brave**: `brave://extensions`
2. Turn ON the **Developer mode** toggle in the top-right corner.
3. Click **Load unpacked** in the top-left corner.
4. Select the [`extension`](file:///home/gene/PROJECTS/AIO-Downloder/extension) folder inside this repository.
5. The Genyx Downloader icon will appear in your browser toolbar.
6. **Usage**:
   - Right-click any link or media file and select **Download with Genyx (GDM)**.
   - When watching streaming videos, click the floating **"⬇ Download"** button on the video player.

---

## ⚙️ Configuration & Settings

Click **⚙ Settings** in the top-right corner to customize your preferences:

| Setting | Default | Description |
| :--- | :--- | :--- |
| **Save Downloads To** | `~/Downloads/Genyx-Downloads` | Root folder where downloaded files are saved. |
| **Separate Subfolders** | `Enabled` | Automatically sorts downloads into `Videos/`, `Music/`, and `Torrents/`. |
| **Clipboard Monitor** | `Enabled` | Automatically scans clipboard for copied URLs when GDM is focused. |
| **Download Subtitles** | `Enabled` | Automatically downloads `.srt` subtitle files alongside videos. |
| **Embed Metadata** | `Enabled` | Embeds album art thumbnails and ID3 metadata into audio files. |
| **Auto-Extract Archives** | `Enabled` | Automatically unpacks `.zip` and `.tar.gz` archives into a dedicated folder. |
| **Auto-Shutdown PC** | `Disabled` | Shuts down the computer after the queue finishes (with a 30s abort dialog). |
| **Proxy Configuration** | `Empty` (Direct) | Supports `socks5://127.0.0.1:1080` or `http://proxy:8080`. |
| **Max Speed** | `0` (Unlimited) | Limits download bandwidth in KB/s. |
| **Max Concurrent** | `3` | Number of simultaneous active downloads (1 to 10). |
| **Gemini API Key** | Pre-configured | API key used for the **✨ AI Rename** feature. |

---

## 📦 Downloads & Installation

Pre-built binaries are generated automatically by GitHub Actions on every release:

* **Windows**: Standalone installer (`.msi`) or portable binary (`.exe`).
* **Linux**:
  * **Debian / Ubuntu**: [`Genyx Download Manager_1.0.0_amd64.deb`](file:///home/gene/PROJECTS/AIO-Downloder/src-tauri/target/release/bundle/deb/Genyx%20Download%20Manager_1.0.0_amd64.deb)
  * **Fedora / RHEL**: [`Genyx Download Manager-1.0.0-1.x86_64.rpm`](file:///home/gene/PROJECTS/AIO-Downloder/src-tauri/target/release/bundle/rpm/Genyx%20Download%20Manager-1.0.0-1.x86_64.rpm)
  * **Universal Linux**: [`Genyx Download Manager_1.0.0_amd64.AppImage`](file:///home/gene/PROJECTS/AIO-Downloder/src-tauri/target/release/bundle/appimage/Genyx%20Download%20Manager_1.0.0_amd64.AppImage)
* **Android**: Standalone APK installer (`.apk`).

Check the [GitHub Releases](https://github.com/Genefulminar11/genyx_download_manager/releases) page for the latest build.

---

## 🛠️ Building from Source

### Prerequisites
* [Node.js](https://nodejs.org/) (v20 or higher)
* [Rust](https://rustup.rs/) (stable toolchain)
* Recommended system utilities: `yt-dlp`, `ffmpeg`, and `aria2c`.

### Linux Build Dependencies
```bash
sudo apt-get update
sudo apt-get install -y libwebkit2gtk-4.1-dev libappindicator3-dev librsvg2-dev patchelf
```

### Run in Development Mode
```bash
git clone https://github.com/Genefulminar11/genyx_download_manager.git
cd genyx_download_manager
npm install
npm run dev
```

### Build Desktop Packages (Linux / Windows)
```bash
npm run build
```
Build outputs are located in `src-tauri/target/release/bundle/`.

### Build Android APK
```bash
npx tauri android init
npx tauri android build --apk
```
The APK is generated in `src-tauri/gen/android/app/build/outputs/apk/universal/release/`.

---

## 🏗️ Architecture & Tech Stack

```mermaid
graph TD
  UI["Frontend (HTML5 / Modern CSS / Vanilla JS)"] -->|Tauri IPC| RustCore["Rust Core Backend (Tauri v2)"]
  BrowserExt["Browser Extension (Manifest V3)"] -->|HTTP / CORS 127.0.0.1:3845| RustCore
  
  subgraph RustCore["GDM Core Engine (Tokio Async Runtime)"]
    HTTP["Multi-Segment HTTP Engine (Reqwest + Rustls)"]
    YTDL["yt-dlp Wrapper (Video, Audio & Subtitles)"]
    ARIA["aria2c Wrapper (BitTorrent & Magnet)"]
    AI["Gemini AI Client (gemini-2.0-flash) & Smart Cleaner"]
    SCHED["Background Scheduler & Auto-Shutdown"]
    HASH["SHA-256 Checksum Engine"]
    UNZIP["Archive Extractor (zip + tar)"]
    TRAY["System Tray & Event Manager"]
  end

  HTTP --> Filesystem["Local Storage (~/Downloads/Genyx-Downloads)"]
  YTDL --> Filesystem
  ARIA --> Filesystem
```

* **Core Runtime**: [Tauri v2](https://tauri.app/) + [Rust](https://www.rust-lang.org/)
* **Asynchronous Networking**: [Tokio](https://tokio.rs/) + [Reqwest](https://docs.rs/reqwest) (Rustls TLS)
* **P2P & Media Engines**: `aria2c`, `yt-dlp`, and `ffmpeg`
* **AI Engine**: Google Gemini API (`gemini-2.0-flash`) + Built-in Smart Local Regex Engine
* **Frontend**: Vanilla Web (ES6+, CSS3, SVG, HTML5 Canvas) — Zero heavy framework overhead!

---

## 📄 License

This project is licensed under the [MIT License](LICENSE).
