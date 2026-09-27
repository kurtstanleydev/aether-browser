use chrono::Utc;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use uuid::Uuid;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DownloadItem {
    pub id: String,
    pub filename: String,
    pub url: String,
    pub file_path: String,
    pub total_bytes: u64,
    pub downloaded_bytes: u64,
    pub speed_bps: u64,
    pub progress_percent: f64,
    pub status: String, // "downloading" | "completed" | "cancelled" | "failed"
    pub start_time: i64,
    pub eta_seconds: Option<u64>,
    pub error_message: Option<String>,
}

pub struct DownloadManager {
    items: Mutex<HashMap<String, DownloadItem>>,
    active_cancel_tokens: Mutex<HashMap<String, Arc<AtomicBool>>>,
}

impl DownloadManager {
    pub fn new() -> Self {
        Self {
            items: Mutex::new(HashMap::new()),
            active_cancel_tokens: Mutex::new(HashMap::new()),
        }
    }

    /// Resolves the default user Downloads directory on Windows
    pub fn get_default_downloads_dir() -> PathBuf {
        if let Ok(profile) = std::env::var("USERPROFILE") {
            let path = PathBuf::from(profile).join("Downloads");
            if path.exists() {
                return path;
            }
        }
        std::env::temp_dir()
    }

    /// Derives a clean filename from a URL or fallback
    pub fn extract_filename_from_url(url_str: &str, fallback: Option<&str>) -> String {
        if let Some(fb) = fallback {
            if !fb.trim().is_empty() {
                return fb.trim().to_string();
            }
        }

        if let Ok(parsed) = url::Url::parse(url_str) {
            if let Some(mut segments) = parsed.path_segments() {
                if let Some(last) = segments.next_back() {
                    let cleaned = last.split('?').next().unwrap_or("").trim();
                    if !cleaned.is_empty() {
                        return cleaned.to_string();
                    }
                }
            }
        }

        format!("download_{}.bin", &Uuid::new_v4().to_string()[..8])
    }

    /// Called by WebviewBuilder::on_download Requested event
    pub fn register_requested(&self, url: &str, dest: &Path) -> DownloadItem {
        let filename = dest
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("download")
            .to_string();

        let item = DownloadItem {
            id: Uuid::new_v4().to_string(),
            filename,
            url: url.to_string(),
            file_path: dest.to_string_lossy().to_string(),
            total_bytes: 0,
            downloaded_bytes: 0,
            speed_bps: 0,
            progress_percent: 0.0,
            status: "downloading".to_string(),
            start_time: Utc::now().timestamp(),
            eta_seconds: None,
            error_message: None,
        };

        if let Ok(mut map) = self.items.lock() {
            map.insert(item.id.clone(), item.clone());
        }

        item
    }

    /// Called by WebviewBuilder::on_download Finished event
    pub fn register_finished(&self, url: &str, path: Option<&Path>, success: bool) {
        if let Ok(mut map) = self.items.lock() {
            for item in map.values_mut() {
                if item.url == url && item.status == "downloading" {
                    item.status = if success {
                        "completed".to_string()
                    } else {
                        "failed".to_string()
                    };
                    item.progress_percent = if success { 100.0 } else { 0.0 };
                    if let Some(p) = path {
                        item.file_path = p.to_string_lossy().to_string();
                        if let Ok(meta) = std::fs::metadata(p) {
                            item.total_bytes = meta.len();
                            item.downloaded_bytes = meta.len();
                        }
                    }
                    item.speed_bps = 0;
                    item.eta_seconds = None;
                    break;
                }
            }
        }
    }

    /// Manually start streaming a file download from a direct URL
    pub fn start_manual_download(
        self: &Arc<Self>,
        url_str: String,
        custom_name: Option<String>,
    ) -> Result<DownloadItem, String> {
        let downloads_dir = Self::get_default_downloads_dir();
        let filename = Self::extract_filename_from_url(&url_str, custom_name.as_deref());
        let target_path = downloads_dir.join(&filename);

        let download_id = Uuid::new_v4().to_string();
        let cancel_token = Arc::new(AtomicBool::new(false));

        if let Ok(mut tokens) = self.active_cancel_tokens.lock() {
            tokens.insert(download_id.clone(), cancel_token.clone());
        }

        let item = DownloadItem {
            id: download_id.clone(),
            filename: filename.clone(),
            url: url_str.clone(),
            file_path: target_path.to_string_lossy().to_string(),
            total_bytes: 0,
            downloaded_bytes: 0,
            speed_bps: 0,
            progress_percent: 0.0,
            status: "downloading".to_string(),
            start_time: Utc::now().timestamp(),
            eta_seconds: None,
            error_message: None,
        };

        if let Ok(mut map) = self.items.lock() {
            map.insert(download_id.clone(), item.clone());
        }

        let mgr = Arc::clone(self);
        let id_cloned = download_id.clone();
        let url_cloned = url_str.clone();
        let path_cloned = target_path.clone();

        tauri::async_runtime::spawn(async move {
            let res = Self::run_download_stream(
                Arc::clone(&mgr),
                id_cloned.clone(),
                url_cloned,
                path_cloned,
                cancel_token,
            )
            .await;

            if let Ok(mut map) = mgr.items.lock() {
                if let Some(cur) = map.get_mut(&id_cloned) {
                    if let Err(err) = res {
                        if cur.status != "cancelled" {
                            cur.status = "failed".to_string();
                            cur.error_message = Some(err);
                        }
                    } else if cur.status != "cancelled" {
                        cur.status = "completed".to_string();
                        cur.progress_percent = 100.0;
                        cur.downloaded_bytes = cur.total_bytes.max(cur.downloaded_bytes);
                        cur.speed_bps = 0;
                        cur.eta_seconds = None;
                    }
                }
            }

            if let Ok(mut tokens) = mgr.active_cancel_tokens.lock() {
                tokens.remove(&id_cloned);
            }
        });

        Ok(item)
    }

    async fn run_download_stream(
        mgr: Arc<Self>,
        download_id: String,
        url_str: String,
        dest_path: PathBuf,
        cancel_token: Arc<AtomicBool>,
    ) -> Result<(), String> {
        use std::io::Write;

        let client = reqwest::Client::builder()
            .user_agent("Mozilla/5.0 (Windows NT 10.0; Win64; x64) AetherBrowser/1.0")
            .build()
            .map_err(|e| format!("Reqwest client error: {}", e))?;

        let mut response = client
            .get(&url_str)
            .send()
            .await
            .map_err(|e| format!("Network request failed: {}", e))?;

        if !response.status().is_success() {
            return Err(format!("Server returned HTTP {}", response.status()));
        }

        let total_bytes = response.content_length().unwrap_or(0);

        if let Ok(mut map) = mgr.items.lock() {
            if let Some(item) = map.get_mut(&download_id) {
                item.total_bytes = total_bytes;
            }
        }

        let mut file = std::fs::File::create(&dest_path)
            .map_err(|e| format!("Failed to create destination file: {}", e))?;

        let mut downloaded: u64 = 0;
        let mut last_instant = std::time::Instant::now();
        let mut bytes_since_last = 0u64;

        while let Some(chunk) = response.chunk().await.map_err(|e| e.to_string())? {
            if cancel_token.load(Ordering::Relaxed) {
                let _ = std::fs::remove_file(&dest_path);
                return Err("Download cancelled by user".to_string());
            }

            file.write_all(&chunk).map_err(|e| e.to_string())?;
            downloaded += chunk.len() as u64;
            bytes_since_last += chunk.len() as u64;

            let elapsed = last_instant.elapsed().as_millis();
            if elapsed >= 250 {
                let speed_bps = (bytes_since_last as f64 / (elapsed as f64 / 1000.0)) as u64;
                let percent = if total_bytes > 0 {
                    ((downloaded as f64 / total_bytes as f64) * 100.0).clamp(0.0, 100.0)
                } else {
                    0.0
                };

                let eta = if speed_bps > 0 && total_bytes > downloaded {
                    Some((total_bytes - downloaded) / speed_bps)
                } else {
                    None
                };

                if let Ok(mut map) = mgr.items.lock() {
                    if let Some(item) = map.get_mut(&download_id) {
                        item.downloaded_bytes = downloaded;
                        item.speed_bps = speed_bps;
                        item.progress_percent = (percent * 10.0).round() / 10.0;
                        item.eta_seconds = eta;
                    }
                }

                last_instant = std::time::Instant::now();
                bytes_since_last = 0;
            }
        }

        file.flush().map_err(|e| e.to_string())?;

        if let Ok(mut map) = mgr.items.lock() {
            if let Some(item) = map.get_mut(&download_id) {
                item.downloaded_bytes = downloaded;
                item.progress_percent = 100.0;
                item.speed_bps = 0;
                item.eta_seconds = None;
            }
        }

        Ok(())
    }

    pub fn cancel_download(&self, id: &str) -> bool {
        if let Ok(tokens) = self.active_cancel_tokens.lock() {
            if let Some(token) = tokens.get(id) {
                token.store(true, Ordering::Relaxed);
            }
        }

        if let Ok(mut map) = self.items.lock() {
            if let Some(item) = map.get_mut(id) {
                item.status = "cancelled".to_string();
                item.speed_bps = 0;
                item.eta_seconds = None;
                let _ = std::fs::remove_file(&item.file_path);
                return true;
            }
        }
        false
    }

    pub fn get_all_downloads(&self) -> Vec<DownloadItem> {
        let mut list: Vec<DownloadItem> = self
            .items
            .lock()
            .ok()
            .map(|m| m.values().cloned().collect())
            .unwrap_or_default();

        list.sort_by(|a, b| b.start_time.cmp(&a.start_time));
        list
    }

    pub fn clear_completed(&self) -> usize {
        if let Ok(mut map) = self.items.lock() {
            let before = map.len();
            map.retain(|_, v| v.status == "downloading");
            before - map.len()
        } else {
            0
        }
    }

    pub fn reveal_in_explorer(&self, id: &str) -> Result<(), String> {
        let path = {
            let map = self.items.lock().map_err(|e| e.to_string())?;
            map.get(id)
                .map(|item| item.file_path.clone())
                .ok_or_else(|| "Download item not found".to_string())?
        };

        let target_path = PathBuf::from(&path);
        if !target_path.exists() {
            return Err("File no longer exists on disk".to_string());
        }

        #[cfg(target_os = "windows")]
        {
            let normalized = target_path.to_string_lossy().replace('/', "\\");
            std::process::Command::new("explorer.exe")
                .arg(format!("/select,{}", normalized))
                .spawn()
                .map_err(|e| format!("Failed to launch explorer: {}", e))?;
            Ok(())
        }
        #[cfg(not(target_os = "windows"))]
        {
            Ok(())
        }
    }

    pub fn open_file(&self, id: &str) -> Result<(), String> {
        let path = {
            let map = self.items.lock().map_err(|e| e.to_string())?;
            map.get(id)
                .map(|item| item.file_path.clone())
                .ok_or_else(|| "Download item not found".to_string())?
        };

        let target_path = PathBuf::from(&path);
        if !target_path.exists() {
            return Err("File no longer exists on disk".to_string());
        }

        #[cfg(target_os = "windows")]
        {
            let normalized = target_path.to_string_lossy().replace('/', "\\");
            std::process::Command::new("cmd.exe")
                .args(["/c", "start", "", &normalized])
                .spawn()
                .map_err(|e| format!("Failed to open file: {}", e))?;
            Ok(())
        }
        #[cfg(not(target_os = "windows"))]
        {
            Ok(())
        }
    }
}
