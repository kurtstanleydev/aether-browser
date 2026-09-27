use serde::{Deserialize, Serialize};
use std::collections::{HashMap, VecDeque};
use std::sync::Mutex;
use uuid::Uuid;

fn default_zoom() -> f64 {
    1.0
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct TabItem {
    pub id: String,
    pub title: String,
    pub url: String,
    pub favicon: Option<String>,
    pub is_active: bool,
    pub is_hibernated: bool,
    pub is_pinned: bool,
    pub is_muted: bool,
    pub is_playing_audio: bool,
    pub memory_mb: f64,
    pub memory_saved_mb: f64,
    pub scroll_y: u32,
    #[serde(default)]
    pub can_go_back: bool,
    #[serde(default)]
    pub can_go_forward: bool,
    #[serde(default = "default_zoom")]
    pub zoom_factor: f64,
}

pub struct TabPoolManager {
    max_active: usize,
    tabs: Mutex<HashMap<String, TabItem>>,
    tab_order: Mutex<Vec<String>>,
    active_lru: Mutex<VecDeque<String>>, // Front = LRU, Back = MRU
}

fn extract_favicon_url(url: &str) -> Option<String> {
    if let Some(rest) = url.strip_prefix("https://").or_else(|| url.strip_prefix("http://")) {
        let domain = rest.split(['/', '?', '#', ':']).next().unwrap_or("");
        if !domain.is_empty() && domain.contains('.') {
            return Some(format!("https://www.google.com/s2/favicons?domain={}&sz=64", domain));
        }
    }
    None
}

impl TabPoolManager {
    pub fn new(max_active: usize) -> Self {
        Self {
            max_active,
            tabs: Mutex::new(HashMap::new()),
            tab_order: Mutex::new(Vec::new()),
            active_lru: Mutex::new(VecDeque::new()),
        }
    }

    /// Add a new tab. Returns (created_tab, Option<evicted_tab_id>)
    pub fn create_tab(&self, initial_url: &str) -> (TabItem, Option<String>) {
        let id = Uuid::new_v4().to_string();
        let default_title = if initial_url.is_empty() || initial_url == "aether://newtab" || initial_url == "about:blank" {
            "New Tab".to_string()
        } else {
            initial_url.to_string()
        };

        let final_url = if initial_url.is_empty() { "aether://newtab".to_string() } else { initial_url.to_string() };
        let favicon = extract_favicon_url(&final_url);

        let new_tab = TabItem {
            id: id.clone(),
            title: default_title,
            url: final_url,
            favicon,
            is_active: true,
            is_hibernated: false,
            is_pinned: false,
            is_muted: false,
            is_playing_audio: false,
            memory_mb: 85.0, // baseline estimate for active tab
            memory_saved_mb: 0.0,
            scroll_y: 0,
            can_go_back: false,
            can_go_forward: false,
            zoom_factor: 1.0,
        };

        let mut tabs = self.tabs.lock().unwrap();
        let mut order = self.tab_order.lock().unwrap();
        let mut lru = self.active_lru.lock().unwrap();

        // Deactivate other tabs
        for tab in tabs.values_mut() {
            tab.is_active = false;
        }

        tabs.insert(id.clone(), new_tab.clone());
        order.push(id.clone());
        lru.push_back(id.clone());

        // Check if eviction needed
        let mut evicted_id = None;
        if lru.len() > self.max_active {
            // Find least recently used tab that is not pinned and not playing audio
            let mut evict_idx = None;
            for (idx, candidate_id) in lru.iter().enumerate() {
                if let Some(candidate) = tabs.get(candidate_id) {
                    if candidate_id != &id && !candidate.is_pinned && !candidate.is_playing_audio {
                        evict_idx = Some(idx);
                        break;
                    }
                }
            }

            if let Some(idx) = evict_idx {
                if let Some(evicted) = lru.remove(idx) {
                    if let Some(tab_to_hibernate) = tabs.get_mut(&evicted) {
                        tab_to_hibernate.is_hibernated = true;
                        tab_to_hibernate.memory_saved_mb = tab_to_hibernate.memory_mb;
                        tab_to_hibernate.memory_mb = 0.0;
                    }
                    evicted_id = Some(evicted);
                }
            }
        }

        (new_tab, evicted_id)
    }

    /// Switch active tab. Returns (active_tab, Option<woken_up_id>, Option<evicted_tab_id>)
    pub fn switch_tab(&self, target_id: &str) -> Option<(TabItem, Option<String>, Option<String>)> {
        let mut tabs = self.tabs.lock().unwrap();
        if !tabs.contains_key(target_id) {
            return None;
        }

        let mut lru = self.active_lru.lock().unwrap();
        let mut woken_up_id = None;
        let mut evicted_id = None;

        // Check if target tab was hibernated
        if let Some(tab) = tabs.get_mut(target_id) {
            if tab.is_hibernated {
                tab.is_hibernated = false;
                tab.memory_mb = if tab.memory_saved_mb > 0.0 { tab.memory_saved_mb } else { 85.0 };
                woken_up_id = Some(target_id.to_string());
            }
        }

        // Deactivate all, set target to active
        for (id, tab) in tabs.iter_mut() {
            tab.is_active = id == target_id;
        }

        // Update LRU queue: remove target if present, append to back (MRU)
        lru.retain(|id| id != target_id);
        lru.push_back(target_id.to_string());

        // Enforce max active limit
        if lru.len() > self.max_active {
            let mut evict_idx = None;
            for (idx, candidate_id) in lru.iter().enumerate() {
                if let Some(candidate) = tabs.get(candidate_id) {
                    if candidate_id != target_id && !candidate.is_pinned && !candidate.is_playing_audio {
                        evict_idx = Some(idx);
                        break;
                    }
                }
            }

            if let Some(idx) = evict_idx {
                if let Some(evicted) = lru.remove(idx) {
                    if let Some(tab_to_hibernate) = tabs.get_mut(&evicted) {
                        tab_to_hibernate.is_hibernated = true;
                        tab_to_hibernate.memory_saved_mb = tab_to_hibernate.memory_mb;
                        tab_to_hibernate.memory_mb = 0.0;
                    }
                    evicted_id = Some(evicted);
                }
            }
        }

        let active_tab = tabs.get(target_id).cloned()?;
        Some((active_tab, woken_up_id, evicted_id))
    }

    /// Close tab
    pub fn close_tab(&self, tab_id: &str) -> Option<String> {
        let mut tabs = self.tabs.lock().unwrap();
        let mut order = self.tab_order.lock().unwrap();
        let mut lru = self.active_lru.lock().unwrap();

        tabs.remove(tab_id);
        lru.retain(|id| id != tab_id);

        let closed_idx = order.iter().position(|id| id == tab_id);
        order.retain(|id| id != tab_id);

        // Determine next tab to activate if closed tab was active
        if let Some(idx) = closed_idx {
            if order.is_empty() {
                None
            } else {
                let next_idx = if idx < order.len() { idx } else { order.len() - 1 };
                let next_id = order[next_idx].clone();
                if let Some(next_tab) = tabs.get_mut(&next_id) {
                    next_tab.is_active = true;
                    if next_tab.is_hibernated {
                        next_tab.is_hibernated = false;
                        next_tab.memory_mb = 85.0;
                    }
                }
                lru.retain(|id| id != &next_id);
                lru.push_back(next_id.clone());
                Some(next_id)
            }
        } else {
            None
        }
    }

    /// Update tab title and URL on navigation
    pub fn update_tab_navigation(&self, tab_id: &str, url: &str, title: &str) {
        let mut tabs = self.tabs.lock().unwrap();
        if let Some(tab) = tabs.get_mut(tab_id) {
            tab.url = url.to_string();
            tab.title = title.to_string();
            if let Some(fav) = extract_favicon_url(url) {
                tab.favicon = Some(fav);
            }
        }
    }

    /// Update tab title, URL, and history boundary states on navigation
    pub fn update_nav_state(&self, tab_id: &str, url: &str, title: &str, can_go_back: bool, can_go_forward: bool) {
        let mut tabs = self.tabs.lock().unwrap();
        if let Some(tab) = tabs.get_mut(tab_id) {
            tab.url = url.to_string();
            tab.title = title.to_string();
            tab.can_go_back = can_go_back;
            tab.can_go_forward = can_go_forward;
            if let Some(fav) = extract_favicon_url(url) {
                tab.favicon = Some(fav);
            }
        }
    }

    pub fn set_zoom_factor(&self, tab_id: &str, zoom: f64) {
        let mut tabs = self.tabs.lock().unwrap();
        if let Some(tab) = tabs.get_mut(tab_id) {
            tab.zoom_factor = zoom;
        }
    }

    pub fn get_tab(&self, tab_id: &str) -> Option<TabItem> {
        let tabs = self.tabs.lock().unwrap();
        tabs.get(tab_id).cloned()
    }

    pub fn reorder_tabs(&self, new_order: Vec<String>) {
        let tabs = self.tabs.lock().unwrap();
        let mut order = self.tab_order.lock().unwrap();
        let mut filtered: Vec<String> = new_order.into_iter().filter(|id| tabs.contains_key(id)).collect();
        for id in order.iter() {
            if !filtered.contains(id) && tabs.contains_key(id) {
                filtered.push(id.clone());
            }
        }
        *order = filtered;
    }

    pub fn update_tab_title(&self, tab_id: &str, title: &str) {
        let mut tabs = self.tabs.lock().unwrap();
        if let Some(tab) = tabs.get_mut(tab_id) {
            tab.title = title.to_string();
        }
    }

    pub fn set_playing_audio(&self, tab_id: &str, is_playing: bool) {
        let mut tabs = self.tabs.lock().unwrap();
        if let Some(tab) = tabs.get_mut(tab_id) {
            tab.is_playing_audio = is_playing;
        }
    }

    /// Toggle pin status
    pub fn toggle_pin(&self, tab_id: &str) -> Option<bool> {
        let mut tabs = self.tabs.lock().unwrap();
        if let Some(tab) = tabs.get_mut(tab_id) {
            tab.is_pinned = !tab.is_pinned;
            return Some(tab.is_pinned);
        }
        None
    }

    /// Toggle mute status
    pub fn toggle_mute(&self, tab_id: &str) -> Option<bool> {
        let mut tabs = self.tabs.lock().unwrap();
        if let Some(tab) = tabs.get_mut(tab_id) {
            tab.is_muted = !tab.is_muted;
            return Some(tab.is_muted);
        }
        None
    }

    /// Manual hibernate trigger
    pub fn hibernate_tab(&self, tab_id: &str) -> bool {
        let mut tabs = self.tabs.lock().unwrap();
        let mut lru = self.active_lru.lock().unwrap();

        if let Some(tab) = tabs.get_mut(tab_id) {
            if !tab.is_active && !tab.is_pinned && !tab.is_hibernated {
                tab.is_hibernated = true;
                tab.memory_saved_mb = tab.memory_mb;
                tab.memory_mb = 0.0;
                lru.retain(|id| id != tab_id);
                return true;
            }
        }
        false
    }

    /// Sleep all background unpinned tabs at once (Aggressive RAM Flush)
    pub fn purge_all_inactive(&self) -> Vec<String> {
        let mut tabs = self.tabs.lock().unwrap();
        let mut lru = self.active_lru.lock().unwrap();
        let mut purged_ids = Vec::new();

        for (id, tab) in tabs.iter_mut() {
            if !tab.is_active && !tab.is_pinned && !tab.is_hibernated && !tab.is_playing_audio {
                tab.is_hibernated = true;
                tab.memory_saved_mb = tab.memory_mb;
                tab.memory_mb = 0.0;
                purged_ids.push(id.clone());
            }
        }

        lru.retain(|id| !purged_ids.contains(id));
        purged_ids
    }

    /// Restore session tabs from database on startup
    pub fn restore_session_tabs(&self, restored: Vec<TabItem>) {
        if restored.is_empty() {
            return;
        }
        let mut tabs = self.tabs.lock().unwrap();
        let mut order = self.tab_order.lock().unwrap();
        let mut lru = self.active_lru.lock().unwrap();

        tabs.clear();
        order.clear();
        lru.clear();

        for tab in restored {
            let id = tab.id.clone();
            if !tab.is_hibernated {
                lru.push_back(id.clone());
            }
            order.push(id.clone());
            tabs.insert(id, tab);
        }
    }

    /// Get all tabs in display order
    pub fn get_all_tabs(&self) -> Vec<TabItem> {
        let tabs = self.tabs.lock().unwrap();
        let order = self.tab_order.lock().unwrap();
        order.iter().filter_map(|id| tabs.get(id).cloned()).collect()
    }

    /// Total memory saved across all hibernated tabs
    pub fn get_total_memory_saved(&self) -> f64 {
        let tabs = self.tabs.lock().unwrap();
        tabs.values().map(|t| t.memory_saved_mb).sum()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_pool_eviction_when_capacity_exceeded() {
        let pool = TabPoolManager::new(3); // Capacity = 3

        let (t1, _) = pool.create_tab("https://tab1.com");
        let (_t2, _) = pool.create_tab("https://tab2.com");
        let (_t3, _) = pool.create_tab("https://tab3.com");

        // All 3 should be active
        let all = pool.get_all_tabs();
        assert_eq!(all.len(), 3);
        assert!(!all[0].is_hibernated);
        assert!(!all[1].is_hibernated);
        assert!(!all[2].is_hibernated);

        // Creating 4th tab should evict t1 (the least recently used)
        let (_t4, evicted_id) = pool.create_tab("https://tab4.com");
        assert_eq!(evicted_id, Some(t1.id.clone()));

        let all_after = pool.get_all_tabs();
        assert_eq!(all_after.len(), 4);
        assert!(all_after[0].is_hibernated); // t1 hibernated
        assert!(!all_after[1].is_hibernated);
        assert!(!all_after[2].is_hibernated);
        assert!(!all_after[3].is_hibernated);
        assert!(pool.get_total_memory_saved() > 0.0);
    }

    #[test]
    fn test_pinned_tab_is_never_evicted() {
        let pool = TabPoolManager::new(2); // Capacity = 2

        let (t1, _) = pool.create_tab("https://pinned.com");
        pool.toggle_pin(&t1.id);

        let (_t2, _) = pool.create_tab("https://tab2.com");

        // Now create a 3rd tab. Capacity is 2.
        // t1 is oldest, but it is PINNED. Therefore t2 should be evicted instead!
        let (_t3, evicted_id) = pool.create_tab("https://tab3.com");
        assert_ne!(evicted_id, Some(t1.id.clone()));

        let all = pool.get_all_tabs();
        let t1_state = all.iter().find(|t| t.id == t1.id).unwrap();
        assert!(!t1_state.is_hibernated); // Pinned tab protected
        assert!(t1_state.is_pinned);
    }

    #[test]
    fn test_wake_up_hibernated_tab() {
        let pool = TabPoolManager::new(2);

        let (t1, _) = pool.create_tab("https://tab1.com");
        let (_t2, _) = pool.create_tab("https://tab2.com");
        let (_t3, _) = pool.create_tab("https://tab3.com");

        // t1 is hibernated
        let tabs = pool.get_all_tabs();
        assert!(tabs[0].is_hibernated);

        // Switch back to t1
        let (active_tab, woken_up, _) = pool.switch_tab(&t1.id).unwrap();
        assert_eq!(active_tab.id, t1.id);
        assert_eq!(woken_up, Some(t1.id.clone()));
        assert!(!active_tab.is_hibernated);
    }
}
