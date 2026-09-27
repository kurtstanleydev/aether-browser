use rusqlite::{params, Connection, Result};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::sync::Mutex;

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct HistoryItem {
    pub id: i64,
    pub url: String,
    pub title: String,
    pub visited_at: String,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct BookmarkItem {
    pub id: i64,
    pub folder: Option<String>,
    pub url: String,
    pub title: String,
    pub favicon: Option<String>,
    pub created_at: String,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct AccountItem {
    pub id: i64,
    pub browser_source: String,
    pub email: String,
    pub display_name: Option<String>,
    pub avatar_url: Option<String>,
    pub last_synced: String,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct ClosedTabItem {
    pub id: i64,
    pub url: String,
    pub title: String,
    pub closed_at: String,
}

pub struct BrowserDb {
    conn: Mutex<Connection>,
}

impl BrowserDb {
    pub fn new(db_path: PathBuf) -> Result<Self> {
        let conn = Connection::open(db_path)?;
        
        // Performance & memory optimizations for SQLite:
        // - WAL mode enables non-blocking concurrent reads during writes
        // - NORMAL synchronous balances durability with high IOPS
        // - cache_size = -2000 limits internal memory cache to 2MB
        conn.execute_batch(
            "
            PRAGMA journal_mode = WAL;
            PRAGMA synchronous = NORMAL;
            PRAGMA cache_size = -2000;
            PRAGMA temp_store = MEMORY;

            CREATE TABLE IF NOT EXISTS history (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                url TEXT NOT NULL,
                title TEXT NOT NULL,
                visited_at DATETIME DEFAULT CURRENT_TIMESTAMP
            );

            CREATE TABLE IF NOT EXISTS bookmarks (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                folder TEXT DEFAULT '',
                url TEXT NOT NULL UNIQUE,
                title TEXT NOT NULL,
                favicon TEXT,
                created_at DATETIME DEFAULT CURRENT_TIMESTAMP
            );

            CREATE TABLE IF NOT EXISTS session (
                key TEXT PRIMARY KEY,
                value TEXT NOT NULL,
                updated_at DATETIME DEFAULT CURRENT_TIMESTAMP
            );

            CREATE TABLE IF NOT EXISTS accounts (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                browser_source TEXT NOT NULL,
                email TEXT NOT NULL UNIQUE,
                display_name TEXT,
                avatar_url TEXT,
                last_synced DATETIME DEFAULT CURRENT_TIMESTAMP
            );

            CREATE TABLE IF NOT EXISTS recently_closed_tabs (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                url TEXT NOT NULL,
                title TEXT NOT NULL,
                closed_at DATETIME DEFAULT CURRENT_TIMESTAMP
            );

            CREATE TABLE IF NOT EXISTS domain_zoom (
                domain TEXT PRIMARY KEY,
                zoom_factor REAL NOT NULL,
                updated_at DATETIME DEFAULT CURRENT_TIMESTAMP
            );

            CREATE INDEX IF NOT EXISTS idx_history_url ON history(url);
            CREATE INDEX IF NOT EXISTS idx_history_visited ON history(visited_at DESC);
            CREATE INDEX IF NOT EXISTS idx_closed_tabs_id ON recently_closed_tabs(id DESC);
            "
        )?;

        // Ensure folder column exists for backward compatibility
        let _ = conn.execute("ALTER TABLE bookmarks ADD COLUMN folder TEXT DEFAULT ''", []);

        // Clean up any historical nested root folder prefixes from bookmarks (e.g. "Bookmarks Bar/Bookmarks bar/socials")
        if let Ok(mut stmt) = conn.prepare("SELECT id, folder FROM bookmarks WHERE folder LIKE '%Bookmarks%' OR folder LIKE '%bookmark%'") {
            let updates: Vec<(i64, String)> = stmt.query_map([], |row| {
                let id: i64 = row.get(0)?;
                let folder: String = row.get(1)?;
                Ok((id, folder))
            }).into_iter().flatten().flatten().collect();

            for (id, raw_folder) in updates {
                let clean = raw_folder.split('/')
                    .map(|s| s.trim())
                    .filter(|s| !s.is_empty() 
                        && !s.eq_ignore_ascii_case("bookmarks bar") 
                        && !s.eq_ignore_ascii_case("bookmark bar")
                        && !s.eq_ignore_ascii_case("bookmarks")
                    )
                    .collect::<Vec<&str>>()
                    .join("/");
                let _ = conn.execute("UPDATE bookmarks SET folder = ?1 WHERE id = ?2", params![clean, id]);
            }
        }

        Ok(Self {
            conn: Mutex::new(conn),
        })
    }

    pub fn record_visit(&self, url: &str, title: &str) -> Result<()> {
        let conn = self.conn.lock().unwrap();
        conn.execute(
            "INSERT INTO history (url, title) VALUES (?1, ?2)",
            params![url, title],
        )?;
        Ok(())
    }

    pub fn search_history(&self, query: &str, limit: usize) -> Result<Vec<HistoryItem>> {
        let conn = self.conn.lock().unwrap();
        let pattern = format!("%{}%", query);
        let mut stmt = conn.prepare(
            "SELECT id, url, title, visited_at 
             FROM history 
             WHERE url LIKE ?1 OR title LIKE ?1 
             ORDER BY visited_at DESC 
             LIMIT ?2"
        )?;

        let rows = stmt.query_map(params![pattern, limit as i64], |row| {
            Ok(HistoryItem {
                id: row.get(0)?,
                url: row.get(1)?,
                title: row.get(2)?,
                visited_at: row.get(3)?,
            })
        })?;

        let mut results = Vec::new();
        for item in rows {
            if let Ok(res) = item {
                results.push(res);
            }
        }
        Ok(results)
    }

    pub fn clear_history(&self) -> Result<usize> {
        let conn = self.conn.lock().unwrap();
        let deleted = conn.execute("DELETE FROM history", [])?;
        conn.execute("VACUUM", [])?;
        Ok(deleted)
    }

    pub fn add_bookmark(&self, url: &str, title: &str, favicon: Option<&str>, folder: Option<&str>) -> Result<()> {
        let conn = self.conn.lock().unwrap();
        conn.execute(
            "INSERT OR REPLACE INTO bookmarks (folder, url, title, favicon) VALUES (?1, ?2, ?3, ?4)",
            params![folder.unwrap_or(""), url, title, favicon],
        )?;
        Ok(())
    }

    pub fn get_bookmarks(&self) -> Result<Vec<BookmarkItem>> {
        let conn = self.conn.lock().unwrap();
        let mut stmt = conn.prepare(
            "SELECT id, folder, url, title, favicon, created_at FROM bookmarks ORDER BY id ASC"
        )?;

        let rows = stmt.query_map([], |row| {
            Ok(BookmarkItem {
                id: row.get(0)?,
                folder: row.get(1)?,
                url: row.get(2)?,
                title: row.get(3)?,
                favicon: row.get(4)?,
                created_at: row.get(5)?,
            })
        })?;

        let mut results = Vec::new();
        for item in rows {
            if let Ok(res) = item {
                results.push(res);
            }
        }
        Ok(results)
    }

    pub fn delete_bookmark(&self, id: i64) -> Result<()> {
        let conn = self.conn.lock().unwrap();
        conn.execute("DELETE FROM bookmarks WHERE id = ?1", params![id])?;
        Ok(())
    }

    pub fn save_session(&self, session_json: &str) -> Result<()> {
        let conn = self.conn.lock().unwrap();
        conn.execute(
            "INSERT OR REPLACE INTO session (key, value, updated_at) VALUES ('last_session', ?1, CURRENT_TIMESTAMP)",
            params![session_json],
        )?;
        Ok(())
    }

    pub fn load_session(&self) -> Result<Option<String>> {
        let conn = self.conn.lock().unwrap();
        let mut stmt = conn.prepare("SELECT value FROM session WHERE key = 'last_session' LIMIT 1")?;
        let mut rows = stmt.query([])?;
        if let Some(row) = rows.next()? {
            let val: String = row.get(0)?;
            Ok(Some(val))
        } else {
            Ok(None)
        }
    }

    pub fn add_account(&self, source: &str, email: &str, display_name: Option<&str>, avatar_url: Option<&str>) -> Result<()> {
        let conn = self.conn.lock().unwrap();
        conn.execute(
            "INSERT OR REPLACE INTO accounts (browser_source, email, display_name, avatar_url, last_synced)
             VALUES (?1, ?2, ?3, ?4, CURRENT_TIMESTAMP)",
            params![source, email, display_name, avatar_url],
        )?;
        Ok(())
    }

    pub fn get_accounts(&self) -> Result<Vec<AccountItem>> {
        let conn = self.conn.lock().unwrap();
        let mut stmt = conn.prepare(
            "SELECT id, browser_source, email, display_name, avatar_url, last_synced FROM accounts ORDER BY last_synced DESC"
        )?;

        let rows = stmt.query_map([], |row| {
            Ok(AccountItem {
                id: row.get(0)?,
                browser_source: row.get(1)?,
                email: row.get(2)?,
                display_name: row.get(3)?,
                avatar_url: row.get(4)?,
                last_synced: row.get(5)?,
            })
        })?;

        let mut results = Vec::new();
        for item in rows {
            if let Ok(res) = item {
                results.push(res);
            }
        }
        Ok(results)
    }

    pub fn add_bookmarks_bulk(&self, items: &[(String, String, Option<String>, Option<String>)]) -> Result<usize> {
        let mut conn = self.conn.lock().unwrap();
        let tx = conn.transaction()?;
        let mut count = 0;
        {
            let mut stmt = tx.prepare(
                "INSERT OR REPLACE INTO bookmarks (folder, url, title, favicon) VALUES (?1, ?2, ?3, ?4)"
            )?;
            for (url, title, favicon, folder) in items {
                if stmt.execute(params![folder.as_deref().unwrap_or(""), url, title, favicon]).is_ok() {
                    count += 1;
                }
            }
        }
        tx.commit()?;
        Ok(count)
    }

    pub fn add_history_bulk(&self, items: &[(String, String, String)]) -> Result<usize> {
        let mut conn = self.conn.lock().unwrap();
        let tx = conn.transaction()?;
        let mut count = 0;
        {
            let mut stmt = tx.prepare(
                "INSERT OR IGNORE INTO history (url, title, visited_at) VALUES (?1, ?2, ?3)"
            )?;
            for (url, title, visited_at) in items {
                if stmt.execute(params![url, title, visited_at]).is_ok() {
                    count += 1;
                }
            }
        }
        tx.commit()?;
        Ok(count)
    }

    pub fn add_closed_tab(&self, url: &str, title: &str) -> Result<()> {
        let conn = self.conn.lock().unwrap();
        conn.execute(
            "INSERT INTO recently_closed_tabs (url, title, closed_at) VALUES (?1, ?2, CURRENT_TIMESTAMP)",
            params![url, title],
        )?;
        // Enforce max 25 rows in LRU order
        let _ = conn.execute(
            "DELETE FROM recently_closed_tabs WHERE id NOT IN (SELECT id FROM recently_closed_tabs ORDER BY id DESC LIMIT 25)",
            [],
        );
        Ok(())
    }

    pub fn pop_closed_tab(&self) -> Result<Option<ClosedTabItem>> {
        let conn = self.conn.lock().unwrap();
        let mut stmt = conn.prepare(
            "SELECT id, url, title, closed_at FROM recently_closed_tabs ORDER BY id DESC LIMIT 1"
        )?;
        let mut rows = stmt.query([])?;
        if let Some(row) = rows.next()? {
            let item = ClosedTabItem {
                id: row.get(0)?,
                url: row.get(1)?,
                title: row.get(2)?,
                closed_at: row.get(3)?,
            };
            conn.execute("DELETE FROM recently_closed_tabs WHERE id = ?1", params![item.id])?;
            Ok(Some(item))
        } else {
            Ok(None)
        }
    }

    pub fn get_recent_closed_tabs(&self) -> Result<Vec<ClosedTabItem>> {
        let conn = self.conn.lock().unwrap();
        let mut stmt = conn.prepare(
            "SELECT id, url, title, closed_at FROM recently_closed_tabs ORDER BY id DESC LIMIT 25"
        )?;
        let rows = stmt.query_map([], |row| {
            Ok(ClosedTabItem {
                id: row.get(0)?,
                url: row.get(1)?,
                title: row.get(2)?,
                closed_at: row.get(3)?,
            })
        })?;

        let mut results = Vec::new();
        for item in rows.into_iter().flatten() {
            results.push(item);
        }
        Ok(results)
    }

    pub fn get_domain_zoom(&self, domain: &str) -> Result<Option<f64>> {
        let conn = self.conn.lock().unwrap();
        let mut stmt = conn.prepare("SELECT zoom_factor FROM domain_zoom WHERE domain = ?1 LIMIT 1")?;
        let mut rows = stmt.query(params![domain])?;
        if let Some(row) = rows.next()? {
            let zoom: f64 = row.get(0)?;
            Ok(Some(zoom))
        } else {
            Ok(None)
        }
    }

    pub fn set_domain_zoom(&self, domain: &str, zoom_factor: f64) -> Result<()> {
        let conn = self.conn.lock().unwrap();
        conn.execute(
            "INSERT OR REPLACE INTO domain_zoom (domain, zoom_factor, updated_at) VALUES (?1, ?2, CURRENT_TIMESTAMP)",
            params![domain, zoom_factor],
        )?;
        Ok(())
    }
}
