use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};
use rusqlite::{Connection, OpenFlags};
use crate::database::BrowserDb;

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct DetectedAccount {
    pub email: String,
    pub display_name: String,
    pub avatar_url: Option<String>,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct DetectedBrowser {
    pub id: String, // "chrome", "edge", "brave"
    pub name: String,
    pub user_data_path: String,
    pub has_bookmarks: bool,
    pub has_history: bool,
    pub accounts: Vec<DetectedAccount>,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct ImportResult {
    pub browser_id: String,
    pub bookmarks_imported: usize,
    pub history_imported: usize,
    pub accounts_imported: usize,
}

fn get_browser_defs() -> Vec<(&'static str, &'static str, &'static str)> {
    vec![
        ("chrome", "Google Chrome", r"Google\Chrome\User Data"),
        ("edge", "Microsoft Edge", r"Microsoft\Edge\User Data"),
        ("brave", "Brave Browser", r"BraveSoftware\Brave-Browser\User Data"),
    ]
}

fn get_local_appdata() -> Option<PathBuf> {
    std::env::var_os("LOCALAPPDATA").map(PathBuf::from)
}

pub fn detect_available_browsers() -> Vec<DetectedBrowser> {
    let local_appdata = match get_local_appdata() {
        Some(p) => p,
        None => return Vec::new(),
    };

    let mut results = Vec::new();

    for (id, name, rel_path) in get_browser_defs() {
        let base_path = local_appdata.join(rel_path);
        if !base_path.exists() {
            continue;
        }

        let default_dir = base_path.join("Default");
        let has_bookmarks = default_dir.join("Bookmarks").exists();
        let has_history = default_dir.join("History").exists();

        let accounts = extract_accounts_from_user_data(&base_path);

        results.push(DetectedBrowser {
            id: id.to_string(),
            name: name.to_string(),
            user_data_path: base_path.to_string_lossy().to_string(),
            has_bookmarks,
            has_history,
            accounts,
        });
    }

    results
}

fn extract_accounts_from_user_data(user_data_dir: &Path) -> Vec<DetectedAccount> {
    let mut accounts = Vec::new();
    let mut seen_emails = std::collections::HashSet::new();

    // 1. Check Local State -> profile.info_cache
    let local_state_path = user_data_dir.join("Local State");
    if local_state_path.exists() {
        if let Ok(content) = fs::read_to_string(&local_state_path) {
            if let Ok(json) = serde_json::from_str::<serde_json::Value>(&content) {
                if let Some(info_cache) = json.get("profile").and_then(|p| p.get("info_cache")).and_then(|c| c.as_object()) {
                    for (_profile_key, profile_val) in info_cache {
                        let email = profile_val.get("user_name").and_then(|u| u.as_str()).unwrap_or("");
                        let name = profile_val.get("name").and_then(|n| n.as_str()).unwrap_or("");
                        let pic = profile_val.get("picture_url").and_then(|p| p.as_str()).map(|s| s.to_string());

                        if !email.is_empty() && email.contains('@') && !seen_emails.contains(email) {
                            seen_emails.insert(email.to_string());
                            accounts.push(DetectedAccount {
                                email: email.to_string(),
                                display_name: if name.is_empty() { email.to_string() } else { name.to_string() },
                                avatar_url: pic,
                            });
                        }
                    }
                }
            }
        }
    }

    // 2. Check Default/Preferences -> account_info
    let prefs_path = user_data_dir.join("Default").join("Preferences");
    if prefs_path.exists() {
        if let Ok(content) = fs::read_to_string(&prefs_path) {
            if let Ok(json) = serde_json::from_str::<serde_json::Value>(&content) {
                if let Some(account_list) = json.get("account_info").and_then(|a| a.as_array()) {
                    for acc in account_list {
                        let email = acc.get("email").and_then(|e| e.as_str()).unwrap_or("");
                        let full_name = acc.get("full_name").and_then(|f| f.as_str()).unwrap_or("");
                        let pic = acc.get("picture_url").and_then(|p| p.as_str()).map(|s| s.to_string());

                        if !email.is_empty() && email.contains('@') && !seen_emails.contains(email) {
                            seen_emails.insert(email.to_string());
                            accounts.push(DetectedAccount {
                                email: email.to_string(),
                                display_name: if full_name.is_empty() { email.to_string() } else { full_name.to_string() },
                                avatar_url: pic,
                            });
                        }
                    }
                }
            }
        }
    }

    accounts
}

fn parse_bookmark_node(
    node: &serde_json::Value,
    current_folder: &str,
    out: &mut Vec<(String, String, Option<String>, Option<String>)>,
) {
    if let Some(node_type) = node.get("type").and_then(|t| t.as_str()) {
        if node_type == "url" {
            if let (Some(url), Some(name)) = (
                node.get("url").and_then(|u| u.as_str()),
                node.get("name").and_then(|n| n.as_str()),
            ) {
                if !url.starts_with("javascript:") && !url.is_empty() {
                    let clean = current_folder.trim().trim_matches('/').to_string();
                    out.push((
                        url.to_string(),
                        name.to_string(),
                        None,
                        if clean.is_empty() { None } else { Some(clean) },
                    ));
                }
            }
        } else if node_type == "folder" {
            let folder_name = node.get("name").and_then(|n| n.as_str()).unwrap_or("Folder").trim();
            // Don't treat root container names as nested folders
            let is_root_label = folder_name.eq_ignore_ascii_case("bookmarks bar") 
                || folder_name.eq_ignore_ascii_case("bookmark bar")
                || folder_name.eq_ignore_ascii_case("bookmarks");

            let next_folder = if is_root_label {
                current_folder.to_string()
            } else if current_folder.is_empty() {
                folder_name.to_string()
            } else {
                format!("{}/{}", current_folder, folder_name)
            };

            if let Some(children) = node.get("children").and_then(|c| c.as_array()) {
                for child in children {
                    parse_bookmark_node(child, &next_folder, out);
                }
            }
        }
    }
}

pub fn import_from_browser(browser_id: &str, db: &BrowserDb) -> Result<ImportResult, String> {
    let local_appdata = get_local_appdata().ok_or("Could not resolve LOCALAPPDATA directory")?;
    let def = get_browser_defs()
        .into_iter()
        .find(|(id, _, _)| *id == browser_id)
        .ok_or_else(|| format!("Unknown browser id: {}", browser_id))?;

    let base_path = local_appdata.join(def.2);
    if !base_path.exists() {
        return Err(format!("Data directory for {} does not exist", def.1));
    }

    let default_dir = base_path.join("Default");

    // 1. Import Accounts
    let detected_accounts = extract_accounts_from_user_data(&base_path);
    let mut accounts_count = 0;
    for acc in &detected_accounts {
        if db.add_account(browser_id, &acc.email, Some(&acc.display_name), acc.avatar_url.as_deref()).is_ok() {
            accounts_count += 1;
        }
    }

    // 2. Import Bookmarks
    let bookmarks_path = default_dir.join("Bookmarks");
    let mut bookmarks_count = 0;
    if bookmarks_path.exists() {
        if let Ok(content) = fs::read_to_string(&bookmarks_path) {
            if let Ok(json) = serde_json::from_str::<serde_json::Value>(&content) {
                let mut bookmarks_to_insert = Vec::new();
                if let Some(roots) = json.get("roots").and_then(|r| r.as_object()) {
                    for (root_key, root_val) in roots {
                        let folder_label = match root_key.as_str() {
                            "bookmark_bar" => "",
                            "other" => "Other Bookmarks",
                            "synced" => "Mobile Bookmarks",
                            _ => "",
                        };
                        parse_bookmark_node(root_val, folder_label, &mut bookmarks_to_insert);
                    }
                }
                if !bookmarks_to_insert.is_empty() {
                    bookmarks_count = db.add_bookmarks_bulk(&bookmarks_to_insert).unwrap_or(0);
                }
            }
        }
    }

    // 3. Import History
    let history_path = default_dir.join("History");
    let mut history_count = 0;
    if history_path.exists() {
        // Copy to temp file to prevent SQLite file-locking if the source browser is active
        let rand_suffix: u32 = rand_val();
        let temp_history_path = std::env::temp_dir().join(format!("aether_hist_import_{}_{}.db", browser_id, rand_suffix));

        if fs::copy(&history_path, &temp_history_path).is_ok() {
            if let Ok(conn) = Connection::open_with_flags(&temp_history_path, OpenFlags::SQLITE_OPEN_READ_ONLY) {
                let query = "SELECT url, title, last_visit_time FROM urls WHERE url NOT LIKE 'chrome://%' AND url NOT LIKE 'edge://%' AND url NOT LIKE 'brave://%' ORDER BY last_visit_time DESC LIMIT 1500";
                if let Ok(mut stmt) = conn.prepare(query) {
                    let rows_res = stmt.query_map([], |row| {
                        let url: String = row.get(0)?;
                        let title: String = row.get(1)?;
                        let raw_time: i64 = row.get(2).unwrap_or(0);
                        
                        // Chromium timestamps: microseconds since Jan 1, 1601 UTC
                        let unix_secs = if raw_time > 11_644_473_600_000_000 {
                            (raw_time - 11_644_473_600_000_000) / 1_000_000
                        } else {
                            chrono::Utc::now().timestamp()
                        };
                        let visited_at = chrono::DateTime::from_timestamp(unix_secs, 0)
                            .map(|dt| dt.format("%Y-%m-%d %H:%M:%S").to_string())
                            .unwrap_or_else(|| chrono::Utc::now().format("%Y-%m-%d %H:%M:%S").to_string());

                        Ok((url, title, visited_at))
                    });

                    if let Ok(rows) = rows_res {
                        let mut history_to_insert = Vec::new();
                        for item in rows.flatten() {
                            if !item.0.is_empty() {
                                history_to_insert.push(item);
                            }
                        }
                        if !history_to_insert.is_empty() {
                            history_count = db.add_history_bulk(&history_to_insert).unwrap_or(0);
                        }
                    }
                }
            }
            let _ = fs::remove_file(&temp_history_path);
        }
    }

    Ok(ImportResult {
        browser_id: browser_id.to_string(),
        bookmarks_imported: bookmarks_count,
        history_imported: history_count,
        accounts_imported: accounts_count,
    })
}

fn rand_val() -> u32 {
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default();
    (now.as_nanos() & 0xFFFFFFFF) as u32
}
