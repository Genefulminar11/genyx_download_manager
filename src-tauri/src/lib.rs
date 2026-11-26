use futures_util::StreamExt;
use reqwest::header::{ACCEPT_RANGES, CONTENT_DISPOSITION, CONTENT_LENGTH, CONTENT_RANGE, CONTENT_TYPE, RANGE};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use tauri::{AppHandle, Emitter, State};
use tokio::fs::OpenOptions;
use tokio::io::{AsyncSeekExt, AsyncWriteExt};
use tokio::sync::{Mutex, watch};
use uuid::Uuid;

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
}

pub struct AppState {
    settings: Arc<Mutex<AppSettings>>,
    history_path: PathBuf,
    client: reqwest::Client,
    tasks: Arc<Mutex<HashMap<String, TaskEntry>>>,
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

    if ct.starts_with("video/") || matches!(ext.as_str(), "mp4" | "mkv" | "webm" | "avi" | "mov" | "flv" | "m4v" | "3gp") {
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

fn find_yt_dlp() -> PathBuf {
    if let Some(home) = dirs::home_dir() {
        let local_bin = home.join(".local").join("bin").join("yt-dlp");
        if local_bin.exists() {
            return local_bin;
        }
    }
    PathBuf::from("yt-dlp")
}

async fn probe_with_yt_dlp(target_url: &str, format_choice: Option<&str>, max_height: Option<u64>) -> Result<ProbeResult, String> {
    let bin = find_yt_dlp();
    let output = tokio::process::Command::new(&bin)
        .args([
            "--dump-single-json",
            "--flat-playlist",
            "--no-warnings",
            target_url,
        ])
        .output()
        .await
        .map_err(|e| format!("Failed to run yt-dlp: {}", e))?;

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

async fn do_probe(client: &reqwest::Client, target_url: &str, format_choice: Option<&str>, max_height: Option<u64>) -> Result<ProbeResult, String> {
    let mut res = client.head(target_url).send().await.map_err(|e| e.to_string())?;
    if res.status().as_u16() == 405 || res.status().as_u16() == 501 || !res.headers().contains_key(CONTENT_LENGTH) {
        if let Ok(r) = client.get(res.url().as_str()).header(RANGE, "bytes=0-0").send().await {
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
        if let Ok(yt) = probe_with_yt_dlp(target_url, format_choice, max_height).await {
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
    // Model is locked to gemini-3.5-flash-lite
    guard.gemini_model = "gemini-3.5-flash-lite".to_string();
    let _ = std::fs::create_dir_all(&guard.download_dir);
    Ok(guard.clone())
}

#[tauri::command]
async fn ai_rename(state: State<'_, AppState>, title: String, category: String) -> Result<String, String> {
    let (api_key, model) = {
        let s = state.settings.lock().await;
        (s.gemini_api_key.clone(), s.gemini_model.clone())
    };
    if api_key.is_empty() {
        return Err("Gemini API key is not set in Settings".into());
    }
    let prompt = format!(
        "Clean and format this {} title into a short, clean filename (no extension, no special characters like / \\ : * ? \" < > |). Return ONLY the cleaned name, nothing else.\nTitle: {}",
        category, title
    );
    let url = format!(
        "https://generativelanguage.googleapis.com/v1beta/models/{}:generateContent?key={}",
        model, api_key
    );
    let body = serde_json::json!({
        "contents": [{ "parts": [{ "text": prompt }] }]
    });
    let res = state
        .client
        .post(&url)
        .header("Content-Type", "application/json")
        .body(body.to_string())
        .send()
        .await
        .map_err(|e| e.to_string())?;
    if !res.status().is_success() {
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
async fn probe_url(state: State<'_, AppState>, url: String) -> Result<ProbeResult, String> {
    do_probe(&state.client, url.trim(), None, None).await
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
async fn start_download(
    app: AppHandle,
    state: State<'_, AppState>,
    url: String,
    filename: Option<String>,
    segments: Option<usize>,
    format_choice: Option<String>,
    max_height: Option<u64>,
) -> Result<DownloadTask, String> {
    let info = do_probe(&state.client, url.trim(), format_choice.as_deref(), max_height).await?;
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
        let base = PathBuf::from(&s.download_dir);
        if s.separate_folders {
            match effective_category.as_str() {
                "video" => base.join("Videos"),
                "audio" => base.join("Music"),
                _ => base,
            }
        } else {
            base
        }
    };
    let _ = std::fs::create_dir_all(&target_dir);
    let dest_path = resolve_unique_path(&target_dir, &desired);
    let final_filename = dest_path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("download")
        .to_string();

    let seg_count = if info.supports_ranges && info.size.unwrap_or(0) > 65536 {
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
        status: "downloading".into(),
        error: None,
        supports_ranges: info.supports_ranges,
        segments: segs,
        dest_path: dest_path.to_string_lossy().to_string(),
        created_at: now_ms(),
    };

    {
        let mut guard = state.tasks.lock().await;
        guard.insert(id.clone(), TaskEntry { task: task.clone(), cancel_tx: None });
        save_history(&state.history_path, &guard);
    }

    spawn_download_task(app, state.client.clone(), state.tasks.clone(), state.history_path.clone(), id);
    Ok(task)
}

fn spawn_download_task(
    app: AppHandle,
    client: reqwest::Client,
    tasks: Arc<Mutex<HashMap<String, TaskEntry>>>,
    history_path: PathBuf,
    id: String,
) {
    tokio::spawn(async move {
        let (cancel_tx, cancel_rx) = watch::channel(false);
        let (final_url, dest_path, supports_ranges, segs) = {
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

        // Speed/ETA ticker
        let tasks_tick = tasks.clone();
        let app_tick = app.clone();
        let id_tick = id.clone();
        let mut rx_tick = cancel_rx.clone();
        tokio::spawn(async move {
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
            let mut rx = cancel_rx.clone();

            handles.push(tokio::spawn(async move {
                let start_pos = seg.start + seg.downloaded;
                let mut req = c.get(&u);
                if supports_ranges {
                    if let Some(end) = seg.end {
                        req = req.header(RANGE, format!("bytes={}-{}", start_pos, end));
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
                }
                entry.task.speed = 0;
                let _ = app.emit("download-update", entry.task.clone());
                save_history(&history_path, &guard);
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
    {
        let mut guard = state.tasks.lock().await;
        let Some(entry) = guard.get_mut(&id) else { return Ok(()) };
        if entry.task.status != "paused" && entry.task.status != "error" {
            return Ok(());
        }
        if !entry.task.supports_ranges {
            entry.task.downloaded = 0;
            for s in &mut entry.task.segments {
                s.downloaded = 0;
                s.status = "pending".into();
            }
        }
    }
    spawn_download_task(app, state.client.clone(), state.tasks.clone(), state.history_path.clone(), id);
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

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let download_dir = dirs::download_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join("AIO-Downloader");
    let _ = std::fs::create_dir_all(&download_dir);

    let client = reqwest::Client::builder()
        .user_agent("AIO-Downloader/1.0 (Tauri; IDM-Engine)")
        .build()
        .expect("Failed to build HTTP client");

    let history_path = download_dir.join("history.json");
    let initial_tasks = load_history(&history_path);

    let state = AppState {
        settings: Arc::new(Mutex::new(AppSettings {
            download_dir: download_dir.to_string_lossy().to_string(),
            separate_folders: true,
            gemini_api_key: "AQ.Ab8RN6JdSwc4eIPRn2BOh8xRICuo1jiQL-48C47uBTgWXhcA2A".to_string(),
            gemini_model: "gemini-3.5-flash-lite".to_string(),
            max_speed_kbps: 0,
            max_concurrent: 3,
            clipboard_monitor: true,
        })),
        history_path,
        client,
        tasks: Arc::new(Mutex::new(initial_tasks)),
    };

    tauri::Builder::default()
        .manage(state)
        .invoke_handler(tauri::generate_handler![
            open_file,
            open_folder,
            get_settings,
            save_settings,
            ai_rename,
            probe_url,
            list_downloads,
            start_download,
            pause_download,
            resume_download,
            cancel_download
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
