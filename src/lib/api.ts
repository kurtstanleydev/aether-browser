import type { 
  TabItem, 
  MemoryStatsResponse, 
  HistoryItem, 
  BookmarkItem, 
  ShieldStatusResponse, 
  TabShieldStats, 
  DownloadItem,
  DetectedBrowser,
  ImportResult,
  AccountItem,
  ClosedTabItem
} from '../types';

// Fallback in-memory mock for Vite HMR web preview
let mockTabs: TabItem[] = [
  {
    id: 'tab-1',
    title: 'DuckDuckGo — Privacy, simplified.',
    url: 'https://duckduckgo.com',
    is_active: true,
    is_hibernated: false,
    is_pinned: false,
    is_muted: false,
    is_playing_audio: false,
    memory_mb: 88.5,
    memory_saved_mb: 0.0,
    scroll_y: 0,
  }
];

let mockBookmarks: BookmarkItem[] = [
  { id: 1, title: 'DuckDuckGo', url: 'https://duckduckgo.com', created_at: new Date().toISOString() },
  { id: 2, title: 'GitHub', url: 'https://github.com', created_at: new Date().toISOString() },
  { id: 3, title: 'Rust Lang', url: 'https://rust-lang.org', created_at: new Date().toISOString() },
  { id: 4, title: 'Hacker News', url: 'https://news.ycombinator.com', created_at: new Date().toISOString() },
];

async function callTauri<T>(cmd: string, args: Record<string, unknown> = {}): Promise<T> {
  const { invoke } = await import('@tauri-apps/api/core');
  return await invoke<T>(cmd, args);
}

export async function getTabs(): Promise<TabItem[]> {
  try {
    return await callTauri<TabItem[]>('get_tabs');
  } catch (e) {
    console.warn('Fallback to mock getTabs:', e);
    return mockTabs;
  }
}

export async function createTab(url: string): Promise<TabItem> {
  try {
    return await callTauri<TabItem>('create_tab', { url });
  } catch (e) {
    console.warn('Fallback to mock createTab:', e);
    const id = `tab-${Date.now()}`;
    const newTab: TabItem = {
      id,
      title: url || 'New Tab',
      url: url || 'https://duckduckgo.com',
      is_active: true,
      is_hibernated: false,
      is_pinned: false,
      is_muted: false,
      is_playing_audio: false,
      memory_mb: 85.0,
      memory_saved_mb: 0.0,
      scroll_y: 0,
    };
    mockTabs = mockTabs.map(t => ({ ...t, is_active: false }));
    mockTabs.push(newTab);
    return newTab;
  }
}

export async function switchTab(tabId: string): Promise<TabItem | null> {
  try {
    return await callTauri<TabItem | null>('switch_tab', { tabId });
  } catch (e) {
    console.warn('Fallback to mock switchTab:', e);
    mockTabs = mockTabs.map(t => ({
      ...t,
      is_active: t.id === tabId,
      is_hibernated: t.id === tabId ? false : t.is_hibernated,
    }));
    return mockTabs.find(t => t.id === tabId) || null;
  }
}

export async function closeTab(tabId: string): Promise<string | null> {
  try {
    return await callTauri<string | null>('close_tab', { tabId });
  } catch (e) {
    console.warn('Fallback to mock closeTab:', e);
    mockTabs = mockTabs.filter(t => t.id !== tabId);
    if (mockTabs.length > 0) {
      mockTabs[0].is_active = true;
      return mockTabs[0].id;
    }
    return null;
  }
}

export async function navigateTab(tabId: string, url: string, title: string): Promise<void> {
  try {
    await callTauri('navigate_tab', { tabId, url, title });
  } catch (e) {
    console.warn('Fallback to mock navigateTab:', e);
    const t = mockTabs.find(tab => tab.id === tabId);
    if (t) {
      t.url = url;
      t.title = title;
    }
  }
}

export async function togglePin(tabId: string): Promise<boolean | null> {
  try {
    return await callTauri<boolean | null>('toggle_pin_tab', { tabId });
  } catch {
    const t = mockTabs.find(tab => tab.id === tabId);
    if (t) {
      t.is_pinned = !t.is_pinned;
      return t.is_pinned;
    }
    return null;
  }
}

export async function toggleMute(tabId: string): Promise<boolean | null> {
  try {
    return await callTauri<boolean | null>('toggle_mute_tab', { tabId });
  } catch {
    const t = mockTabs.find(tab => tab.id === tabId);
    if (t) {
      t.is_muted = !t.is_muted;
      return t.is_muted;
    }
    return null;
  }
}

export async function toggleTabPlayback(tabId: string): Promise<void> {
  try {
    await callTauri('toggle_tab_playback', { tabId });
  } catch (e) {
    console.warn('Fallback toggleTabPlayback:', e);
  }
}

export async function hibernateManual(tabId: string): Promise<boolean> {
  try {
    return await callTauri<boolean>('hibernate_tab_manual', { tabId });
  } catch {
    const t = mockTabs.find(tab => tab.id === tabId);
    if (t && !t.is_active && !t.is_pinned) {
      t.is_hibernated = true;
      t.memory_saved_mb = t.memory_mb;
      t.memory_mb = 0;
      return true;
    }
    return false;
  }
}

export async function getMemoryStats(): Promise<MemoryStatsResponse> {
  try {
    return await callTauri<MemoryStatsResponse>('get_memory_stats');
  } catch {
    const appMb = mockTabs.reduce((acc, t) => acc + t.memory_mb, 42.0);
    const savedMb = mockTabs.reduce((acc, t) => acc + t.memory_saved_mb, 0.0);
    return {
      app_memory_mb: Math.round(appMb * 10) / 10,
      total_system_memory_mb: 16384,
      used_system_memory_mb: 7200,
      memory_saved_mb: Math.round(savedMb * 10) / 10,
    };
  }
}

export async function searchHistory(query: string): Promise<HistoryItem[]> {
  try {
    return await callTauri<HistoryItem[]>('search_history', { query, limit: 8 });
  } catch {
    return [];
  }
}

export async function getBookmarks(): Promise<BookmarkItem[]> {
  try {
    return await callTauri<BookmarkItem[]>('get_bookmarks');
  } catch {
    return mockBookmarks;
  }
}

export async function addBookmark(url: string, title: string, favicon?: string, folder?: string): Promise<void> {
  try {
    await callTauri('add_bookmark', { url, title, favicon, folder });
  } catch {
    mockBookmarks.push({
      id: Date.now(),
      folder,
      url,
      title,
      favicon,
      created_at: new Date().toISOString(),
    });
  }
}

export async function deleteBookmark(id: number): Promise<void> {
  try {
    await callTauri('delete_bookmark', { id });
  } catch {
    mockBookmarks = mockBookmarks.filter(b => b.id !== id);
  }
}

export async function closeWindow(): Promise<void> {
  try {
    await callTauri('close_window');
  } catch {
    window.close();
  }
}

export async function minimizeWindow(): Promise<void> {
  try {
    await callTauri('minimize_window');
  } catch {
    // Ignore in preview
  }
}

export async function toggleMaximizeWindow(): Promise<void> {
  try {
    await callTauri('toggle_maximize_window');
  } catch {
    // Ignore in preview
  }
}

export async function toggleFullscreen(): Promise<void> {
  try {
    await callTauri('toggle_fullscreen');
  } catch {
    // Ignore in preview
  }
}

let overlayDepth = 0;

export async function setWebviewVisible(visible: boolean): Promise<void> {
  try {
    await callTauri('set_webview_visible', { visible });
  } catch {
    // Ignore in preview
  }
}

export async function pushOverlay(): Promise<void> {
  overlayDepth++;
  if (overlayDepth === 1) {
    await setWebviewVisible(false);
  }
}

export async function popOverlay(): Promise<void> {
  overlayDepth = Math.max(0, overlayDepth - 1);
  if (overlayDepth === 0) {
    await setWebviewVisible(true);
  }
}

export async function closeApp(): Promise<void> {
  try {
    await callTauri('close_app');
  } catch {
    window.close();
  }
}

export async function purgeAllInactiveTabs(): Promise<number> {
  try {
    return await callTauri<number>('purge_all_inactive_tabs');
  } catch {
    mockTabs = mockTabs.map(t => {
      if (!t.is_active && !t.is_pinned && !t.is_hibernated) {
        return { ...t, is_hibernated: true, memory_saved_mb: t.memory_mb, memory_mb: 0 };
      }
      return t;
    });
    return mockTabs.filter(t => t.is_hibernated).length;
  }
}

export async function clearHistory(): Promise<number> {
  try {
    return await callTauri<number>('clear_history');
  } catch {
    return 0;
  }
}

export async function saveSessionState(): Promise<void> {
  try {
    await callTauri('save_session_state');
  } catch {
    // Ignore in preview
  }
}

export async function setTopOffset(offset: number): Promise<void> {
  try {
    await callTauri('set_top_offset', { offset });
  } catch {
    // Ignore in preview
  }
}

// ==========================================
// Native Network Shield API
// ==========================================

let mockShieldStatus: ShieldStatusResponse = {
  enabled: true,
  total_blocked: 42,
  tab_blocked_count: 7,
  recent_blocked: [
    { domain: 'google-analytics.com', category: 'Tracker', timestamp: '12:04:12', tab_id: 'tab-1' },
    { domain: 'doubleclick.net', category: 'Network Request', timestamp: '12:04:15', tab_id: 'tab-1' },
    { domain: 'connect.facebook.net', category: 'Tracker', timestamp: '12:04:18', tab_id: 'tab-1' },
  ],
};

export async function getShieldStatus(tabId?: string): Promise<ShieldStatusResponse> {
  try {
    return await callTauri<ShieldStatusResponse>('get_shield_status', { tabId: tabId || null });
  } catch {
    return mockShieldStatus;
  }
}

export async function toggleShield(enabled: boolean): Promise<boolean> {
  try {
    return await callTauri<boolean>('toggle_shield', { enabled });
  } catch {
    mockShieldStatus.enabled = enabled;
    return enabled;
  }
}

export async function getTabShieldStats(tabId: string): Promise<TabShieldStats> {
  try {
    return await callTauri<TabShieldStats>('get_tab_shield_stats', { tabId });
  } catch {
    return {
      tab_id: tabId,
      blocked_count: 7,
      blocked_domains: ['google-analytics.com', 'doubleclick.net', 'connect.facebook.net']
    };
  }
}

export async function reportShieldBlocked(tabId: string, domain: string, category: string): Promise<number> {
  try {
    return await callTauri<number>('report_shield_blocked', { tabId, domain, category });
  } catch {
    mockShieldStatus.total_blocked++;
    mockShieldStatus.tab_blocked_count++;
    return mockShieldStatus.total_blocked;
  }
}

// ==========================================
// Apple Glass Download Management API
// ==========================================

let mockDownloads: DownloadItem[] = [];

export async function getDownloads(): Promise<DownloadItem[]> {
  try {
    return await callTauri<DownloadItem[]>('get_downloads');
  } catch {
    return mockDownloads;
  }
}

export async function startDownload(url: string, filename?: string): Promise<DownloadItem> {
  try {
    return await callTauri<DownloadItem>('start_download', { url, filename: filename || null });
  } catch {
    const item: DownloadItem = {
      id: `dl-${Date.now()}`,
      filename: filename || url.split('/').pop() || 'file.bin',
      url,
      file_path: `C:\\Downloads\\${filename || 'file.bin'}`,
      total_bytes: 10485760,
      downloaded_bytes: 5242880,
      speed_bps: 1258291,
      progress_percent: 50.0,
      status: 'downloading',
      start_time: Math.floor(Date.now() / 1000),
      eta_seconds: 4,
    };
    mockDownloads.unshift(item);
    return item;
  }
}

export async function cancelDownload(id: string): Promise<boolean> {
  try {
    return await callTauri<boolean>('cancel_download', { id });
  } catch {
    const item = mockDownloads.find(d => d.id === id);
    if (item) item.status = 'cancelled';
    return true;
  }
}

export async function revealDownload(id: string): Promise<void> {
  try {
    await callTauri('reveal_download', { id });
  } catch (e) {
    console.warn('Fallback revealDownload:', e);
  }
}

export async function openDownload(id: string): Promise<void> {
  try {
    await callTauri('open_download', { id });
  } catch (e) {
    console.warn('Fallback openDownload:', e);
  }
}

export async function clearCompletedDownloads(): Promise<number> {
  try {
    return await callTauri<number>('clear_completed_downloads');
  } catch {
    const before = mockDownloads.length;
    mockDownloads = mockDownloads.filter(d => d.status === 'downloading');
    return before - mockDownloads.length;
  }
}

export async function detectInstalledBrowsers(): Promise<DetectedBrowser[]> {
  try {
    return await callTauri<DetectedBrowser[]>('detect_installed_browsers');
  } catch (e) {
    console.warn('Fallback detectInstalledBrowsers:', e);
    return [];
  }
}

export async function importBrowserData(browserId: string): Promise<ImportResult> {
  try {
    return await callTauri<ImportResult>('import_browser_data', { browserId });
  } catch (e) {
    console.warn('Fallback importBrowserData:', e);
    return {
      browser_id: browserId,
      bookmarks_imported: 0,
      history_imported: 0,
      accounts_imported: 0
    };
  }
}

export async function getImportedAccounts(): Promise<AccountItem[]> {
  try {
    return await callTauri<AccountItem[]>('get_imported_accounts');
  } catch (e) {
    console.warn('Fallback getImportedAccounts:', e);
    return [];
  }
}

export async function goBackTab(tabId: string): Promise<void> {
  try {
    await callTauri<void>('go_back_tab', { tabId });
  } catch (e) {
    console.warn('Fallback goBackTab:', e);
  }
}

export async function goForwardTab(tabId: string): Promise<void> {
  try {
    await callTauri<void>('go_forward_tab', { tabId });
  } catch (e) {
    console.warn('Fallback goForwardTab:', e);
  }
}

export async function reopenClosedTab(): Promise<TabItem | null> {
  try {
    return await callTauri<TabItem | null>('reopen_closed_tab');
  } catch (e) {
    console.warn('Fallback reopenClosedTab:', e);
    return null;
  }
}

export async function getRecentlyClosedTabs(): Promise<ClosedTabItem[]> {
  try {
    return await callTauri<ClosedTabItem[]>('get_recently_closed_tabs');
  } catch (e) {
    console.warn('Fallback getRecentlyClosedTabs:', e);
    return [];
  }
}

export async function reorderTabs(tabIds: string[]): Promise<void> {
  try {
    await callTauri<void>('reorder_tabs', { tabIds });
  } catch (e) {
    console.warn('Fallback reorderTabs:', e);
  }
}

export async function setTabZoom(tabId: string, zoomFactor: number): Promise<void> {
  try {
    await callTauri<void>('set_tab_zoom', { tabId, zoomFactor });
  } catch (e) {
    console.warn('Fallback setTabZoom:', e);
  }
}

export async function getTabZoom(tabId: string): Promise<number> {
  try {
    return await callTauri<number>('get_tab_zoom', { tabId });
  } catch (e) {
    console.warn('Fallback getTabZoom:', e);
    return 1.0;
  }
}


