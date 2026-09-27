mod database;
mod downloads;
mod importer;
mod memory_sampler;
mod shield;
mod tab_pool;

use database::{AccountItem, BookmarkItem, BrowserDb, HistoryItem};
use downloads::{DownloadItem, DownloadManager};
use importer::{detect_available_browsers, import_from_browser, DetectedBrowser, ImportResult};
use memory_sampler::MemoryMonitor;
use serde::Serialize;
use shield::{ShieldManager, ShieldStatusResponse, TabShieldStats};
use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::Arc;
use tab_pool::{TabItem, TabPoolManager};
use tauri::{AppHandle, Emitter, LogicalPosition, LogicalSize, Manager, State, WebviewBuilder, WebviewUrl, Window};

pub struct AppState {
    pub pool: Arc<TabPoolManager>,
    pub db: Arc<BrowserDb>,
    pub mem_monitor: Arc<MemoryMonitor>,
    pub shield: Arc<ShieldManager>,
    pub downloads: Arc<DownloadManager>,
    pub top_offset: AtomicU32,
}

#[derive(Serialize)]
pub struct MemoryStatsResponse {
    pub app_memory_mb: f64,
    pub total_system_memory_mb: f64,
    pub used_system_memory_mb: f64,
    pub memory_saved_mb: f64,
}

fn tab_label(tab_id: &str) -> String {
    format!("wv_{}", tab_id.replace('-', "_"))
}

fn get_app_data_dir() -> PathBuf {
    let base = std::env::var("LOCALAPPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(|_| PathBuf::from("."));
    base.join("AetherBrowser")
}

fn log_debug(msg: &str) {
    use std::io::Write;
    let log_dir = get_app_data_dir();
    let _ = std::fs::create_dir_all(&log_dir);
    if let Ok(mut file) = std::fs::OpenOptions::new().create(true).append(true).open(log_dir.join("aether_debug.log")) {
        let _ = writeln!(file, "[{}] {}", chrono::Local::now().format("%Y-%m-%d %H:%M:%S%.3f"), msg);
    }
}

fn get_content_rect(window: &Window, top_offset: f64) -> Option<(LogicalPosition<f64>, LogicalSize<f64>)> {
    if let Ok(size) = window.inner_size() {
        let scale = window.scale_factor().unwrap_or(1.0);
        let logical_w = size.width as f64 / scale;
        let logical_h = size.height as f64 / scale;
        let content_h = (logical_h - top_offset).max(10.0);
        Some((
            LogicalPosition::new(0.0, top_offset),
            LogicalSize::new(logical_w, content_h),
        ))
    } else {
        None
    }
}

/// Dynamic Audio Sentry:
/// - Active tab is shown in foreground.
/// - Inactive tabs that are actively streaming audio are kept alive but hidden (compositing paused + working set compacted).
/// - Inactive tabs without audio are closed completely (0 MB RAM).
fn sync_webviews(app: &AppHandle, active_tab: &TabItem) {
    let is_blank = active_tab.url == "aether://newtab" || active_tab.url.is_empty() || active_tab.url == "about:blank";
    let active_label = tab_label(&active_tab.id);

    let top_offset = if let Some(state) = app.try_state::<AppState>() {
        state.top_offset.load(Ordering::Relaxed) as f64
    } else {
        78.0
    };

    if let Some(window) = app.get_window("main") {
        if is_blank {
            // Active tab is blank (newtab/landing page): Hide all webviews cleanly
            if let Some(state) = app.try_state::<AppState>() {
                let all_tabs = state.pool.get_all_tabs();
                for tab in all_tabs.iter() {
                    let lbl = tab_label(&tab.id);
                    if let Some(wv) = app.get_webview(&lbl) {
                        let _ = wv.hide();
                    }
                }
            }
        } else if let Some((pos, size)) = get_content_rect(&window, top_offset) {
            let fallback_url: tauri::Url = "https://duckduckgo.com".parse().unwrap();
            let parsed_url: tauri::Url = active_tab.url.parse().unwrap_or(fallback_url);

            // 1. Show and focus active webview FIRST to prevent blank/black gap flickering
            if let Some(wv) = app.get_webview(&active_label) {
                let _ = wv.show();
                let _ = wv.set_focus();
            } else {
                log_debug(&format!("Creating webview {} for tab {}", active_label, active_tab.id));
                let init_script = format!(r#"
(function() {{
    const currentTabId = "{}";

    function syncNav() {{
        try {{
            const currentUrl = window.location.href;
            const currentTitle = document.title || window.location.hostname || currentUrl;
            let canGoBack = false;
            let canGoForward = false;
            if (window.navigation) {{
                canGoBack = Boolean(window.navigation.canGoBack);
                canGoForward = Boolean(window.navigation.canGoForward);
            }} else {{
                canGoBack = window.history.length > 1;
            }}

            if (window.__TAURI_INTERNALS__ && currentUrl && !currentUrl.startsWith('about:') && currentUrl !== 'aether://newtab') {{
                window.__TAURI_INTERNALS__.invoke('report_tab_nav', {{
                    tabId: currentTabId,
                    url: currentUrl,
                    title: currentTitle,
                    canGoBack: canGoBack,
                    canGoForward: canGoForward
                }});
                window.__TAURI_INTERNALS__.invoke('get_tab_zoom', {{ tabId: currentTabId }}).then(function(z) {{
                    if (z && z !== 1.0) {{
                        document.documentElement.style.zoom = z;
                    }}
                }}).catch(function() {{}});
            }}
        }} catch(e) {{}}
    }}

    // Ctrl + MouseWheel zoom inside webview
    window.addEventListener('wheel', function(e) {{
        if (e.ctrlKey) {{
            e.preventDefault();
            const delta = e.deltaY < 0 ? 0.1 : -0.1;
            if (window.__TAURI_INTERNALS__) {{
                window.__TAURI_INTERNALS__.invoke('get_tab_zoom', {{ tabId: currentTabId }}).then(function(z) {{
                    const cur = z || 1.0;
                    const next = Math.min(3.0, Math.max(0.3, Math.round((cur + delta) * 10) / 10));
                    window.__TAURI_INTERNALS__.invoke('set_tab_zoom', {{ tabId: currentTabId, zoomFactor: next }});
                }}).catch(function() {{}});
            }}
        }}
    }}, {{ passive: false }});

    if (document.readyState === 'complete') {{
        syncNav();
    }} else {{
        window.addEventListener('DOMContentLoaded', syncNav);
        window.addEventListener('load', syncNav);
    }}
    window.addEventListener('popstate', syncNav);
    window.addEventListener('hashchange', syncNav);
    if (window.navigation) {{
        window.navigation.addEventListener('currententrychange', syncNav);
    }}
    setInterval(syncNav, 2000);

    // Mouse 4 (back) and Mouse 5 (forward) buttons inside webview
    window.addEventListener('mouseup', function(e) {{
        if (e.button === 3) {{
            e.preventDefault();
            window.history.back();
        }} else if (e.button === 4) {{
            e.preventDefault();
            window.history.forward();
        }}
    }});

    try {{
        const titleEl = document.querySelector('title');
        if (titleEl) {{
            new MutationObserver(syncNav).observe(titleEl, {{ childList: true, characterData: true, subtree: true }});
        }}
    }} catch(e) {{}}

    const _origPush = history.pushState;
    history.pushState = function() {{
        _origPush.apply(this, arguments);
        setTimeout(syncNav, 60);
    }};
    const _origReplace = history.replaceState;
    history.replaceState = function() {{
        _origReplace.apply(this, arguments);
        setTimeout(syncNav, 60);
    }};

    function checkMedia() {{
        try {{
            const media = Array.from(document.querySelectorAll('audio, video'));
            const isPlaying = media.some(m => !m.paused && !m.ended && m.readyState > 1);
            let trackTitle = document.title || '';
            if (window.__TAURI_INTERNALS__) {{
                window.__TAURI_INTERNALS__.invoke('report_audio_status', {{ tabId: currentTabId, isPlaying: isPlaying, title: trackTitle }});
            }}
        }} catch(e) {{}}
    }}
    document.addEventListener('play', checkMedia, true);
    document.addEventListener('pause', checkMedia, true);
    document.addEventListener('ended', checkMedia, true);
    setInterval(checkMedia, 3000);

    // Unpack Facebook / Messenger redirect wrappers (e.g. l.messenger.com/l.php?u=... or lm.facebook.com/l.php?u=...)
    function unwrapUrl(url) {{
        try {{
            const u = new URL(url, window.location.href);
            if ((u.hostname.includes('messenger.com') || u.hostname.includes('facebook.com')) && u.pathname.includes('/l.php')) {{
                const real = u.searchParams.get('u');
                if (real) return decodeURIComponent(real);
            }}
        }} catch(e) {{}}
        return url;
    }}

    function openInAether(url) {{
        if (!url) return;
        try {{
            const targetUrl = unwrapUrl(url);
            window.location.href = "aether-open://link?url=" + encodeURIComponent(targetUrl);
        }} catch(e) {{}}
    }}

    // Intercept window.open
    const _origOpen = window.open;
    window.open = function(url, target, features) {{
        if (url && typeof url === 'string') {{
            openInAether(url);
            return null;
        }}
        return _origOpen ? _origOpen.apply(this, arguments) : null;
    }};

    function findLinkHref(el) {{
        let curr = el;
        while (curr && curr !== document.body && curr !== document.documentElement) {{
            if (curr.tagName === 'A' && curr.href) return curr.href;
            if (curr.getAttribute && curr.getAttribute('role') === 'link') {{
                const dataHref = curr.getAttribute('data-href') || curr.getAttribute('data-lynx-uri');
                if (dataHref) return dataHref;
            }}
            curr = curr.parentElement;
        }}
        return null;
    }}

    // Smart link listener matching Brave / Chrome:
    // - Default: Navigate in current tab (Google search results, articles, regular links)
    // - New Tab only when: target="_blank", middle-click / Ctrl-click / Cmd-click, or chat redirect wrappers
    document.addEventListener('click', function(e) {{
        if (e.button !== 0 && e.button !== 1) return;

        const rawHref = findLinkHref(e.target);
        if (!rawHref || (!rawHref.startsWith('http://') && !rawHref.startsWith('https://'))) {{
            return;
        }}

        let el = e.target;
        while (el && el.tagName !== 'A' && el !== document.body) {{
            el = el.parentElement;
        }}
        const targetAttr = el && el.getAttribute ? el.getAttribute('target') : null;
        const isBlank = targetAttr === '_blank' || (el && el.target === '_blank');
        const isUserForcedNewTab = e.button === 1 || e.ctrlKey || e.metaKey;

        // Detect chat / messenger external outlink wrappers (e.g. sent via Messenger, Facebook, Reddit outlink)
        const isChatRedirect = rawHref.includes('l.messenger.com/l.php') 
            || rawHref.includes('lm.facebook.com/l.php') 
            || rawHref.includes('out.reddit.com')
            || (window.location.hostname.includes('messenger.com') && rawHref !== window.location.href);

        if (isBlank || isUserForcedNewTab || isChatRedirect) {{
            e.preventDefault();
            e.stopPropagation();
            openInAether(rawHref);
        }}
    }}, true);
}})();
"#, active_tab.id);

                let shield_script = if let Some(state) = app.try_state::<AppState>() {
                    state.shield.generate_shield_injection_script(&active_tab.id)
                } else {
                    String::new()
                };
                let combined_script = format!("{}\n{}", init_script, shield_script);

                let app_nav = app.clone();
                let app_dl = app.clone();
                let app_new_win = app.clone();
                let tab_id_nav = active_tab.id.clone();

                let chrome_ua = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/133.0.0.0 Safari/537.36";
                let builder = WebviewBuilder::new(&active_label, WebviewUrl::External(parsed_url))
                    .user_agent(chrome_ua)
                    .initialization_script(&combined_script)
                    .on_new_window(move |url, _features| {
                        log_debug(&format!("on_new_window requested: {}", url));
                        let app_handle = app_new_win.clone();
                        let url_str = url.to_string();
                        tauri::async_runtime::spawn(async move {
                            let _ = open_link_in_new_tab(url_str, app_handle).await;
                        });
                        tauri::webview::NewWindowResponse::Deny
                    })
                    .on_navigation(move |url| {
                        if url.scheme() == "aether-open" {
                            log_debug(&format!("aether-open navigation intercepted: {}", url));
                            for (k, v) in url.query_pairs() {
                                if k == "url" {
                                    let target_url = v.to_string();
                                    let app_h = app_nav.clone();
                                    tauri::async_runtime::spawn(async move {
                                        let _ = open_link_in_new_tab(target_url, app_h).await;
                                    });
                                    break;
                                }
                            }
                            return false;
                        }

                        if let Some(state) = app_nav.try_state::<AppState>() {
                            if let Some(host) = url.host_str() {
                                if state.shield.is_domain_blocked(host) {
                                    state.shield.record_blocked(&tab_id_nav, host, "Navigation");
                                    log_debug(&format!("Aether Shield blocked navigation: {}", host));
                                    return false;
                                }
                            }
                            let url_str = url.to_string();
                            let host_title = url.host_str().unwrap_or(&url_str).to_string();
                            state.pool.update_tab_navigation(&tab_id_nav, &url_str, &host_title);
                            let _ = state.db.record_visit(&url_str, &host_title);
                            let _ = app_nav.emit("tabs-updated", ());
                        }
                        true
                    })
                    .on_download(move |_wv, event| {
                        match event {
                            tauri::webview::DownloadEvent::Requested { url, destination } => {
                                log_debug(&format!("Download requested: {}", url));
                                if let Some(state) = app_dl.try_state::<AppState>() {
                                    state.downloads.register_requested(url.as_str(), destination.as_path());
                                }
                            }
                            tauri::webview::DownloadEvent::Finished { url, path, success } => {
                                log_debug(&format!("Download finished: url={}, success={}", url, success));
                                if let Some(state) = app_dl.try_state::<AppState>() {
                                    state.downloads.register_finished(url.as_str(), path.as_deref(), success);
                                }
                            }
                            _ => {}
                        }
                        true
                    });

                match window.add_child(builder, pos, size) {
                    Ok(wv) => {
                        let _ = wv.set_focus();
                    }
                    Err(e) => {
                        log_debug(&format!("Error creating webview: {}", e));
                    }
                }
            }

            // 2. Hide inactive tabs AFTER the active tab is presented (atomic zero-frame flicker swap)
            if let Some(state) = app.try_state::<AppState>() {
                let all_tabs = state.pool.get_all_tabs();
                for other in all_tabs.iter().filter(|t| t.id != active_tab.id) {
                    let other_label = tab_label(&other.id);
                    if let Some(wv) = app.get_webview(&other_label) {
                        if other.is_hibernated {
                            let _ = wv.close();
                        } else {
                            let _ = wv.hide();
                        }
                    }
                }
            }
        }
    }
}

fn resize_active_webview(app: &AppHandle) {
    if let Some(state) = app.try_state::<AppState>() {
        let top_offset = state.top_offset.load(Ordering::Relaxed) as f64;
        let tabs = state.pool.get_all_tabs();
        if let Some(active) = tabs.iter().find(|t| t.is_active) {
            if active.url == "aether://newtab" || active.url.is_empty() || active.url == "about:blank" {
                return;
            }
            let label = tab_label(&active.id);
            if let Some(window) = app.get_window("main") {
                if let Some((pos, size)) = get_content_rect(&window, top_offset) {
                    if let Some(wv) = app.get_webview(&label) {
                        let _ = wv.set_bounds(tauri::Rect {
                            position: pos.into(),
                            size: size.into(),
                        });
                    }
                }
            }
        }
    }
}

#[tauri::command]
fn get_tabs(state: State<'_, AppState>) -> Vec<TabItem> {
    state.pool.get_all_tabs()
}

#[tauri::command]
async fn create_tab(url: String, app: AppHandle, state: State<'_, AppState>) -> Result<TabItem, String> {
    log_debug(&format!("create_tab invoked: url={}", url));
    let (new_tab, evicted) = state.pool.create_tab(&url);
    if let Some(evicted_id) = evicted {
        let label = tab_label(&evicted_id);
        if let Some(wv) = app.get_webview(&label) {
            let _ = wv.close();
        }
    }
    let _ = state.db.record_visit(&new_tab.url, &new_tab.title);

    sync_webviews(&app, &new_tab);
    Ok(new_tab)
}

fn clean_link_url(url: &str) -> String {
    if let Ok(parsed) = url::Url::parse(url) {
        if parsed.host_str().map(|h| h.contains("messenger.com") || h.contains("facebook.com")).unwrap_or(false) 
            && parsed.path().contains("/l.php") 
        {
            for (k, v) in parsed.query_pairs() {
                if k == "u" {
                    return v.to_string();
                }
            }
        }
    }
    url.to_string()
}

#[tauri::command]
async fn open_link_in_new_tab(url: String, app: AppHandle) -> Result<TabItem, String> {
    let target_url = clean_link_url(&url);
    log_debug(&format!("open_link_in_new_tab: target={}", target_url));
    if let Some(state) = app.try_state::<AppState>() {
        let (new_tab, evicted) = state.pool.create_tab(&target_url);
        if let Some(evicted_id) = evicted {
            let label = tab_label(&evicted_id);
            if let Some(wv) = app.get_webview(&label) {
                let _ = wv.close();
            }
        }
        let _ = state.db.record_visit(&new_tab.url, &new_tab.title);
        sync_webviews(&app, &new_tab);
        let _ = app.emit("tabs-updated", ());
        Ok(new_tab)
    } else {
        Err("AppState missing".to_string())
    }
}

#[tauri::command]
async fn switch_tab(tab_id: String, app: AppHandle, state: State<'_, AppState>) -> Result<Option<TabItem>, String> {
    log_debug(&format!("switch_tab invoked: tab_id={}", tab_id));
    if let Some((active_tab, _woken_up, evicted)) = state.pool.switch_tab(&tab_id) {
        if let Some(evicted_id) = evicted {
            let label = tab_label(&evicted_id);
            if let Some(wv) = app.get_webview(&label) {
                let _ = wv.close();
            }
        }
        sync_webviews(&app, &active_tab);
        Ok(Some(active_tab))
    } else {
        Ok(None)
    }
}

#[tauri::command]
async fn close_tab(tab_id: String, app: AppHandle, state: State<'_, AppState>) -> Result<Option<String>, String> {
    log_debug(&format!("close_tab invoked: tab_id={}", tab_id));
    if let Some(tab) = state.pool.get_tab(&tab_id) {
        if tab.url != "aether://newtab" && !tab.url.is_empty() && tab.url != "about:blank" {
            let _ = state.db.add_closed_tab(&tab.url, &tab.title);
        }
    }
    let label = tab_label(&tab_id);
    if let Some(wv) = app.get_webview(&label) {
        let _ = wv.close();
    }
    state.shield.clear_tab_stats(&tab_id);

    let next_id = state.pool.close_tab(&tab_id);

    if let Some(ref next_active) = next_id {
        let all_tabs = state.pool.get_all_tabs();
        if let Some(target) = all_tabs.iter().find(|t| &t.id == next_active) {
            sync_webviews(&app, target);
        }
    } else {
        let (new_tab, _) = state.pool.create_tab("aether://newtab");
        sync_webviews(&app, &new_tab);
        state.mem_monitor.purge_memory();
        return Ok(Some(new_tab.id));
    }
    state.mem_monitor.purge_memory();
    Ok(next_id)
}

#[tauri::command]
async fn navigate_tab(tab_id: String, url: String, title: String, app: AppHandle, state: State<'_, AppState>) -> Result<(), String> {
    log_debug(&format!("navigate_tab invoked: tab_id={}, url={}", tab_id, url));
    state.pool.update_tab_navigation(&tab_id, &url, &title);
    let _ = state.db.record_visit(&url, &title);

    // Apply domain zoom if previously saved
    if let Ok(parsed) = url::Url::parse(&url) {
        if let Some(domain) = parsed.host_str() {
            if let Ok(Some(saved_zoom)) = state.db.get_domain_zoom(domain) {
                state.pool.set_zoom_factor(&tab_id, saved_zoom);
            }
        }
    }

    let all = state.pool.get_all_tabs();
    if let Some(tab) = all.iter().find(|t| t.id == tab_id) {
        let label = tab_label(&tab_id);
        if let Some(wv) = app.get_webview(&label) {
            if let Ok(parsed) = url.parse::<tauri::Url>() {
                let _ = wv.navigate(parsed);
            }
        } else if tab.is_active {
            sync_webviews(&app, tab);
        }
    }
    Ok(())
}

#[tauri::command]
fn report_audio_status(tab_id: String, is_playing: bool, title: Option<String>, _app: AppHandle, state: State<'_, AppState>) {
    state.pool.set_playing_audio(&tab_id, is_playing);
    if let Some(t) = title {
        if !t.is_empty() {
            state.pool.update_tab_title(&tab_id, &t);
        }
    }
    // If a background tab pauses or stops, compact memory without killing the webview
    if !is_playing {
        state.mem_monitor.purge_memory();
    }
}

#[tauri::command]
fn toggle_tab_playback(tab_id: String, app: AppHandle) {
    let label = tab_label(&tab_id);
    if let Some(wv) = app.get_webview(&label) {
        let js = "Array.from(document.querySelectorAll('audio, video')).forEach(m => { if (m.paused) m.play(); else m.pause(); });";
        let _ = wv.eval(js);
    }
}

#[tauri::command]
fn set_top_offset(offset: f64, app: AppHandle, state: State<'_, AppState>) {
    log_debug(&format!("set_top_offset invoked: {}", offset));
    state.top_offset.store(offset.round() as u32, Ordering::Relaxed);
    resize_active_webview(&app);
}

#[tauri::command]
fn set_webview_visible(visible: bool, app: AppHandle, state: State<'_, AppState>) {
    let tabs = state.pool.get_all_tabs();
    if let Some(active) = tabs.iter().find(|t| t.is_active) {
        if active.url != "aether://newtab" && !active.url.is_empty() && active.url != "about:blank" && !active.is_hibernated {
            let label = tab_label(&active.id);
            if let Some(wv) = app.get_webview(&label) {
                if visible {
                    let _ = wv.show();
                } else {
                    let _ = wv.hide();
                }
            }
        }
    }
}

#[tauri::command]
fn toggle_pin_tab(tab_id: String, state: State<'_, AppState>) -> Option<bool> {
    state.pool.toggle_pin(&tab_id)
}

#[tauri::command]
fn toggle_mute_tab(tab_id: String, app: AppHandle, state: State<'_, AppState>) -> Option<bool> {
    let muted = state.pool.toggle_mute(&tab_id);
    let label = tab_label(&tab_id);
    if let Some(wv) = app.get_webview(&label) {
        let is_muted = muted.unwrap_or(false);
        let js = format!("Array.from(document.querySelectorAll('audio, video')).forEach(m => {{ m.muted = {}; }});", is_muted);
        let _ = wv.eval(&js);
    }
    muted
}

#[tauri::command]
fn hibernate_tab_manual(tab_id: String, state: State<'_, AppState>) -> bool {
    let hibernated = state.pool.hibernate_tab(&tab_id);
    if hibernated {
        state.mem_monitor.purge_memory();
    }
    hibernated
}

#[tauri::command]
fn get_memory_stats(state: State<'_, AppState>) -> MemoryStatsResponse {
    let (app_mb, total_mb, used_mb) = state.mem_monitor.get_memory_stats();
    let saved_mb = state.pool.get_total_memory_saved();
    MemoryStatsResponse {
        app_memory_mb: (app_mb * 10.0).round() / 10.0,
        total_system_memory_mb: (total_mb * 10.0).round() / 10.0,
        used_system_memory_mb: (used_mb * 10.0).round() / 10.0,
        memory_saved_mb: (saved_mb * 10.0).round() / 10.0,
    }
}

#[tauri::command]
fn search_history(query: String, limit: Option<usize>, state: State<'_, AppState>) -> Vec<HistoryItem> {
    state.db.search_history(&query, limit.unwrap_or(8)).unwrap_or_default()
}

#[tauri::command]
fn get_bookmarks(state: State<'_, AppState>) -> Vec<BookmarkItem> {
    state.db.get_bookmarks().unwrap_or_default()
}

#[tauri::command]
fn add_bookmark(url: String, title: String, favicon: Option<String>, folder: Option<String>, state: State<'_, AppState>) -> Result<(), String> {
    state.db.add_bookmark(&url, &title, favicon.as_deref(), folder.as_deref()).map_err(|e| e.to_string())
}

#[tauri::command]
fn delete_bookmark(id: i64, state: State<'_, AppState>) -> Result<(), String> {
    state.db.delete_bookmark(id).map_err(|e| e.to_string())
}

#[tauri::command]
fn purge_all_inactive_tabs(state: State<'_, AppState>) -> usize {
    let purged = state.pool.purge_all_inactive();
    state.mem_monitor.purge_memory();
    purged.len()
}

#[tauri::command]
fn clear_history(state: State<'_, AppState>) -> Result<usize, String> {
    state.db.clear_history().map_err(|e| e.to_string())
}

#[tauri::command]
fn save_session_state(state: State<'_, AppState>) -> Result<(), String> {
    let tabs = state.pool.get_all_tabs();
    let json = serde_json::to_string(&tabs).map_err(|e| e.to_string())?;
    state.db.save_session(&json).map_err(|e| e.to_string())
}

#[tauri::command]
fn minimize_window(app: AppHandle) {
    if let Some(window) = app.get_window("main") {
        let _ = window.minimize();
    }
}

#[tauri::command]
fn toggle_maximize_window(app: AppHandle) {
    if let Some(window) = app.get_window("main") {
        if window.is_maximized().unwrap_or(false) {
            let _ = window.unmaximize();
        } else {
            let _ = window.maximize();
        }
    }
}

#[tauri::command]
fn toggle_fullscreen(app: AppHandle) {
    if let Some(window) = app.get_window("main") {
        if let Ok(fs) = window.is_fullscreen() {
            let _ = window.set_fullscreen(!fs);
        }
    }
}

#[tauri::command]
fn close_window(state: State<'_, AppState>) {
    log_debug("close_window command invoked. Exiting.");
    let _ = save_session_state(state);
    std::process::exit(0);
}

#[tauri::command]
fn close_app(state: State<'_, AppState>) {
    log_debug("close_app command invoked. Exiting.");
    let _ = save_session_state(state);
    std::process::exit(0);
}

// ==========================================
// Native Network Shield Commands
// ==========================================

#[tauri::command]
fn get_shield_status(tab_id: Option<String>, state: State<'_, AppState>) -> ShieldStatusResponse {
    let tid = tab_id.unwrap_or_default();
    state.shield.get_status(&tid)
}

#[tauri::command]
fn toggle_shield(enabled: bool, state: State<'_, AppState>) -> bool {
    state.shield.set_enabled(enabled);
    state.shield.is_enabled()
}

#[tauri::command]
fn report_shield_blocked(tab_id: String, domain: String, category: String, state: State<'_, AppState>) -> u64 {
    state.shield.record_blocked(&tab_id, &domain, &category)
}

#[tauri::command]
fn get_tab_shield_stats(tab_id: String, state: State<'_, AppState>) -> TabShieldStats {
    state.shield.get_tab_stats(&tab_id)
}

// ==========================================
// Apple Glass Download Management Commands
// ==========================================

#[tauri::command]
fn get_downloads(state: State<'_, AppState>) -> Vec<DownloadItem> {
    state.downloads.get_all_downloads()
}

#[tauri::command]
fn start_download(url: String, filename: Option<String>, state: State<'_, AppState>) -> Result<DownloadItem, String> {
    state.downloads.start_manual_download(url, filename)
}

#[tauri::command]
fn cancel_download(id: String, state: State<'_, AppState>) -> bool {
    state.downloads.cancel_download(&id)
}

#[tauri::command]
fn reveal_download(id: String, state: State<'_, AppState>) -> Result<(), String> {
    state.downloads.reveal_in_explorer(&id)
}

#[tauri::command]
fn open_download(id: String, state: State<'_, AppState>) -> Result<(), String> {
    state.downloads.open_file(&id)
}

#[tauri::command]
fn clear_completed_downloads(state: State<'_, AppState>) -> usize {
    state.downloads.clear_completed()
}

// ==========================================
// Browser & Account Migration Commands
// ==========================================

#[tauri::command]
fn detect_installed_browsers() -> Vec<DetectedBrowser> {
    detect_available_browsers()
}

#[tauri::command]
fn import_browser_data(browser_id: String, state: State<'_, AppState>) -> Result<ImportResult, String> {
    import_from_browser(&browser_id, &state.db)
}

#[tauri::command]
fn get_imported_accounts(state: State<'_, AppState>) -> Result<Vec<AccountItem>, String> {
    state.db.get_accounts().map_err(|e| e.to_string())
}

#[tauri::command]
fn report_tab_nav(
    tab_id: String,
    url: String,
    title: String,
    can_go_back: Option<bool>,
    can_go_forward: Option<bool>,
    app: AppHandle,
    state: State<'_, AppState>,
) {
    let back = can_go_back.unwrap_or(false);
    let forward = can_go_forward.unwrap_or(false);
    state.pool.update_nav_state(&tab_id, &url, &title, back, forward);
    let _ = state.db.record_visit(&url, &title);
    let _ = app.emit("tabs-updated", ());
}

#[tauri::command]
fn go_back_tab(tab_id: String, app: AppHandle) {
    let label = tab_label(&tab_id);
    if let Some(wv) = app.get_webview(&label) {
        let _ = wv.eval("window.history.back();");
    }
}

#[tauri::command]
fn go_forward_tab(tab_id: String, app: AppHandle) {
    let label = tab_label(&tab_id);
    if let Some(wv) = app.get_webview(&label) {
        let _ = wv.eval("window.history.forward();");
    }
}

#[tauri::command]
async fn reopen_closed_tab(app: AppHandle, state: State<'_, AppState>) -> Result<Option<TabItem>, String> {
    if let Ok(Some(closed)) = state.db.pop_closed_tab() {
        let (new_tab, evicted) = state.pool.create_tab(&closed.url);
        if let Some(evicted_id) = evicted {
            let label = tab_label(&evicted_id);
            if let Some(wv) = app.get_webview(&label) {
                let _ = wv.close();
            }
        }
        sync_webviews(&app, &new_tab);
        let _ = app.emit("tabs-updated", ());
        Ok(Some(new_tab))
    } else {
        Ok(None)
    }
}

#[tauri::command]
fn get_recently_closed_tabs(state: State<'_, AppState>) -> Vec<database::ClosedTabItem> {
    state.db.get_recent_closed_tabs().unwrap_or_default()
}

#[tauri::command]
fn reorder_tabs(tab_ids: Vec<String>, state: State<'_, AppState>) {
    state.pool.reorder_tabs(tab_ids);
}

#[tauri::command]
fn set_tab_zoom(tab_id: String, zoom_factor: f64, app: AppHandle, state: State<'_, AppState>) -> Result<(), String> {
    state.pool.set_zoom_factor(&tab_id, zoom_factor);
    let label = tab_label(&tab_id);
    if let Some(wv) = app.get_webview(&label) {
        let js = format!("document.documentElement.style.zoom = '{}';", zoom_factor);
        let _ = wv.eval(&js);
    }
    if let Some(tab) = state.pool.get_tab(&tab_id) {
        if let Ok(parsed) = url::Url::parse(&tab.url) {
            if let Some(domain) = parsed.host_str() {
                let _ = state.db.set_domain_zoom(domain, zoom_factor);
            }
        }
    }
    let _ = app.emit("tabs-updated", ());
    Ok(())
}

#[tauri::command]
fn get_tab_zoom(tab_id: String, state: State<'_, AppState>) -> f64 {
    state.pool.get_tab(&tab_id).map(|t| t.zoom_factor).unwrap_or(1.0)
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    std::panic::set_hook(Box::new(|info| {
        log_debug(&format!("FATAL PANIC: {}", info));
    }));
    log_debug("Aether Browser run() entrypoint started.");

    #[cfg(windows)]
    {
        if std::env::var("WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS").is_err() {
            std::env::set_var(
                "WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS",
                "--renderer-process-limit=1 \
                 --process-per-site \
                 --force-gpu-mem-available-mb=32 \
                 --disable-gpu-memory-buffer-compositor-resources \
                 --disable-gpu-memory-buffer-video-frames \
                 --disable-site-isolation-trials \
                 --disable-features=IsolateOrigins,site-per-process,PreloadMediaEngagementData \
                 --gpu-rasterization-msaa-sample-count=0 \
                 --disk-cache-size=33554432 \
                 --media-cache-size=16777216 \
                 --disable-breakpad \
                 --enable-features=msSleepingTabs \
                 --disable-background-networking \
                 --disable-component-update"
            );
            log_debug("Applied WebView2 ultra-low-memory optimization flags.");
        }
    }

    let app_dir = get_app_data_dir();
    let _ = std::fs::create_dir_all(&app_dir);
    let db_path = app_dir.join("aether_browser.db");

    log_debug(&format!("Opening database at {:?}", db_path));
    let db = match BrowserDb::new(db_path) {
        Ok(d) => {
            log_debug("Database initialized successfully.");
            d
        }
        Err(e) => {
            log_debug(&format!("Failed to open DB: {}. Trying fallback memory DB.", e));
            BrowserDb::new(PathBuf::from(":memory:")).expect("Failed in-memory DB")
        }
    };

    let pool = TabPoolManager::new(6); // Keep up to 6 warm tabs for instant, zero-reload switching
    let mem_monitor = MemoryMonitor::new();

    // Check if launched with a URL argument (e.g. from external link click / desktop Messenger)
    let initial_cli_url = std::env::args()
        .skip(1)
        .find(|arg| arg.starts_with("http://") || arg.starts_with("https://"));

    if let Some(url) = initial_cli_url {
        log_debug(&format!("Opening initial CLI argument URL: {}", url));
        let clean = clean_link_url(&url);
        pool.create_tab(&clean);
    } else {
        // Check for saved session recovery
        if let Ok(Some(json)) = db.load_session() {
            if let Ok(saved_tabs) = serde_json::from_str::<Vec<TabItem>>(&json) {
                if !saved_tabs.is_empty() {
                    log_debug(&format!("Restoring {} saved tabs from session.", saved_tabs.len()));
                    pool.restore_session_tabs(saved_tabs);
                }
            }
        }

        if pool.get_all_tabs().is_empty() {
            log_debug("Creating default tab aether://newtab");
            pool.create_tab("aether://newtab");
        }
    }

    let shield = Arc::new(shield::ShieldManager::new());
    let downloads = Arc::new(downloads::DownloadManager::new());

    let app_state = AppState {
        pool: Arc::new(pool),
        db: Arc::new(db),
        mem_monitor: Arc::new(mem_monitor),
        shield,
        downloads,
        top_offset: AtomicU32::new(112),
    };

    std::panic::set_hook(Box::new(|info| {
        log_debug(&format!("RUST PANIC: {}", info));
    }));

    log_debug("Configuring Tauri Builder...");
    let run_res = tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .manage(app_state)
        .setup(|app| {
            log_debug("tauri::Builder setup hook executing.");

            // Start local IPC TCP listener to receive URLs opened from external applications
            let app_handle_ipc = app.handle().clone();
            std::thread::spawn(move || {
                use std::io::{BufRead, BufReader};
                use std::net::TcpListener;
                if let Ok(listener) = TcpListener::bind("127.0.0.1:49271") {
                    for stream in listener.incoming().flatten() {
                        let mut reader = BufReader::new(stream);
                        let mut line = String::new();
                        if reader.read_line(&mut line).is_ok() {
                            let url = line.trim().to_string();
                            if url.starts_with("http://") || url.starts_with("https://") {
                                let app_h = app_handle_ipc.clone();
                                tauri::async_runtime::spawn(async move {
                                    let _ = open_link_in_new_tab(url, app_h).await;
                                });
                                if let Some(win) = app_handle_ipc.get_window("main") {
                                    let _ = win.unminimize();
                                    let _ = win.show();
                                    let _ = win.set_focus();
                                }
                            }
                        }
                    }
                }
            });

            if let Some(window) = app.get_window("main") {
                log_debug("Successfully retrieved window 'main'.");
                let _ = window.maximize();
                let _ = window.show();
                let _ = window.set_focus();
                let app_handle = app.handle().clone();
                window.on_window_event(move |event| {
                    match event {
                        tauri::WindowEvent::CloseRequested { .. } => {
                            log_debug("WindowEvent::CloseRequested caught. Terminating cleanly.");
                            if let Some(st) = app_handle.try_state::<AppState>() {
                                let _ = save_session_state(st);
                            }
                            std::process::exit(0);
                        }
                        tauri::WindowEvent::Resized(_) => {
                            resize_active_webview(&app_handle);
                        }
                        tauri::WindowEvent::Focused(focused) => {
                            if !focused {
                                if let Some(st) = app_handle.try_state::<AppState>() {
                                    st.mem_monitor.purge_memory();
                                }
                            }
                        }
                        _ => {}
                    }
                });

                // Attach child webview for the initial active tab
                if let Some(st) = app.try_state::<AppState>() {
                    let tabs = st.pool.get_all_tabs();
                    if let Some(active) = tabs.iter().find(|t| t.is_active) {
                        log_debug(&format!("Displaying initial active tab: {} ({})", active.id, active.url));
                        sync_webviews(app.handle(), active);
                    }
                }
            } else {
                log_debug("ERROR: app.get_window('main') returned None!");
            }
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            get_tabs,
            create_tab,
            open_link_in_new_tab,
            switch_tab,
            close_tab,
            navigate_tab,
            report_audio_status,
            toggle_tab_playback,
            set_top_offset,
            set_webview_visible,
            minimize_window,
            toggle_maximize_window,
            toggle_fullscreen,
            close_window,
            toggle_pin_tab,
            toggle_mute_tab,
            hibernate_tab_manual,
            get_memory_stats,
            search_history,
            get_bookmarks,
            add_bookmark,
            delete_bookmark,
            purge_all_inactive_tabs,
            clear_history,
            save_session_state,
            close_app,
            get_shield_status,
            toggle_shield,
            report_shield_blocked,
            get_tab_shield_stats,
            get_downloads,
            start_download,
            cancel_download,
            reveal_download,
            open_download,
            clear_completed_downloads,
            detect_installed_browsers,
            import_browser_data,
            get_imported_accounts,
            report_tab_nav,
            go_back_tab,
            go_forward_tab,
            reopen_closed_tab,
            get_recently_closed_tabs,
            reorder_tabs,
            set_tab_zoom,
            get_tab_zoom
        ])
        .run(tauri::generate_context!());

    log_debug(&format!("Tauri .run() completed with result: {:?}", run_res));
    if let Err(ref e) = run_res {
        log_debug(&format!("FATAL: Tauri run failed: {}", e));
    }
}
