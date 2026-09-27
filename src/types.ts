export interface TabItem {
  id: string;
  title: string;
  url: string;
  favicon?: string;
  is_active: boolean;
  is_hibernated: boolean;
  is_pinned: boolean;
  is_muted: boolean;
  is_playing_audio: boolean;
  memory_mb: number;
  memory_saved_mb: number;
  scroll_y: number;
  can_go_back?: boolean;
  can_go_forward?: boolean;
  zoom_factor?: number;
}

export interface ClosedTabItem {
  id: number;
  url: string;
  title: string;
  closed_at: string;
}

export interface MemoryStatsResponse {
  app_memory_mb: number;
  total_system_memory_mb: number;
  used_system_memory_mb: number;
  memory_saved_mb: number;
}

export interface HistoryItem {
  id: number;
  url: string;
  title: string;
  visited_at: string;
}

export interface BookmarkItem {
  id: number;
  folder?: string;
  url: string;
  title: string;
  favicon?: string;
  created_at: string;
}

export interface BlockedEvent {
  domain: string;
  category: string;
  timestamp: string;
  tab_id: string;
}

export interface ShieldStatusResponse {
  enabled: boolean;
  total_blocked: number;
  tab_blocked_count: number;
  recent_blocked: BlockedEvent[];
}

export interface TabShieldStats {
  tab_id: string;
  blocked_count: number;
  blocked_domains: string[];
}

export interface DownloadItem {
  id: string;
  filename: string;
  url: string;
  file_path: string;
  total_bytes: number;
  downloaded_bytes: number;
  speed_bps: number;
  progress_percent: number;
  status: 'downloading' | 'completed' | 'cancelled' | 'failed';
  start_time: number;
  eta_seconds?: number | null;
  error_message?: string | null;
}

export interface DetectedAccount {
  email: string;
  display_name: string;
  avatar_url?: string;
}

export interface DetectedBrowser {
  id: string;
  name: string;
  user_data_path: string;
  has_bookmarks: boolean;
  has_history: boolean;
  accounts: DetectedAccount[];
}

export interface ImportResult {
  browser_id: string;
  bookmarks_imported: number;
  history_imported: number;
  accounts_imported: number;
}

export interface AccountItem {
  id: number;
  browser_source: string;
  email: string;
  display_name?: string;
  avatar_url?: string;
  last_synced: string;
}
