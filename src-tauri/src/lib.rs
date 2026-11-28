use futures_util::StreamExt;
use reqwest::header::{ACCEPT_RANGES, CONTENT_DISPOSITION, CONTENT_LENGTH, CONTENT_RANGE, CONTENT_TYPE, COOKIE, RANGE, USER_AGENT};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use tauri::{AppHandle, Emitter, Manager, State};
use tokio::fs::OpenOptions;
use tokio::io::{AsyncBufReadExt, AsyncReadExt, AsyncSeekExt, AsyncWriteExt};
use tokio::sync::{Mutex, watch};
use uuid::Uuid;

#[cfg(not(any(target_os = "android", target_os = "ios")))]
use tauri::menu::{MenuBuilder, MenuItemBuilder};
#[cfg(not(any(target_os = "android", target_os = "ios")))]
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};

#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PlaylistEntry {
    pub title: String,
    pub url: String,
    pub duration: Option<f64>,
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProbeResult {
    pub url: String,
    pub final_url: String,
    pub filename: String,
    pub content_type: String,
    pub category: String,
    pub size: Option<u64>,
    pub supports_ranges: bool,
    pub is_playlist: bool,
    pub playlist_title: Option<String>,
    pub entries: Vec<PlaylistEntry>,
    pub resolutions: Vec<u64>,
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SegmentInfo {
    pub index: usize,
    pub start: u64,
    pub end: Option<u64>,
    pub downloaded: u64,
    pub total: Option<u64>,
    pub status: String,
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DownloadTask {
    pub id: String,
    pub url: String,
    pub final_url: String,
    pub filename: String,
    pub category: String,
    pub content_type: String,
    pub size: Option<u64>,
    pub downloaded: u64,
    pub progress: f64,
    pub speed: u64,
    pub eta: Option<u64>,
    pub status: String,
    pub error: Option<String>,
    pub supports_ranges: bool,
    pub segments: Vec<SegmentInfo>,
    pub dest_path: String,
    pub created_at: u64,
    pub schedule_time: Option<u64>,
    pub cookies: Option<String>,
    pub user_agent: Option<String>,
    pub expected_hash: Option<String>,
    pub computed_hash: Option<String>,
    pub verified_hash: Option<bool>,
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ListResponse {
    pub download_dir: String,
    pub items: Vec<DownloadTask>,
}

struct TaskEntry {
    task: DownloadTask,
    cancel_tx: Option<watch::Sender<bool>>,
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AppSettings {
    pub download_dir: String,
    pub separate_folders: bool,
    pub gemini_api_key: String,
    pub gemini_model: String,
    pub max_speed_kbps: u64,
    pub max_concurrent: usize,
    pub clipboard_monitor: bool,
    pub auto_shutdown: bool,
    pub download_subtitles: bool,
    pub embed_metadata: bool,
    pub auto_extract: bool,
    pub proxy_url: String,
}

pub struct AppState {
    settings: Arc<Mutex<AppSettings>>,
    settings_path: PathBuf,
    history_path: PathBuf,
    client: Arc<Mutex<reqwest::Client>>,
    tasks: Arc<Mutex<HashMap<String, TaskEntry>>>,
}

fn create_http_client(proxy_url: &str) -> reqwest::Client {
    let mut builder = reqwest::Client::builder()
        .user_agent("Genyx-Download-Manager/1.0 (Tauri; IDM-Engine)");
    let p = proxy_url.trim();
    if !p.is_empty() {
        if let Ok(proxy) = reqwest::Proxy::all(p) {
            builder = builder.proxy(proxy);
        }
    }
    builder.build().unwrap_or_else(|_| reqwest::Client::new())
}

fn save_history(path: &Path, tasks: &HashMap<String, TaskEntry>) {
    let list: Vec<&DownloadTask> = tasks.values().map(|e| &e.task).collect();
    if let Ok(json) = serde_json::to_string_pretty(&list) {
        let _ = std::fs::write(path, json);
    }
}

fn load_history(path: &Path) -> HashMap<String, TaskEntry> {
    let mut map = HashMap::new();
    if let Ok(data) = std::fs::read_to_string(path) {
        if let Ok(list) = serde_json::from_str::<Vec<DownloadTask>>(&data) {
            for mut t in list {
                if t.status == "downloading" {
                    t.status = "paused".into();
                    t.speed = 0;
                }
                map.insert(t.id.clone(), TaskEntry { task: t, cancel_tx: None });
            }
        }
    }
    map
}

fn get_default_download_dir() -> PathBuf {
    #[cfg(target_os = "android")]
    {
        let pub_dl = PathBuf::from("/storage/emulated/0/Download/Genyx-Downloads");
        if std::fs::create_dir_all(&pub_dl).is_ok() {
            return pub_dl;
        }
        let sd_dl = PathBuf::from("/sdcard/Download/Genyx-Downloads");
        if std::fs::create_dir_all(&sd_dl).is_ok() {
            return sd_dl;
        }
        let app_ext = PathBuf::from("/storage/emulated/0/Android/data/com.genyx.gdm/files/Genyx-Downloads");
        if std::fs::create_dir_all(&app_ext).is_ok() {
            return app_ext;
        }
        let internal = PathBuf::from("/data/data/com.genyx.gdm/files/Genyx-Downloads");
        let _ = std::fs::create_dir_all(&internal);
        internal
    }
    #[cfg(not(target_os = "android"))]
    {
        dirs::download_dir()
            .unwrap_or_else(|| dirs::home_dir().unwrap_or_else(|| PathBuf::from(".")))
            .join("Genyx-Downloads")
    }
}

fn get_app_data_dir() -> PathBuf {
    #[cfg(target_os = "android")]
    {
        let internal = PathBuf::from("/data/data/com.genyx.gdm/files");
        if std::fs::create_dir_all(&internal).is_ok() {
            return internal;
        }
        get_default_download_dir()
    }
    #[cfg(not(target_os = "android"))]
    {
        get_default_download_dir()
    }
}

fn load_settings(path: &Path, default_dir: &Path) -> AppSettings {
    let def_str = default_dir.to_string_lossy().to_string();
    if let Ok(data) = std::fs::read_to_string(path) {
        if let Ok(mut s) = serde_json::from_str::<AppSettings>(&data) {
            // Fix invalid, empty, or relative download_dir (like "./Genyx-Downloads")
            if s.download_dir.is_empty() || s.download_dir.starts_with('.') {
                s.download_dir = def_str.clone();
            }
            // Clear any hardcoded dummy placeholder keys
            if s.gemini_api_key == "AQ.Ab8RN6JdSwc4eIPRn2BOh8xRICuo1jiQL-48C47uBTgWXhcA2A" {
                s.gemini_api_key = String::new();
            }
            if s.gemini_model == "gemini-3.5-flash-lite" || s.gemini_model.is_empty() {
                s.gemini_model = "gemini-2.0-flash".to_string();
            }
            return s;
        }
    }
    AppSettings {
        download_dir: def_str,
        separate_folders: true,
        gemini_api_key: "".to_string(),
        gemini_model: "gemini-2.0-flash".to_string(),
        max_speed_kbps: 0,
        max_concurrent: 3,
        clipboard_monitor: true,
        auto_shutdown: false,
        download_subtitles: true,
        embed_metadata: true,
        auto_extract: true,
        proxy_url: "".to_string(),
    }
}

fn save_settings_to_file(path: &Path, s: &AppSettings) {
    if let Ok(json) = serde_json::to_string_pretty(s) {
        let _ = std::fs::write(path, json);
    }
}

fn now_ms() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as u64
}

fn sanitize_filename(name: &str) -> String {
    let cleaned: String = name
        .chars()
        .map(|c| match c {
            '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*' | '\0'..='\x1f' => '_',
            _ => c,
        })
        .collect();
    let trimmed = cleaned.trim();
    if trimmed.is_empty() {
        format!("download_{}", now_ms())
    } else {
        trimmed.chars().take(200).collect()
    }
}

fn detect_category(content_type: &str, filename: &str) -> String {
    let ct = content_type.to_lowercase();
    let ext = Path::new(filename)
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_lowercase();

    if ct.contains("bittorrent") || ext == "torrent" {
        "torrent"
    } else if ct.starts_with("video/") || matches!(ext.as_str(), "mp4" | "mkv" | "webm" | "avi" | "mov" | "flv" | "m4v" | "3gp") {
        "video"
    } else if ct.starts_with("audio/") || matches!(ext.as_str(), "mp3" | "wav" | "flac" | "aac" | "ogg" | "m4a" | "opus") {
        "audio"
    } else if ct.starts_with("image/") || matches!(ext.as_str(), "png" | "jpg" | "jpeg" | "gif" | "webp" | "svg" | "bmp" | "ico" | "avif") {
        "image"
    } else if ct.contains("zip") || ct.contains("rar") || ct.contains("7z") || ct.contains("tar") || ct.contains("gzip") || matches!(ext.as_str(), "zip" | "rar" | "7z" | "tar" | "gz" | "bz2" | "xz" | "iso") {
        "archive"
    } else if ct.contains("android.package-archive") || ct.contains("msdownload") || ct.contains("x-executable") || matches!(ext.as_str(), "apk" | "exe" | "msi" | "dmg" | "deb" | "rpm" | "appimage" | "bin") {
        "software"
    } else if ct.contains("pdf") || ct.contains("msword") || ct.contains("officedocument") || ct.starts_with("text/plain") || matches!(ext.as_str(), "pdf" | "doc" | "docx" | "xls" | "xlsx" | "ppt" | "pptx" | "txt" | "csv" | "json" | "xml" | "md" | "epub") {
        "document"
    } else if ct.starts_with("text/html") || matches!(ext.as_str(), "html" | "htm" | "php" | "asp" | "jsp") {
        "webpage"
    } else {
        "other"
    }
    .to_string()
}

fn extract_filename(headers: &reqwest::header::HeaderMap, final_url: &str) -> String {
    if let Some(disp) = headers.get(CONTENT_DISPOSITION).and_then(|v| v.to_str().ok()) {
        if let Some(idx) = disp.to_lowercase().find("filename=") {
            let part = &disp[idx + 9..];
            let name = part.split(';').next().unwrap_or("").trim().trim_matches('"').trim_matches('\'');
            if !name.is_empty() {
                return sanitize_filename(name);
            }
        }
    }
    if let Ok(parsed) = reqwest::Url::parse(final_url) {
        if let Some(seg) = parsed.path_segments().and_then(|s| s.last()) {
            if !seg.is_empty() {
                return sanitize_filename(seg);
            }
        }
    }
    format!("download_{}", now_ms())
}

fn resolve_unique_path(dir: &Path, filename: &str) -> PathBuf {
    let mut candidate = dir.join(filename);
    if !candidate.exists() {
        return candidate;
    }
    let stem = Path::new(filename).file_stem().and_then(|s| s.to_str()).unwrap_or("download");
    let ext = Path::new(filename).extension().and_then(|s| s.to_str()).unwrap_or("");
    let mut i = 1;
    while candidate.exists() {
        let name = if ext.is_empty() {
            format!("{} ({})", stem, i)
        } else {
            format!("{} ({}).{}", stem, i, ext)
        };
        candidate = dir.join(name);
        i += 1;
    }
    candidate
}

fn find_aria2() -> Option<PathBuf> {
    if let Some(home) = dirs::home_dir() {
        let local_bin = home.join(".local").join("bin").join("aria2c");
        if local_bin.exists() {
            return Some(local_bin);
        }
    }
    if let Ok(p) = std::env::var("PATH") {
        for dir in std::env::split_paths(&p) {
            let cand = dir.join("aria2c");
            if cand.exists() {
                return Some(cand);
            }
            let cand_exe = dir.join("aria2c.exe");
            if cand_exe.exists() {
                return Some(cand_exe);
            }
        }
    }
    None
}

fn find_ffmpeg() -> Option<PathBuf> {
    if let Some(home) = dirs::home_dir() {
        let local_bin = home.join(".local").join("bin").join("ffmpeg");
        if local_bin.exists() {
            return Some(local_bin);
        }
    }
    if let Ok(p) = std::env::var("PATH") {
        for dir in std::env::split_paths(&p) {
            let cand = dir.join("ffmpeg");
            if cand.exists() {
                return Some(cand);
            }
            let cand_exe = dir.join("ffmpeg.exe");
            if cand_exe.exists() {
                return Some(cand_exe);
            }
        }
    }
    None
}

fn percent_decode(input: &str) -> String {
    let mut bytes = Vec::new();
    let mut chars = input.bytes();
    while let Some(b) = chars.next() {
        if b == b'%' {
            let h1 = chars.next().unwrap_or(0);
            let h2 = chars.next().unwrap_or(0);
            let hex_str = [h1, h2];
            if let Ok(s) = std::str::from_utf8(&hex_str) {
                if let Ok(val) = u8::from_str_radix(s, 16) {
                    bytes.push(val);
                    continue;
                }
            }
            bytes.push(b'%');
            if h1 != 0 { bytes.push(h1); }
            if h2 != 0 { bytes.push(h2); }
        } else if b == b'+' {
            bytes.push(b' ');
        } else {
            bytes.push(b);
        }
    }
    String::from_utf8_lossy(&bytes).to_string()
}

fn parse_magnet(url: &str) -> (String, String) {
    let mut name = format!("torrent_{}", now_ms());
    let mut hash = String::new();
    if let Some(pos) = url.find('?') {
        let query = &url[pos + 1..];
        for part in query.split('&') {
            if let Some(val) = part.strip_prefix("dn=") {
                let decoded = percent_decode(val);
                if !decoded.trim().is_empty() {
                    name = sanitize_filename(&decoded);
                }
            } else if let Some(val) = part.strip_prefix("xt=urn:btih:") {
                hash = val.split('&').next().unwrap_or("").to_string();
            }
        }
    }
    if !hash.is_empty() && name.starts_with("torrent_") {
        name = format!("torrent_{}", &hash[..hash.len().min(8)]);
    }
    (name, hash)
}

fn parse_size_str(s: &str) -> u64 {
    let s = s.trim();
    if s.is_empty() { return 0; }
    let num_part: String = s.chars().take_while(|c| c.is_ascii_digit() || *c == '.').collect();
    let unit_part: String = s.chars().skip_while(|c| c.is_ascii_digit() || *c == '.').collect();
    let val: f64 = num_part.parse().unwrap_or(0.0);
    let mult: f64 = match unit_part.to_lowercase().as_str() {
        "b" => 1.0,
        "k" | "kib" | "kb" => 1024.0,
        "m" | "mib" | "mb" => 1024.0 * 1024.0,
        "g" | "gib" | "gb" => 1024.0 * 1024.0 * 1024.0,
        "t" | "tib" | "tb" => 1024.0 * 1024.0 * 1024.0 * 1024.0,
        _ => 1.0,
    };
    (val * mult) as u64
}

fn parse_eta_str(s: &str) -> Option<u64> {
    let s = s.trim();
    if s.ends_with('s') {
        s.trim_end_matches('s').parse().ok()
    } else if s.ends_with('m') {
        s.trim_end_matches('m').parse::<u64>().ok().map(|m| m * 60)
    } else if s.ends_with('h') {
        s.trim_end_matches('h').parse::<u64>().ok().map(|h| h * 3600)
    } else {
        None
    }
}

fn parse_aria2_progress(line: &str) -> Option<(u64, Option<u64>, f64, u64, Option<u64>)> {
    let start = line.find("[#")?;
    let seg = &line[start..];
    let first_space = seg.find(' ')?;
    let after_hash = &seg[first_space + 1..];

    let slash = after_hash.find('/')?;
    let down_str = &after_hash[..slash];

    let after_slash = &after_hash[slash + 1..];
    let end_total = after_slash.find(|c: char| c == '(' || c.is_whitespace()).unwrap_or(after_slash.len());
    let total_str = &after_slash[..end_total];

    let downloaded = parse_size_str(down_str);
    let total = if total_str == "0B" || total_str.is_empty() { None } else { Some(parse_size_str(total_str)) };

    let progress = if let Some(open) = after_hash.find('(') {
        if let Some(close) = after_hash[open..].find("%)") {
            let pct_str = &after_hash[open + 1..open + close];
            pct_str.trim().parse::<f64>().unwrap_or(0.0)
        } else {
            0.0
        }
    } else if let Some(tot) = total {
        if tot > 0 { ((downloaded as f64 / tot as f64) * 100.0).min(100.0) } else { 0.0 }
    } else {
        0.0
    };

    let speed = if let Some(dl_idx) = seg.find("DL:") {
        let after_dl = &seg[dl_idx + 3..];
        let end_dl = after_dl.find(|c: char| c.is_whitespace() || c == ']').unwrap_or(after_dl.len());
        parse_size_str(&after_dl[..end_dl])
    } else {
        0
    };

    let eta = if let Some(eta_idx) = seg.find("ETA:") {
        let after_eta = &seg[eta_idx + 4..];
        let end_eta = after_eta.find(|c: char| c.is_whitespace() || c == ']').unwrap_or(after_eta.len());
        parse_eta_str(&after_eta[..end_eta])
    } else {
        None
    };

    Some((downloaded, total, progress, speed, eta))
}

fn find_yt_dlp() -> PathBuf {
    if let Some(home) = dirs::home_dir() {
        let local_bin = home.join(".local").join("bin").join("yt-dlp");
        if local_bin.exists() {
            return local_bin;
        }
    }
    PathBuf::from("yt-dlp")
}

async fn compute_file_sha256(path: &Path) -> Result<String, String> {
    let mut file = tokio::fs::File::open(path).await.map_err(|e| e.to_string())?;
    let mut hasher = Sha256::new();
    let mut buffer = [0u8; 65536];
    loop {
        let n = file.read(&mut buffer).await.map_err(|e| e.to_string())?;
        if n == 0 { break; }
        hasher.update(&buffer[..n]);
    }
    let res = hasher.finalize();
    Ok(format!("{:x}", res))
}

fn extract_archive(dest_path: &Path) -> Result<(), String> {
    let stem = dest_path.file_stem().and_then(|s| s.to_str()).unwrap_or("extracted");
    let parent = dest_path.parent().unwrap_or(Path::new("."));
    let out_dir = parent.join(stem);
    let _ = std::fs::create_dir_all(&out_dir);

    let filename = dest_path.file_name().and_then(|n| n.to_str()).unwrap_or("").to_lowercase();
    if filename.ends_with(".zip") {
        let file = std::fs::File::open(dest_path).map_err(|e| e.to_string())?;
        let mut archive = zip::ZipArchive::new(file).map_err(|e| e.to_string())?;
        for i in 0..archive.len() {
            let mut file = archive.by_index(i).map_err(|e| e.to_string())?;
            let outpath = match file.enclosed_name() {
                Some(path) => out_dir.join(path),
                None => continue,
            };
            if file.name().ends_with('/') {
                let _ = std::fs::create_dir_all(&outpath);
            } else {
                if let Some(p) = outpath.parent() {
                    let _ = std::fs::create_dir_all(p);
                }
                let mut outfile = std::fs::File::create(&outpath).map_err(|e| e.to_string())?;
                std::io::copy(&mut file, &mut outfile).map_err(|e| e.to_string())?;
            }
        }
        Ok(())
    } else if filename.ends_with(".tar.gz") || filename.ends_with(".tgz") || filename.ends_with(".tar") {
        #[cfg(any(target_os = "linux", target_os = "macos", target_os = "windows"))]
        {
            let _ = std::process::Command::new("tar")
                .arg("-xf")
                .arg(dest_path)
                .arg("-C")
                .arg(&out_dir)
                .status();
        }
        Ok(())
    } else {
        Ok(())
    }
}

async fn probe_with_yt_dlp(
    target_url: &str,
    format_choice: Option<&str>,
    max_height: Option<u64>,
    cookies: Option<&str>,
    proxy_url: Option<&str>,
) -> Result<ProbeResult, String> {
    let bin = find_yt_dlp();
    let mut cmd = tokio::process::Command::new(&bin);
    cmd.args(["--dump-single-json", "--flat-playlist", "--no-warnings"]);

    if let Some(c) = cookies {
        if !c.trim().is_empty() {
            cmd.args(["--add-header", &format!("Cookie: {}", c)]);
        }
    }
    if let Some(p) = proxy_url {
        if !p.trim().is_empty() {
            cmd.args(["--proxy", p]);
        }
    }

    cmd.arg(target_url);

    let output = cmd.output().await.map_err(|e| format!("Failed to run yt-dlp: {}", e))?;

    if !output.status.success() {
        let err = String::from_utf8_lossy(&output.stderr);
        return Err(format!("yt-dlp error: {}", err.lines().next().unwrap_or("unknown")));
    }

    let json: serde_json::Value =
        serde_json::from_slice(&output.stdout).map_err(|e| format!("Invalid yt-dlp JSON: {}", e))?;

    if json.get("_type").and_then(|v| v.as_str()) == Some("playlist") {
        let playlist_title = json
            .get("title")
            .and_then(|v| v.as_str())
            .unwrap_or("Playlist")
            .to_string();
        let entries: Vec<PlaylistEntry> = json
            .get("entries")
            .and_then(|v| v.as_array())
            .map(|arr| {
                arr.iter()
                    .filter_map(|item| {
                        let url = item
                            .get("url")
                            .or_else(|| item.get("webpage_url"))
                            .and_then(|v| v.as_str())?
                            .to_string();
                        let full_url = if url.starts_with("http") {
                            url
                        } else {
                            format!("https://www.youtube.com/watch?v={}", url)
                        };
                        let title = item
                            .get("title")
                            .and_then(|v| v.as_str())
                            .unwrap_or("Track")
                            .to_string();
                        let duration = item.get("duration").and_then(|v| v.as_f64());
                        Some(PlaylistEntry {
                            title,
                            url: full_url,
                            duration,
                        })
                    })
                    .collect()
            })
            .unwrap_or_default();

        return Ok(ProbeResult {
            url: target_url.to_string(),
            final_url: target_url.to_string(),
            filename: sanitize_filename(&playlist_title),
            content_type: "playlist".into(),
            category: "playlist".into(),
            size: None,
            supports_ranges: true,
            is_playlist: true,
            playlist_title: Some(playlist_title),
            entries,
            resolutions: vec![1080, 720, 480, 360],
        });
    }

    let title = json.get("title").and_then(|v| v.as_str()).unwrap_or("video");
    let mut ext = json.get("ext").and_then(|v| v.as_str()).unwrap_or("mp4").to_string();
    let mut direct_url = json.get("url").and_then(|v| v.as_str()).map(|s| s.to_string());
    let exact_size = json.get("filesize").and_then(|v| v.as_u64());
    let mut size = exact_size.or_else(|| json.get("filesize_approx").and_then(|v| v.as_u64()));
    let mut has_exact_size = exact_size.is_some();

    let mut resolutions: Vec<u64> = Vec::new();
    if let Some(formats) = json.get("formats").and_then(|v| v.as_array()) {
        for f in formats {
            if f.get("url").and_then(|v| v.as_str()).is_some()
                && f.get("vcodec").and_then(|v| v.as_str()) != Some("none")
            {
                if let Some(h) = f.get("height").and_then(|v| v.as_u64()) {
                    if h > 0 && !resolutions.contains(&h) {
                        resolutions.push(h);
                    }
                }
            }
        }
        resolutions.sort_unstable_by(|a, b| b.cmp(a));
    }

    let target_h = max_height.unwrap_or(720);
    if direct_url.is_none() || format_choice == Some("mp3") || max_height.is_some() {
        if let Some(formats) = json.get("formats").and_then(|v| v.as_array()) {
            let best_fmt = if format_choice == Some("mp3") {
                formats
                    .iter()
                    .rev()
                    .find(|f| {
                        f.get("url").and_then(|v| v.as_str()).is_some()
                            && f.get("vcodec").and_then(|v| v.as_str()) == Some("none")
                            && f.get("acodec").and_then(|v| v.as_str()) != Some("none")
                    })
                    .or_else(|| formats.iter().rev().find(|f| f.get("url").and_then(|v| v.as_str()).is_some()))
            } else {
                formats
                    .iter()
                    .rev()
                    .find(|f| {
                        f.get("url").and_then(|v| v.as_str()).is_some()
                            && f.get("ext").and_then(|v| v.as_str()) == Some("mp4")
                            && f.get("acodec").and_then(|v| v.as_str()) != Some("none")
                            && f.get("vcodec").and_then(|v| v.as_str()) != Some("none")
                            && f.get("height").and_then(|v| v.as_u64()).unwrap_or(0) <= target_h
                    })
                    .or_else(|| {
                        formats.iter().rev().find(|f| {
                            f.get("url").and_then(|v| v.as_str()).is_some()
                                && f.get("ext").and_then(|v| v.as_str()) == Some("mp4")
                                && f.get("acodec").and_then(|v| v.as_str()) != Some("none")
                                && f.get("vcodec").and_then(|v| v.as_str()) != Some("none")
                        })
                    })
                    .or_else(|| formats.iter().rev().find(|f| f.get("url").and_then(|v| v.as_str()).is_some()))
            };

            if let Some(f) = best_fmt {
                direct_url = f.get("url").and_then(|v| v.as_str()).map(|s| s.to_string());
                if let Some(e) = f.get("ext").and_then(|v| v.as_str()) {
                    ext = e.to_string();
                }
                let f_exact = f.get("filesize").and_then(|v| v.as_u64());
                has_exact_size = f_exact.is_some();
                size = f_exact.or_else(|| f.get("filesize_approx").and_then(|v| v.as_u64()));
            }
        }
    }

    let direct_url = direct_url.ok_or_else(|| "No direct stream URL found".to_string())?;
    let filename = sanitize_filename(&format!("{}.{}", title, ext));
    let category = detect_category("", &filename);

    Ok(ProbeResult {
        url: target_url.to_string(),
        final_url: direct_url,
        filename,
        content_type: format!("video/{}", ext),
        category,
        size,
        supports_ranges: has_exact_size,
        is_playlist: false,
        playlist_title: None,
        entries: vec![],
        resolutions,
    })
}

async fn do_probe(
    client: &reqwest::Client,
    target_url: &str,
    format_choice: Option<&str>,
    max_height: Option<u64>,
    cookies: Option<&str>,
    user_agent: Option<&str>,
    proxy_url: Option<&str>,
) -> Result<ProbeResult, String> {
    if target_url.starts_with("magnet:") || target_url.ends_with(".torrent") || target_url.contains(".torrent?") {
        let filename = if target_url.starts_with("magnet:") {
            parse_magnet(target_url).0
        } else {
            let base = target_url.split('?').next().unwrap_or(target_url);
            let name = Path::new(base).file_name().and_then(|s| s.to_str()).unwrap_or("file.torrent");
            sanitize_filename(name)
        };
        return Ok(ProbeResult {
            url: target_url.to_string(),
            final_url: target_url.to_string(),
            filename,
            content_type: "application/x-bittorrent".into(),
            category: "torrent".into(),
            size: None,
            supports_ranges: true,
            is_playlist: false,
            playlist_title: None,
            entries: vec![],
            resolutions: vec![],
        });
    }

    let mut req = client.head(target_url);
    if let Some(c) = cookies {
        if !c.trim().is_empty() {
            req = req.header(COOKIE, c);
        }
    }
    if let Some(ua) = user_agent {
        if !ua.trim().is_empty() {
            req = req.header(USER_AGENT, ua);
        }
    }

    let mut res = req.send().await.map_err(|e| e.to_string())?;
    if res.status().as_u16() == 405 || res.status().as_u16() == 501 || !res.headers().contains_key(CONTENT_LENGTH) {
        let mut get_req = client.get(res.url().as_str()).header(RANGE, "bytes=0-0");
        if let Some(c) = cookies {
            if !c.trim().is_empty() { get_req = get_req.header(COOKIE, c); }
        }
        if let Some(ua) = user_agent {
            if !ua.trim().is_empty() { get_req = get_req.header(USER_AGENT, ua); }
        }
        if let Ok(r) = get_req.send().await {
            if r.status().as_u16() == 206 || r.status().is_success() {
                res = r;
            }
        }
    }
    if !res.status().is_success() && res.status().as_u16() != 206 {
        return Err(format!("Server responded with HTTP {}", res.status()));
    }

    let final_url = res.url().to_string();
    let headers = res.headers();
    let content_type = headers
        .get(CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("application/octet-stream")
        .split(';')
        .next()
        .unwrap_or("application/octet-stream")
        .trim()
        .to_string();

    let filename = extract_filename(headers, &final_url);

    let mut size: Option<u64> = None;
    if let Some(cr) = headers.get(CONTENT_RANGE).and_then(|v| v.to_str().ok()) {
        if let Some(total_str) = cr.split('/').last() {
            if let Ok(total) = total_str.parse::<u64>() {
                size = Some(total);
            }
        }
    }
    if size.is_none() {
        if let Some(cl) = headers.get(CONTENT_LENGTH).and_then(|v| v.to_str().ok()) {
            if let Ok(len) = cl.parse::<u64>() {
                if len > 0 {
                    size = Some(len);
                }
            }
        }
    }

    let supports_ranges = headers
        .get(ACCEPT_RANGES)
        .and_then(|v| v.to_str().ok())
        .map(|v| v.eq_ignore_ascii_case("bytes"))
        .unwrap_or(false)
        || res.status().as_u16() == 206;

    let category = detect_category(&content_type, &filename);

    if category == "webpage" || content_type.starts_with("text/html") {
        if let Ok(yt) = probe_with_yt_dlp(target_url, format_choice, max_height, cookies, proxy_url).await {
            return Ok(yt);
        }
    }

    Ok(ProbeResult {
        url: target_url.to_string(),
        final_url,
        filename,
        content_type,
        category,
        size,
        supports_ranges,
        is_playlist: false,
        playlist_title: None,
        entries: vec![],
        resolutions: vec![],
    })
}

#[tauri::command]
async fn open_file(path: String) -> Result<(), String> {
    #[cfg(target_os = "linux")]
    let cmd = ("xdg-open", vec![path]);
    #[cfg(target_os = "windows")]
    let cmd = ("cmd", vec!["/C".to_string(), "start".to_string(), "".to_string(), path]);
    #[cfg(target_os = "macos")]
    let cmd = ("open", vec![path]);

    #[cfg(any(target_os = "linux", target_os = "windows", target_os = "macos"))]
    tokio::process::Command::new(cmd.0)
        .args(&cmd.1)
        .spawn()
        .map_err(|e| e.to_string())?;

    #[cfg(not(any(target_os = "linux", target_os = "windows", target_os = "macos")))]
    let _ = path;

    Ok(())
}

#[tauri::command]
async fn open_folder(path: String) -> Result<(), String> {
    let dir = Path::new(&path)
        .parent()
        .map(|p| p.to_string_lossy().to_string())
        .unwrap_or(path);
    open_file(dir).await
}

#[tauri::command]
async fn pick_folder() -> Result<String, String> {
    #[cfg(target_os = "android")]
    {
        let p = get_default_download_dir();
        let _ = std::fs::create_dir_all(&p);
        Ok(p.to_string_lossy().to_string())
    }
    #[cfg(target_os = "linux")]
    {
        let out = std::process::Command::new("zenity")
            .args(&["--file-selection", "--directory", "--title=Select Download Folder"])
            .output();
        if let Ok(o) = out {
            if o.status.success() {
                let s = String::from_utf8_lossy(&o.stdout).trim().to_string();
                if !s.is_empty() {
                    return Ok(s);
                }
            }
        }
        let out_kd = std::process::Command::new("kdialog")
            .args(&["--getexistingdirectory"])
            .output();
        if let Ok(o) = out_kd {
            if o.status.success() {
                let s = String::from_utf8_lossy(&o.stdout).trim().to_string();
                if !s.is_empty() {
                    return Ok(s);
                }
            }
        }
        let def = get_default_download_dir();
        Ok(def.to_string_lossy().to_string())
    }
    #[cfg(target_os = "windows")]
    {
        let script = r#"Add-Type -AssemblyName System.Windows.Forms; $f = New-Object System.Windows.Forms.FolderBrowserDialog; if ($f.ShowDialog() -eq 'OK') { Write-Output $f.SelectedPath }"#;
        let out = std::process::Command::new("powershell")
            .args(&["-NoProfile", "-Command", script])
            .output();
        if let Ok(o) = out {
            if o.status.success() {
                let s = String::from_utf8_lossy(&o.stdout).trim().to_string();
                if !s.is_empty() {
                    return Ok(s);
                }
            }
        }
        let def = get_default_download_dir();
        Ok(def.to_string_lossy().to_string())
    }
    #[cfg(target_os = "macos")]
    {
        let out = std::process::Command::new("osascript")
            .args(&["-e", "POSIX path of (choose folder with prompt \"Select Download Folder\")"])
            .output();
        if let Ok(o) = out {
            if o.status.success() {
                let s = String::from_utf8_lossy(&o.stdout).trim().to_string();
                if !s.is_empty() {
                    return Ok(s);
                }
            }
        }
        let def = get_default_download_dir();
        Ok(def.to_string_lossy().to_string())
    }
    #[cfg(not(any(target_os = "android", target_os = "linux", target_os = "windows", target_os = "macos")))]
    {
        let def = get_default_download_dir();
        Ok(def.to_string_lossy().to_string())
    }
}

#[tauri::command]
async fn get_settings(state: State<'_, AppState>) -> Result<AppSettings, String> {
    Ok(state.settings.lock().await.clone())
}

#[tauri::command]
async fn save_settings(state: State<'_, AppState>, settings: AppSettings) -> Result<AppSettings, String> {
    let mut guard = state.settings.lock().await;
    guard.download_dir = settings.download_dir.trim().to_string();
    guard.separate_folders = settings.separate_folders;
    guard.gemini_api_key = settings.gemini_api_key.trim().to_string();
    guard.max_speed_kbps = settings.max_speed_kbps;
    guard.max_concurrent = settings.max_concurrent.clamp(1, 10);
    guard.clipboard_monitor = settings.clipboard_monitor;
    guard.auto_shutdown = settings.auto_shutdown;
    guard.download_subtitles = settings.download_subtitles;
    guard.embed_metadata = settings.embed_metadata;
    guard.auto_extract = settings.auto_extract;
    guard.proxy_url = settings.proxy_url.trim().to_string();
    guard.gemini_model = if settings.gemini_model.is_empty() || settings.gemini_model == "gemini-3.5-flash-lite" {
        "gemini-2.0-flash".to_string()
    } else {
        settings.gemini_model.trim().to_string()
    };

    let _ = std::fs::create_dir_all(&guard.download_dir);
    save_settings_to_file(&state.settings_path, &guard);

    // Update client if proxy changed
    let new_client = create_http_client(&guard.proxy_url);
    *state.client.lock().await = new_client;

    Ok(guard.clone())
}

#[tauri::command]
async fn shutdown_pc() -> Result<(), String> {
    #[cfg(target_os = "linux")]
    let cmd = ("systemctl", vec!["poweroff".to_string()]);
    #[cfg(target_os = "windows")]
    let cmd = ("shutdown", vec!["/s".to_string(), "/t".to_string(), "30".to_string()]);
    #[cfg(target_os = "macos")]
    let cmd = ("osascript", vec!["-e".to_string(), "tell app \"System Events\" to shut down".to_string()]);

    #[cfg(any(target_os = "linux", target_os = "windows", target_os = "macos"))]
    tokio::process::Command::new(cmd.0)
        .args(&cmd.1)
        .spawn()
        .map_err(|e| e.to_string())?;

    #[cfg(not(any(target_os = "linux", target_os = "windows", target_os = "macos")))]
    {
        // Android fallback (no-op)
    }

    Ok(())
}

#[tauri::command]
async fn ai_rename(state: State<'_, AppState>, title: String, category: String) -> Result<String, String> {
    let (api_key, model) = {
        let s = state.settings.lock().await;
        (s.gemini_api_key.clone(), s.gemini_model.clone())
    };
    if api_key.is_empty() || api_key == "AQ.Ab8RN6JdSwc4eIPRn2BOh8xRICuo1jiQL-48C47uBTgWXhcA2A" {
        return Err("Gemini API key is not configured in Settings".into());
    }
    let effective_model = if model.is_empty() || model == "gemini-3.5-flash-lite" {
        "gemini-2.0-flash"
    } else {
        &model
    };
    let prompt = format!(
        "Clean and format this {} title into a short, clean filename (no extension, no special characters like / \\ : * ? \" < > |). Return ONLY the cleaned name, nothing else.\nTitle: {}",
        category, title
    );
    let url = format!(
        "https://generativelanguage.googleapis.com/v1beta/models/{}:generateContent?key={}",
        effective_model, api_key
    );
    let body = serde_json::json!({
        "contents": [{ "parts": [{ "text": prompt }] }]
    });

    let client = state.client.lock().await.clone();
    let res = client
        .post(&url)
        .header("Content-Type", "application/json")
        .body(body.to_string())
        .send()
        .await
        .map_err(|e| e.to_string())?;
    if !res.status().is_success() {
        if res.status().as_u16() == 401 {
            return Err("Gemini API error: HTTP 401 Unauthorized (Invalid or expired Gemini API key. Please check Settings ⚙️)".into());
        }
        return Err(format!("Gemini API error: HTTP {}", res.status()));
    }
    let bytes = res.bytes().await.map_err(|e| e.to_string())?;
    let json: serde_json::Value = serde_json::from_slice(&bytes).map_err(|e| e.to_string())?;
    let text = json["candidates"][0]["content"]["parts"][0]["text"]
        .as_str()
        .ok_or_else(|| "No suggestion returned by Gemini".to_string())?;
    Ok(sanitize_filename(text.trim()))
}

#[tauri::command]
async fn probe_url(
    state: State<'_, AppState>,
    url: String,
    format_choice: Option<String>,
    max_height: Option<u64>,
    cookies: Option<String>,
    user_agent: Option<String>,
) -> Result<ProbeResult, String> {
    let client = state.client.lock().await.clone();
    let proxy = state.settings.lock().await.proxy_url.clone();
    do_probe(
        &client,
        url.trim(),
        format_choice.as_deref(),
        max_height,
        cookies.as_deref(),
        user_agent.as_deref(),
        Some(&proxy),
    ).await
}

#[tauri::command]
async fn compute_hash(path: String) -> Result<String, String> {
    compute_file_sha256(Path::new(&path)).await
}

#[tauri::command]
async fn list_downloads(state: State<'_, AppState>) -> Result<ListResponse, String> {
    let download_dir = state.settings.lock().await.download_dir.clone();
    let guard = state.tasks.lock().await;
    let items = guard.values().map(|e| e.task.clone()).collect();
    Ok(ListResponse {
        download_dir,
        items,
    })
}

#[tauri::command]
async fn pause_all(app: AppHandle, state: State<'_, AppState>) -> Result<(), String> {
    let mut guard = state.tasks.lock().await;
    for entry in guard.values_mut() {
        if entry.task.status == "downloading" {
            entry.task.status = "paused".into();
            entry.task.speed = 0;
            if let Some(tx) = entry.cancel_tx.take() {
                let _ = tx.send(true);
            }
            let _ = app.emit("download-update", entry.task.clone());
        }
    }
    save_history(&state.history_path, &guard);
    Ok(())
}

#[tauri::command]
async fn resume_all(app: AppHandle, state: State<'_, AppState>) -> Result<(), String> {
    let ids: Vec<String> = {
        let guard = state.tasks.lock().await;
        guard.values()
            .filter(|e| e.task.status == "paused" || e.task.status == "error")
            .map(|e| e.task.id.clone())
            .collect()
    };
    for id in ids {
        let _ = resume_download(app.clone(), state.clone(), id).await;
    }
    Ok(())
}

#[tauri::command]
async fn clear_completed(app: AppHandle, state: State<'_, AppState>) -> Result<(), String> {
    let mut guard = state.tasks.lock().await;
    guard.retain(|_, entry| entry.task.status != "completed");
    save_history(&state.history_path, &guard);
    let _ = app.emit("queue-refresh", ());
    Ok(())
}

fn check_auto_shutdown(app: &AppHandle, tasks: &HashMap<String, TaskEntry>, settings: &Arc<Mutex<AppSettings>>) {
    let any_active = tasks.values().any(|e| e.task.status == "downloading" || e.task.status == "scheduled");
    if !any_active && !tasks.is_empty() {
        let settings = settings.clone();
        let app = app.clone();
        tauri::async_runtime::spawn(async move {
            let auto_sd = settings.lock().await.auto_shutdown;
            if auto_sd {
                let _ = app.emit("auto-shutdown-trigger", 30u32);
            }
        });
    }
}

#[tauri::command]
async fn start_download(
    app: AppHandle,
    state: State<'_, AppState>,
    url: String,
    filename: Option<String>,
    segments: Option<usize>,
    format_choice: Option<String>,
    max_height: Option<u64>,
    schedule_time: Option<u64>,
    cookies: Option<String>,
    user_agent: Option<String>,
    expected_hash: Option<String>,
) -> Result<DownloadTask, String> {
    let client = state.client.lock().await.clone();
    let proxy = state.settings.lock().await.proxy_url.clone();
    let info = do_probe(
        &client,
        url.trim(),
        format_choice.as_deref(),
        max_height,
        cookies.as_deref(),
        user_agent.as_deref(),
        Some(&proxy),
    ).await?;

    let id = Uuid::new_v4().to_string()[..8].to_string();
    let is_audio = format_choice.as_deref() == Some("mp3") || info.category == "audio";
    let effective_category = if is_audio { "audio".to_string() } else { info.category.clone() };

    let mut desired = filename
        .filter(|f| !f.trim().is_empty())
        .map(|f| sanitize_filename(&f))
        .unwrap_or(info.filename);

    if is_audio && !desired.to_lowercase().ends_with(".mp3") && !desired.to_lowercase().ends_with(".m4a") {
        let stem = Path::new(&desired).file_stem().and_then(|s| s.to_str()).unwrap_or(&desired);
        desired = format!("{}.m4a", stem);
    }

    let target_dir = {
        let s = state.settings.lock().await;
        let base = if s.download_dir.is_empty() || s.download_dir.starts_with('.') {
            get_default_download_dir()
        } else {
            PathBuf::from(&s.download_dir)
        };
        let chosen = if s.separate_folders {
            match effective_category.as_str() {
                "video" => base.join("Videos"),
                "audio" => base.join("Music"),
                "torrent" => base.join("Torrents"),
                _ => base,
            }
        } else {
            base
        };
        if std::fs::create_dir_all(&chosen).is_ok() {
            chosen
        } else {
            let def_base = get_default_download_dir();
            let def_dir = if s.separate_folders {
                match effective_category.as_str() {
                    "video" => def_base.join("Videos"),
                    "audio" => def_base.join("Music"),
                    "torrent" => def_base.join("Torrents"),
                    _ => def_base,
                }
            } else {
                def_base
            };
            let _ = std::fs::create_dir_all(&def_dir);
            def_dir
        }
    };
    let _ = std::fs::create_dir_all(&target_dir);
    let dest_path = resolve_unique_path(&target_dir, &desired);
    let final_filename = dest_path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("download")
        .to_string();

    let seg_count = if info.supports_ranges && info.size.unwrap_or(0) > 65536 && info.category != "torrent" {
        segments.unwrap_or(8).clamp(1, 16)
    } else {
        1
    };

    let segs = if let Some(total) = info.size {
        if seg_count == 1 {
            vec![SegmentInfo {
                index: 0,
                start: 0,
                end: Some(total - 1),
                downloaded: 0,
                total: Some(total),
                status: "pending".into(),
            }]
        } else {
            let chunk = total / seg_count as u64;
            (0..seg_count)
                .map(|i| {
                    let start = i as u64 * chunk;
                    let end = if i == seg_count - 1 { total - 1 } else { (i as u64 + 1) * chunk - 1 };
                    SegmentInfo {
                        index: i,
                        start,
                        end: Some(end),
                        downloaded: 0,
                        total: Some(end - start + 1),
                        status: "pending".into(),
                    }
                })
                .collect()
        }
    } else {
        vec![SegmentInfo {
            index: 0,
            start: 0,
            end: None,
            downloaded: 0,
            total: None,
            status: "pending".into(),
        }]
    };

    let is_scheduled = schedule_time.map_or(false, |ts| ts > now_ms());
    let initial_status = if is_scheduled { "scheduled".to_string() } else { "downloading".to_string() };

    let task = DownloadTask {
        id: id.clone(),
        url: url.trim().to_string(),
        final_url: info.final_url,
        filename: final_filename,
        category: info.category,
        content_type: info.content_type,
        size: info.size,
        downloaded: 0,
        progress: 0.0,
        speed: 0,
        eta: None,
        status: initial_status,
        error: None,
        supports_ranges: info.supports_ranges,
        segments: segs,
        dest_path: dest_path.to_string_lossy().to_string(),
        created_at: now_ms(),
        schedule_time,
        cookies,
        user_agent,
        expected_hash,
        computed_hash: None,
        verified_hash: None,
    };

    {
        let mut guard = state.tasks.lock().await;
        guard.insert(id.clone(), TaskEntry { task: task.clone(), cancel_tx: None });
        save_history(&state.history_path, &guard);
    }

    if !is_scheduled {
        if task.category == "torrent" {
            spawn_aria2_task(app, state.tasks.clone(), state.settings.clone(), state.history_path.clone(), id);
        } else {
            spawn_download_task(app, client, state.tasks.clone(), state.settings.clone(), state.history_path.clone(), id);
        }
    } else {
        let _ = app.emit("download-update", task.clone());
    }

    Ok(task)
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BatchItem {
    pub url: String,
    pub filename: Option<String>,
}

#[tauri::command]
async fn batch_start_download(
    app: AppHandle,
    state: State<'_, AppState>,
    items: Vec<BatchItem>,
    segments: Option<usize>,
    format_choice: Option<String>,
    max_height: Option<u64>,
    schedule_time: Option<u64>,
    cookies: Option<String>,
    user_agent: Option<String>,
) -> Result<Vec<DownloadTask>, String> {
    let mut started = Vec::new();
    for item in items {
        if item.url.trim().is_empty() { continue; }
        if let Ok(task) = start_download(
            app.clone(),
            state.clone(),
            item.url,
            item.filename,
            segments,
            format_choice.clone(),
            max_height,
            schedule_time,
            cookies.clone(),
            user_agent.clone(),
            None,
        ).await {
            started.push(task);
        }
    }
    Ok(started)
}

fn spawn_aria2_task(
    app: AppHandle,
    tasks: Arc<Mutex<HashMap<String, TaskEntry>>>,
    settings: Arc<Mutex<AppSettings>>,
    history_path: PathBuf,
    id: String,
) {
    tauri::async_runtime::spawn(async move {
        let (cancel_tx, mut cancel_rx) = watch::channel(false);
        let (url, dest_path, filename) = {
            let mut guard = tasks.lock().await;
            let Some(entry) = guard.get_mut(&id) else { return };
            entry.cancel_tx = Some(cancel_tx);
            entry.task.status = "downloading".into();
            entry.task.error = None;
            let _ = app.emit("download-update", entry.task.clone());
            (entry.task.url.clone(), entry.task.dest_path.clone(), entry.task.filename.clone())
        };

        let aria2 = match find_aria2() {
            Some(p) => p,
            None => {
                let mut guard = tasks.lock().await;
                if let Some(entry) = guard.get_mut(&id) {
                    entry.task.status = "error".into();
                    entry.task.error = Some("aria2c not found. Please install aria2c for torrent downloads.".into());
                    let _ = app.emit("download-update", entry.task.clone());
                }
                return;
            }
        };

        let dest_dir = Path::new(&dest_path).parent().unwrap_or(Path::new(".")).to_path_buf();
        let _ = std::fs::create_dir_all(&dest_dir);

        let proxy = settings.lock().await.proxy_url.clone();

        let mut cmd = tokio::process::Command::new(&aria2);
        cmd.arg(format!("--dir={}", dest_dir.display()))
            .arg("--summary-interval=1")
            .arg("--enable-rpc=false")
            .arg("--seed-time=0")
            .arg("--file-allocation=none")
            .arg("--allow-overwrite=true");

        if !proxy.trim().is_empty() {
            cmd.arg(format!("--all-proxy={}", proxy.trim()));
        }

        cmd.arg(&url);

        if !url.starts_with("magnet:") {
            cmd.arg(format!("--out={}", filename));
        }

        cmd.stdout(std::process::Stdio::piped())
            .stderr(std::process::Stdio::piped());

        let mut child = match cmd.spawn() {
            Ok(c) => c,
            Err(e) => {
                let mut guard = tasks.lock().await;
                if let Some(entry) = guard.get_mut(&id) {
                    entry.task.status = "error".into();
                    entry.task.error = Some(format!("Failed to start aria2c: {}", e));
                    let _ = app.emit("download-update", entry.task.clone());
                }
                return;
            }
        };

        let stdout = child.stdout.take();
        if let Some(out) = stdout {
            let reader = tokio::io::BufReader::new(out);
            let mut lines = reader.lines();
            loop {
                tokio::select! {
                    _ = cancel_rx.changed() => {
                        let _ = child.kill().await;
                        return;
                    }
                    line = lines.next_line() => {
                        match line {
                            Ok(Some(l)) => {
                                if let Some((dl, total, pct, sp, eta)) = parse_aria2_progress(&l) {
                                    let mut guard = tasks.lock().await;
                                    if let Some(entry) = guard.get_mut(&id) {
                                        if entry.task.status != "downloading" { break; }
                                        entry.task.downloaded = dl;
                                        if let Some(tot) = total {
                                            entry.task.size = Some(tot);
                                        }
                                        entry.task.progress = pct;
                                        entry.task.speed = sp;
                                        entry.task.eta = eta;
                                        let _ = app.emit("download-update", entry.task.clone());
                                    }
                                }
                            }
                            Ok(None) => break,
                            Err(_) => break,
                        }
                    }
                }
            }
        }

        let status = child.wait().await;
        let mut guard = tasks.lock().await;
        if let Some(entry) = guard.get_mut(&id) {
            if entry.task.status == "downloading" {
                match status {
                    Ok(s) if s.success() => {
                        entry.task.status = "completed".into();
                        entry.task.progress = 100.0;
                        entry.task.speed = 0;
                        entry.task.eta = Some(0);
                    }
                    Ok(s) => {
                        entry.task.status = "error".into();
                        entry.task.error = Some(format!("aria2 exited with code {:?}", s.code()));
                    }
                    Err(e) => {
                        entry.task.status = "error".into();
                        entry.task.error = Some(e.to_string());
                    }
                }
                entry.task.speed = 0;
                let _ = app.emit("download-update", entry.task.clone());
                save_history(&history_path, &guard);
                check_auto_shutdown(&app, &guard, &settings);
            }
        }
    });
}

fn spawn_download_task(
    app: AppHandle,
    client: reqwest::Client,
    tasks: Arc<Mutex<HashMap<String, TaskEntry>>>,
    settings: Arc<Mutex<AppSettings>>,
    history_path: PathBuf,
    id: String,
) {
    tauri::async_runtime::spawn(async move {
        let (cancel_tx, cancel_rx) = watch::channel(false);
        let (final_url, dest_path, supports_ranges, segs, category, orig_url, cookies, user_agent, expected_hash) = {
            let mut guard = tasks.lock().await;
            let Some(entry) = guard.get_mut(&id) else { return };
            entry.cancel_tx = Some(cancel_tx);
            entry.task.status = "downloading".into();
            entry.task.error = None;
            let _ = app.emit("download-update", entry.task.clone());
            (
                entry.task.final_url.clone(),
                entry.task.dest_path.clone(),
                entry.task.supports_ranges,
                entry.task.segments.clone(),
                entry.task.category.clone(),
                entry.task.url.clone(),
                entry.task.cookies.clone(),
                entry.task.user_agent.clone(),
                entry.task.expected_hash.clone(),
            )
        };

        let file_res = OpenOptions::new()
            .create(true)
            .read(true)
            .write(true)
            .open(&dest_path)
            .await;

        let file = match file_res {
            Ok(f) => Arc::new(Mutex::new(f)),
            Err(e) => {
                let mut guard = tasks.lock().await;
                if let Some(entry) = guard.get_mut(&id) {
                    entry.task.status = "error".into();
                    entry.task.error = Some(e.to_string());
                    let _ = app.emit("download-update", entry.task.clone());
                }
                return;
            }
        };

        let tasks_tick = tasks.clone();
        let app_tick = app.clone();
        let id_tick = id.clone();
        let mut rx_tick = cancel_rx.clone();
        tauri::async_runtime::spawn(async move {
            let mut last_bytes = 0u64;
            let mut interval = tokio::time::interval(std::time::Duration::from_millis(500));
            loop {
                tokio::select! {
                    _ = interval.tick() => {
                        let mut guard = tasks_tick.lock().await;
                        let Some(entry) = guard.get_mut(&id_tick) else { break };
                        if entry.task.status != "downloading" { break; }
                        let delta = entry.task.downloaded.saturating_sub(last_bytes);
                        last_bytes = entry.task.downloaded;
                        entry.task.speed = delta * 2;
                        entry.task.eta = match (entry.task.size, entry.task.speed) {
                            (Some(sz), sp) if sp > 0 => Some(sz.saturating_sub(entry.task.downloaded) / sp),
                            _ => None,
                        };
                        let _ = app_tick.emit("download-update", entry.task.clone());
                    }
                    _ = rx_tick.changed() => break,
                }
            }
        });

        let mut handles = Vec::new();
        for seg in segs {
            if seg.status == "done" {
                continue;
            }
            let c = client.clone();
            let u = final_url.clone();
            let f = file.clone();
            let t = tasks.clone();
            let tid = id.clone();
            let ck = cookies.clone();
            let ua = user_agent.clone();
            let mut rx = cancel_rx.clone();

            handles.push(tauri::async_runtime::spawn(async move {
                let start_pos = seg.start + seg.downloaded;
                let mut req = c.get(&u);
                if supports_ranges {
                    if let Some(end) = seg.end {
                        req = req.header(RANGE, format!("bytes={}-{}", start_pos, end));
                    }
                }
                if let Some(ref cookie_str) = ck {
                    if !cookie_str.trim().is_empty() {
                        req = req.header(COOKIE, cookie_str);
                    }
                }
                if let Some(ref ua_str) = ua {
                    if !ua_str.trim().is_empty() {
                        req = req.header(USER_AGENT, ua_str);
                    }
                }

                let res = req.send().await.map_err(|e| e.to_string())?;
                if !res.status().is_success() && res.status().as_u16() != 206 {
                    return Err(format!("HTTP {} on segment {}", res.status(), seg.index));
                }

                let mut stream = res.bytes_stream();
                let mut write_pos = start_pos;
                loop {
                    tokio::select! {
                        _ = rx.changed() => {
                            return Ok(());
                        }
                        item = stream.next() => {
                            match item {
                                Some(Ok(chunk)) => {
                                    {
                                        let mut fh = f.lock().await;
                                        fh.seek(std::io::SeekFrom::Start(write_pos)).await.map_err(|e| e.to_string())?;
                                        fh.write_all(&chunk).await.map_err(|e| e.to_string())?;
                                    }
                                    let len = chunk.len() as u64;
                                    write_pos += len;
                                    let mut guard = t.lock().await;
                                    if let Some(entry) = guard.get_mut(&tid) {
                                        if let Some(s) = entry.task.segments.get_mut(seg.index) {
                                            s.downloaded += len;
                                            s.status = "downloading".into();
                                        }
                                        entry.task.downloaded += len;
                                        if let Some(sz) = entry.task.size {
                                            entry.task.progress = ((entry.task.downloaded as f64 / sz as f64) * 100.0).min(100.0);
                                        }
                                    }
                                }
                                Some(Err(e)) => return Err(e.to_string()),
                                None => {
                                    let mut guard = t.lock().await;
                                    if let Some(entry) = guard.get_mut(&tid) {
                                        if let Some(s) = entry.task.segments.get_mut(seg.index) {
                                            s.status = "done".into();
                                        }
                                    }
                                    return Ok(());
                                }
                            }
                        }
                    }
                }
            }));
        }

        let mut first_err: Option<String> = None;
        for h in handles {
            match h.await {
                Ok(Ok(())) => {}
                Ok(Err(e)) => if first_err.is_none() { first_err = Some(e); },
                Err(e) => if first_err.is_none() { first_err = Some(e.to_string()); },
            }
        }

        {
            let mut fh = file.lock().await;
            let _ = fh.flush().await;
        }

        let (download_subs, embed_meta, auto_extract_enabled) = {
            let s = settings.lock().await;
            (s.download_subtitles, s.embed_metadata, s.auto_extract)
        };

        // Post-processing: Subtitles
        if download_subs && (category == "video" || orig_url.contains("youtube.com") || orig_url.contains("youtu.be")) {
            let yt_bin = find_yt_dlp();
            if yt_bin.exists() {
                let dest_stem = Path::new(&dest_path).with_extension("");
                let out_template = format!("{}.%(ext)s", dest_stem.display());
                let _ = tokio::process::Command::new(&yt_bin)
                    .args([
                        "--skip-download",
                        "--write-subs",
                        "--write-auto-subs",
                        "--sub-lang", "en.*,en",
                        "--convert-subs", "srt",
                        "-o", &out_template,
                        &orig_url,
                    ])
                    .spawn();
            }
        }

        // Post-processing: Audio album art & ID3 metadata embedding
        if embed_meta && category == "audio" {
            let yt_bin = find_yt_dlp();
            let ffmpeg_bin = find_ffmpeg();
            if yt_bin.exists() && ffmpeg_bin.is_some() && (orig_url.contains("youtube.com") || orig_url.contains("youtu.be")) {
                let _ = tokio::process::Command::new(&yt_bin)
                    .args([
                        "--skip-download",
                        "--embed-thumbnail",
                        "--embed-metadata",
                        &orig_url,
                    ])
                    .spawn();
            }
        }

        // Post-processing: Auto-extract archive
        if auto_extract_enabled && category == "archive" && first_err.is_none() {
            let _ = extract_archive(Path::new(&dest_path));
        }

        // Checksum verification
        let hash_val = if first_err.is_none() {
            compute_file_sha256(Path::new(&dest_path)).await.ok()
        } else {
            None
        };

        let mut guard = tasks.lock().await;
        if let Some(entry) = guard.get_mut(&id) {
            if entry.task.status == "downloading" {
                if let Some(err) = first_err {
                    entry.task.status = "error".into();
                    entry.task.error = Some(err);
                } else {
                    entry.task.status = "completed".into();
                    entry.task.progress = 100.0;
                    entry.task.eta = Some(0);
                    if let Some(h) = hash_val {
                        entry.task.computed_hash = Some(h.clone());
                        if let Some(ref exp) = expected_hash {
                            entry.task.verified_hash = Some(h.eq_ignore_ascii_case(exp.trim()));
                        }
                    }
                }
                entry.task.speed = 0;
                let _ = app.emit("download-update", entry.task.clone());
                save_history(&history_path, &guard);
                check_auto_shutdown(&app, &guard, &settings);
            }
        }
    });
}

#[tauri::command]
async fn pause_download(app: AppHandle, state: State<'_, AppState>, id: String) -> Result<(), String> {
    let mut guard = state.tasks.lock().await;
    if let Some(entry) = guard.get_mut(&id) {
        if entry.task.status == "downloading" {
            entry.task.status = "paused".into();
            entry.task.speed = 0;
            if let Some(tx) = entry.cancel_tx.take() {
                let _ = tx.send(true);
            }
            let _ = app.emit("download-update", entry.task.clone());
        }
    }
    Ok(())
}

#[tauri::command]
async fn resume_download(app: AppHandle, state: State<'_, AppState>, id: String) -> Result<(), String> {
    let is_torrent = {
        let mut guard = state.tasks.lock().await;
        let Some(entry) = guard.get_mut(&id) else { return Ok(()) };
        if entry.task.status != "paused" && entry.task.status != "error" && entry.task.status != "scheduled" {
            return Ok(());
        }
        if !entry.task.supports_ranges && entry.task.category != "torrent" {
            entry.task.downloaded = 0;
            for s in &mut entry.task.segments {
                s.downloaded = 0;
                s.status = "pending".into();
            }
        }
        entry.task.category == "torrent"
    };

    if is_torrent {
        spawn_aria2_task(app, state.tasks.clone(), state.settings.clone(), state.history_path.clone(), id);
    } else {
        let client = state.client.lock().await.clone();
        spawn_download_task(app, client, state.tasks.clone(), state.settings.clone(), state.history_path.clone(), id);
    }
    Ok(())
}

#[tauri::command]
async fn cancel_download(app: AppHandle, state: State<'_, AppState>, id: String) -> Result<(), String> {
    let mut guard = state.tasks.lock().await;
    if let Some(mut entry) = guard.remove(&id) {
        if let Some(tx) = entry.cancel_tx.take() {
            let _ = tx.send(true);
        }
        let _ = tokio::fs::remove_file(&entry.task.dest_path).await;
        save_history(&state.history_path, &guard);
        let _ = app.emit("download-removed", id);
    }
    Ok(())
}

fn spawn_extension_listener(app: AppHandle) {
    tauri::async_runtime::spawn(async move {
        let listener = match tokio::net::TcpListener::bind("127.0.0.1:3845").await {
            Ok(l) => l,
            Err(e) => {
                eprintln!("[GDM Extension Server] Failed to bind 127.0.0.1:3845: {}", e);
                return;
            }
        };

        loop {
            let (mut socket, _) = match listener.accept().await {
                Ok(conn) => conn,
                Err(_) => continue,
            };

            let app_handle = app.clone();
            tauri::async_runtime::spawn(async move {
                let mut buf = [0u8; 8192];
                let n = match socket.read(&mut buf).await {
                    Ok(n) if n > 0 => n,
                    _ => return,
                };
                let req = String::from_utf8_lossy(&buf[..n]);

                if req.starts_with("OPTIONS") {
                    let resp = "HTTP/1.1 200 OK\r\n\
                                Access-Control-Allow-Origin: *\r\n\
                                Access-Control-Allow-Methods: GET, POST, OPTIONS\r\n\
                                Access-Control-Allow-Headers: Content-Type\r\n\
                                Content-Length: 0\r\n\r\n";
                    let _ = socket.write_all(resp.as_bytes()).await;
                    return;
                }

                if req.starts_with("GET /api/ping") {
                    let body = r#"{"status":"pong","app":"Genyx Download Manager","version":"1.0.0"}"#;
                    let resp = format!(
                        "HTTP/1.1 200 OK\r\n\
                         Access-Control-Allow-Origin: *\r\n\
                         Content-Type: application/json\r\n\
                         Content-Length: {}\r\n\r\n{}",
                        body.len(),
                        body
                    );
                    let _ = socket.write_all(resp.as_bytes()).await;
                    return;
                }

                if req.starts_with("POST /api/add") {
                    let mut payload: serde_json::Value = serde_json::Value::Null;
                    if let Some(body_start) = req.find("\r\n\r\n") {
                        let body = &req[body_start + 4..];
                        if let Ok(val) = serde_json::from_str::<serde_json::Value>(body.trim()) {
                            payload = val;
                        }
                    }

                    if let Some(u) = payload.get("url").and_then(|v| v.as_str()) {
                        let cookies = payload.get("cookies").and_then(|v| v.as_str()).map(|s| s.to_string());
                        let user_agent = payload.get("userAgent").and_then(|v| v.as_str()).map(|s| s.to_string());
                        let _ = app_handle.emit("extension-add-url", serde_json::json!({
                            "url": u,
                            "cookies": cookies,
                            "userAgent": user_agent,
                        }));
                        let resp_body = format!(r#"{{"status":"ok","url":{}}}"#, serde_json::to_string(&u).unwrap_or_default());
                        let resp = format!(
                            "HTTP/1.1 200 OK\r\n\
                             Access-Control-Allow-Origin: *\r\n\
                             Content-Type: application/json\r\n\
                             Content-Length: {}\r\n\r\n{}",
                            resp_body.len(),
                            resp_body
                        );
                        let _ = socket.write_all(resp.as_bytes()).await;
                    } else {
                        let resp_body = r#"{"error":"missing url in body"}"#;
                        let resp = format!(
                            "HTTP/1.1 400 Bad Request\r\n\
                             Access-Control-Allow-Origin: *\r\n\
                             Content-Type: application/json\r\n\
                             Content-Length: {}\r\n\r\n{}",
                            resp_body.len(),
                            resp_body
                        );
                        let _ = socket.write_all(resp.as_bytes()).await;
                    }
                    return;
                }

                let not_found = "HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\n\r\n";
                let _ = socket.write_all(not_found.as_bytes()).await;
            });
        }
    });
}

fn spawn_scheduler_ticker(
    app: AppHandle,
    tasks: Arc<Mutex<HashMap<String, TaskEntry>>>,
    settings: Arc<Mutex<AppSettings>>,
    history_path: PathBuf,
    client: Arc<Mutex<reqwest::Client>>,
) {
    tauri::async_runtime::spawn(async move {
        let mut interval = tokio::time::interval(std::time::Duration::from_secs(3));
        loop {
            interval.tick().await;
            let due_ids: Vec<String> = {
                let guard = tasks.lock().await;
                let now = now_ms();
                guard.values()
                    .filter(|e| e.task.status == "scheduled" && e.task.schedule_time.map_or(false, |t| t <= now))
                    .map(|e| e.task.id.clone())
                    .collect()
            };

            for id in due_ids {
                let is_torrent = {
                    let mut guard = tasks.lock().await;
                    if let Some(e) = guard.get_mut(&id) {
                        e.task.status = "downloading".into();
                        let _ = app.emit("download-update", e.task.clone());
                        e.task.category == "torrent"
                    } else {
                        false
                    }
                };
                if is_torrent {
                    spawn_aria2_task(app.clone(), tasks.clone(), settings.clone(), history_path.clone(), id);
                } else {
                    let c = client.lock().await.clone();
                    spawn_download_task(app.clone(), c, tasks.clone(), settings.clone(), history_path.clone(), id);
                }
            }
        }
    });
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let download_dir = get_default_download_dir();
    let _ = std::fs::create_dir_all(&download_dir);

    let data_dir = get_app_data_dir();
    let _ = std::fs::create_dir_all(&data_dir);

    let history_path = data_dir.join("history.json");
    let settings_path = data_dir.join("settings.json");
    let initial_tasks = load_history(&history_path);
    let initial_settings = load_settings(&settings_path, &download_dir);

    let client = create_http_client(&initial_settings.proxy_url);
    let client_arc = Arc::new(Mutex::new(client));
    let tasks_arc = Arc::new(Mutex::new(initial_tasks));
    let settings_arc = Arc::new(Mutex::new(initial_settings));

    let state = AppState {
        settings: settings_arc.clone(),
        settings_path,
        history_path: history_path.clone(),
        client: client_arc.clone(),
        tasks: tasks_arc.clone(),
    };

    let tasks_for_setup = tasks_arc.clone();
    let settings_for_setup = settings_arc.clone();
    let client_for_setup = client_arc.clone();
    let history_for_setup = history_path.clone();

    tauri::Builder::default()
        .manage(state)
        .setup(move |app| {
            let handle = app.handle().clone();
            spawn_extension_listener(handle.clone());
            spawn_scheduler_ticker(
                handle.clone(),
                tasks_for_setup,
                settings_for_setup,
                history_for_setup,
                client_for_setup,
            );

            #[cfg(not(any(target_os = "android", target_os = "ios")))]
            {
                let show_i = MenuItemBuilder::with_id("show", "Show GDM").build(app)?;
                let pause_i = MenuItemBuilder::with_id("pause_all", "Pause All").build(app)?;
                let resume_i = MenuItemBuilder::with_id("resume_all", "Resume All").build(app)?;
                let quit_i = MenuItemBuilder::with_id("quit", "Quit GDM").build(app)?;
                let menu = MenuBuilder::new(app)
                    .items(&[&show_i, &pause_i, &resume_i])
                    .separator()
                    .item(&quit_i)
                    .build()?;

                if let Some(icon) = app.default_window_icon().cloned() {
                    let _tray = TrayIconBuilder::new()
                        .icon(icon)
                        .menu(&menu)
                        .tooltip("Genyx Download Manager (GDM)")
                        .on_menu_event(move |app, event| {
                            match event.id.as_ref() {
                                "show" => {
                                    if let Some(win) = app.get_webview_window("main") {
                                        let _ = win.show();
                                        let _ = win.set_focus();
                                    }
                                }
                                "pause_all" => {
                                    let _ = app.emit("tray-pause-all", ());
                                }
                                "resume_all" => {
                                    let _ = app.emit("tray-resume-all", ());
                                }
                                "quit" => {
                                    app.exit(0);
                                }
                                _ => {}
                            }
                        })
                        .on_tray_icon_event(|tray, event| {
                            if let TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } = event {
                                let app = tray.app_handle();
                                if let Some(win) = app.get_webview_window("main") {
                                    let _ = win.show();
                                    let _ = win.set_focus();
                                }
                            }
                        })
                        .build(app)?;
                }
            }

            Ok(())
        })
        .on_window_event(|window, event| {
            if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                #[cfg(not(any(target_os = "android", target_os = "ios")))]
                {
                    let _ = window.hide();
                    api.prevent_close();
                }
            }
        })
        .invoke_handler(tauri::generate_handler![
            open_file,
            open_folder,
            pick_folder,
            get_settings,
            save_settings,
            ai_rename,
            probe_url,
            compute_hash,
            list_downloads,
            start_download,
            batch_start_download,
            pause_download,
            resume_download,
            cancel_download,
            pause_all,
            resume_all,
            clear_completed,
            shutdown_pc
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
