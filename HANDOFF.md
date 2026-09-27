# Aether Browser — Comprehensive System Architecture & Engineering Handoff

> **Version:** 0.1.0-release  
> **Last Verified:** September 2026  
> **Target OS:** Windows 10/11 (x86_64, Windows PowerShell)  
> **Tech Stack:** Tauri v2, Rust 1.80+, Svelte 5 (Runes), TypeScript, SQLite 3 (WAL), Microsoft Edge WebView2

---

## 1. Executive Summary & Core Philosophy

**Aether Browser** is an ultra-lightweight, high-performance desktop web browser engineered from first principles to solve the bloat, telemetry, and uncontrolled RAM consumption endemic to modern Chromium-based browsers.

### Core Directives & Architectural Invariants:
1. **Strict RAM Ceiling (< 100 MB Target):**
   Physical working set memory across the entire process tree (Tauri host + WebView2 manager + GPU process + Renderers) is aggressively reclaimed using a recursive Win32 working-set compaction engine and zero-footprint tab virtualization.
2. **Apple macOS / iOS Liquid Glassmorphism:**
   Minimalist obsidian dark aesthetic, true background blur (`backdrop-filter: blur(20px)`), frosted glass borders, subtle hover glows, and tactile Web Audio synthesized micro-haptics (`tap`, `click`, `pop`, `snap`).
3. **Zero "AI-Slop" Guarantee:**
   Strictly banned decorative multi-color gradient border accents, fuzzy color blur orbs, marketing banners, and technical developer jargon. The interface remains clean, distraction-free, and high-signal.
4. **Deterministic Win32 Overlay Management:**
   WebView2 is an HWND child window rendered directly on top of the Svelte UI surface. Modals, flyouts, and dropdowns coordinate visibility via a centralized reference-counted overlay controller (`pushOverlay()` / `popOverlay()`) to eliminate rendering glitches and race conditions.
5. **Native Privacy & Security:**
   Network Shield blocks ads and trackers before network dispatch at the Rust engine level, complemented by client-side fetch interception and cosmetic element blocking.

---

## 2. Directory Structure & File Map

```
C:\SIDEPROJECTS\aether-browser\
├── package.json                   # SvelteKit + Vite + Lucide + Tailwind config
├── svelte.config.js               # SvelteKit configuration (static adapter)
├── vite.config.js                 # Vite bundler & Tauri integration
├── HANDOFF.md                     # This document (engineering handoff & spec)
├── README.md                      # Public project documentation & quickstart
├── src\
│   ├── app.css                    # Tailwind tokens, obsidian glass classes, custom scrollbars
│   ├── app.html                   # HTML template root
│   ├── types.ts                   # Unified TypeScript interfaces (tabs, stats, downloads, history)
│   ├── lib\
│   │   ├── api.ts                 # Tauri IPC client wrapper & reference-counted overlay manager
│   │   ├── favicon.ts             # Google S2 favicon resolver with offline fallbacks
│   │   └── haptics.ts             # Web Audio API synthesized tactile micro-sound synthesizer
│   ├── components\
│   │   ├── AccountManagerModal.svelte  # Multi-browser Google/Brave account profile manager
│   │   ├── BookmarksBar.svelte    # Safari/Arc style bookmarks toolbar with folder flyouts
│   │   ├── CommandPalette.svelte  # Spotlight / Raycast command runner (Ctrl + K)
│   │   ├── DownloadPill.svelte    # Toolbar circular SVG progress ring & glass download manager
│   │   ├── LandingPage.svelte     # Minimalist, distraction-free new-tab startpage
│   │   ├── MediaController.svelte # Floating media playback controller & pip trigger
│   │   ├── Omnibox.svelte         # Address bar, URL suggestions, security lock, RAM pill
│   │   ├── ShieldPill.svelte      # Ad/tracker blocker flyout with live telemetry toggles
│   │   └── TabBar.svelte          # Liquid glass tab bar with audio sentry & traffic lights
│   └── routes\
│       ├── +layout.svelte         # Root application layout wrapper
│       ├── +layout.ts             # Client-side routing configuration
│       └── +page.svelte           # Core desktop orchestrator, window resizing, hotkey router
└── src-tauri\
    ├── Cargo.toml                 # Rust dependencies (tauri v2, rusqlite, sysinfo, reqwest, regex)
    ├── tauri.conf.json            # Tauri v2 window capabilities, IPC security, permissions
    └── src\
        ├── main.rs                # Windows entry point (WinMain execution)
        ├── lib.rs                 # Tauri setup, IPC commands, WebView2 pool lifecycle, init scripts
        ├── tab_pool.rs            # Virtualized tab manager, LRU tracking, memory compaction models
        ├── memory_sampler.rs      # Win32 K32EmptyWorkingSet compaction engine & BFS process crawler
        ├── database.rs            # SQLite connection, WAL mode, migrations, history & bookmarks
        ├── shield.rs              # Network Shield rule engine, EasyList matching, cosmetic CSS
        ├── downloads.rs           # Chunked streaming download manager with speed/ETA calculations
        └── importer.rs            # Chrome / Brave / Edge SQLite history & bookmark importer
```

---

## 3. Subsystem Deep-Dive & Architecture

### 3.1 Process & Memory Compaction Engine ([`memory_sampler.rs`](file:///C:/SIDEPROJECTS/aether-browser/src-tauri/src/memory_sampler.rs))
Chromium processes (including Edge WebView2) aggressively allocate working sets and retain committed memory long after pages finish loading. Aether implements a two-tier compaction engine:

1. **BFS Descendant Process Discovery (`get_all_aether_pids`):**
   - Traverses the process tree starting from the parent `tauri-app` PID.
   - Discovers all child `msedgewebview2.exe` renderer, GPU, crashpad, and utility processes even when spawned across COM boundaries by matching arguments referencing the Aether user data directory.
2. **Native Win32 Compaction (`trim_process_by_pid` / `trim_process_memory`):**
   - Calls `OpenProcess(PROCESS_QUERY_INFORMATION | PROCESS_SET_QUOTA, 0, pid)` followed by `K32EmptyWorkingSet(handle)`.
   - Strips unreferenced pages from physical RAM without terminating or pausing the process.
3. **Background Compactor Thread:**
   - A dedicated OS thread triggers an automated working set sweep every 3 seconds, keeping total physical memory consistently under ~100 MB across all active tabs.

### 3.2 Virtualized Tab Pool & Audio Sentry ([`tab_pool.rs`](file:///C:/SIDEPROJECTS/aether-browser/src-tauri/src/tab_pool.rs) & [`lib.rs`](file:///C:/SIDEPROJECTS/aether-browser/src-tauri/src/lib.rs))
- **Zero-Footprint Inactive Tabs:**
  Unlike conventional browsers that maintain active renderer processes for every open tab, Aether closes the native `WebView` instance for inactive tabs that are not playing audio. Tab state, URL, scroll position, and title remain cached in memory and persisted in SQLite.
- **Audio Sentry Background Preservation:**
  - Injected JavaScript dynamically monitors all `<audio>` and `<video>` elements via `HTMLMediaElement` event listeners (`play`, `pause`, `ended`, `emptied`).
  - Dispatches `report_audio_status` to Rust.
  - If a tab is playing audio and the user switches away, the webview is **not destroyed**. Instead, it is hidden (`wv.hide()`) and its working set is trimmed to ~25–35 MB, ensuring uninterrupted audio playback with minimal resource usage.
- **DirectX Swapchain Flicker Prevention:**
  - In [`sync_webviews`](file:///C:/SIDEPROJECTS/aether-browser/src-tauri/src/lib.rs#L890-L935), webview boundaries are configured upon creation or window resize. Tab switching strictly executes `show()` / `hide()` and avoids redundant `set_bounds` calls, preventing DirectX swapchain buffer reallocations and tab-switch flicker.

### 3.3 Reference-Counted Overlay System ([`api.ts`](file:///C:/SIDEPROJECTS/aether-browser/src/lib/api.ts))
Because WebView2 child windows are native Win32 controls, any HTML elements rendered within Tauri with lower Z-order or overlapping bounds are occluded. When modals or dropdowns open:
- Instead of individual components haphazardly toggling `setWebviewVisible(true/false)`, all overlays call `pushOverlay()` on open and `popOverlay()` on close.
- An internal reference counter `overlayDepth` tracks active dialogs:
  ```typescript
  let overlayDepth = 0;
  export async function pushOverlay(): Promise<void> {
    overlayDepth++;
    if (overlayDepth === 1) await setWebviewVisible(false);
  }
  export async function popOverlay(): Promise<void> {
    overlayDepth = Math.max(0, overlayDepth - 1);
    if (overlayDepth === 0) await setWebviewVisible(true);
  }
  ```
- **Integrated Call-sites:**
  - [`Omnibox.svelte`](file:///C:/SIDEPROJECTS/aether-browser/src/components/Omnibox.svelte) (History search suggestions & memory info popover)
  - [`ShieldPill.svelte`](file:///C:/SIDEPROJECTS/aether-browser/src/components/ShieldPill.svelte) (Shield protection flyout)
  - [`DownloadPill.svelte`](file:///C:/SIDEPROJECTS/aether-browser/src/components/DownloadPill.svelte) (Downloads list flyout)
  - [`BookmarksBar.svelte`](file:///C:/SIDEPROJECTS/aether-browser/src/components/BookmarksBar.svelte) (Folder dropdown menus)
  - [`+page.svelte`](file:///C:/SIDEPROJECTS/aether-browser/src/routes/+page.svelte) (Command Palette & Account Manager modals)

### 3.4 In-Page Navigation & Title Synchronization ([`lib.rs`](file:///C:/SIDEPROJECTS/aether-browser/src-tauri/src/lib.rs))
- **The "gogoduck" Issue Resolution:**
  When a user searches or clicks internal search results (e.g., DuckDuckGo -> Gmail), navigations occurring inside the WebView2 DOM do not trigger Tauri's URL bar update by default.
- **The Solution:**
  An initialization script (`syncNav()`) is injected into every webview upon creation:
  - Hooks `DOMContentLoaded`, `load`, `popstate`, `hashchange`, and a `MutationObserver` on `document.querySelector('title')`.
  - Invokes `report_tab_nav(tabId, url, title)` back to Rust.
  - Rust updates the tab pool, writes the visit to SQLite history, and emits `tabs-updated` to Svelte. The Omnibox and tab title stay 100% in sync with the live DOM URL.

### 3.5 Native Network Shield ([`shield.rs`](file:///C:/SIDEPROJECTS/aether-browser/src-tauri/src/shield.rs))
- **Engine:** Evaluates URLs against embedded EasyList and EasyPrivacy regular expressions.
- **Layer 1 (Rust Navigation Guard):** Blocks navigation requests matching ad networks, tracking telemetry, and malicious domains via `WebviewBuilder::on_navigation`.
- **Layer 2 (Injected Fetch/XHR Guard):** Wraps `window.fetch` and `XMLHttpRequest.prototype.open` in JavaScript to intercept subresource ad requests before network dispatch.
- **Layer 3 (Cosmetic Injection):** Injects dynamic CSS rules (`display: none !important`) targeting known ad containers, sponsored result slots, and tracking pixels.

### 3.6 Apple Glass Download Manager ([`downloads.rs`](file:///C:/SIDEPROJECTS/aether-browser/src-tauri/src/downloads.rs))
- **Engine:** Uses `reqwest` with chunked byte streaming (`tokio::io::AsyncWriteExt`).
- **Telemetry:** Measures instantaneous download speed (rolling window) and calculates remaining time (ETA).
- **UI:** A circular SVG progress ring in the toolbar updates its `stroke-dashoffset` in real-time. Clicking reveals the flyout with file info, speed, open-file action, and reveal-in-explorer (`explorer.exe /select, <path>`).

### 3.7 Browser Data Importer ([`importer.rs`](file:///C:/SIDEPROJECTS/aether-browser/src-tauri/src/importer.rs))
- Discovers installed installations of Chrome, Edge, and Brave in `%LOCALAPPDATA%`.
- Reads SQLite `History` using read-only WAL flags to bypass database locking when the source browser is active.
- Parses JSON `Bookmarks`, cleans up nested path prefixes (e.g. stripping `Bookmarks Bar/Bookmarks Bar/`), and imports them into Aether's database.
- Detects synced Google accounts from Chromium `Preferences` and `Web Data`.

### 3.8 Database Schema ([`database.rs`](file:///C:/SIDEPROJECTS/aether-browser/src-tauri/src/database.rs))
Embedded SQLite database stored at `src-tauri/aether_browser.db`:
- **PRAGMAs:** `journal_mode = WAL`, `synchronous = NORMAL`, `cache_size = -2000` (caps cache to 2 MB), `temp_store = MEMORY`.
- **Tables:**
  - `history` (`id`, `url`, `title`, `visited_at`)
  - `bookmarks` (`id`, `folder`, `url`, `title`, `favicon`, `created_at`)
  - `session` (`key`, `value`, `updated_at`)
  - `accounts` (`id`, `browser_source`, `email`, `display_name`, `avatar_url`, `last_synced`)
  - `recently_closed_tabs` (`id`, `url`, `title`, `closed_at`)
  - `domain_zoom` (`domain`, `zoom_factor`, `updated_at`)
- **Indexes:** Indexed on `history(url)`, `history(visited_at DESC)`, `bookmarks(url)`, and `recently_closed_tabs(id DESC)`.

---

## 4. Tauri IPC Command Reference

All commands are defined in [`src-tauri/src/lib.rs`](file:///C:/SIDEPROJECTS/aether-browser/src-tauri/src/lib.rs) and registered in `tauri::generate_handler!`:

| IPC Command | Arguments | Return Type | Description |
| :--- | :--- | :--- | :--- |
| `get_tabs` | None | `Vec<TabItem>` | Returns all tabs in pool with order and state |
| `create_tab` | `initial_url: String` | `TabItem` | Creates a new tab, evicts LRU if needed, emits update |
| `open_link_in_new_tab`| `url: String` | `TabItem` | Spawns a background tab for links opened externally |
| `switch_tab` | `tab_id: String` | `TabItem` | Switches active tab, mounts/unhides webview, trims memory |
| `close_tab` | `tab_id: String` | `Vec<TabItem>` | Closes tab, destroys webview, records to recently closed stack |
| `navigate_tab` | `tab_id: String, url: String` | `TabItem` | Navigates active webview to target URL and restores domain zoom |
| `report_tab_nav` | `tab_id: String, url: String, title: String, can_go_back?: bool, can_go_forward?: bool` | `()` | Syncs URL/title and history bounds from in-page navigation (syncNav) |
| `go_back_tab` | `tab_id: String` | `()` | Navigates webview backward via native JavaScript history |
| `go_forward_tab` | `tab_id: String` | `()` | Navigates webview forward via native JavaScript history |
| `reopen_closed_tab` | None | `Option<TabItem>` | Restores the most recently closed tab from SQLite WAL stack |
| `get_recently_closed_tabs`| None | `Vec<ClosedTabItem>` | Retrieves up to 25 recently closed tabs for Command Palette |
| `reorder_tabs` | `tab_ids: Vec<String>` | `()` | Updates tab order in memory and session state from drag-and-drop |
| `set_tab_zoom` | `tab_id: String, zoom_factor: f64` | `()` | Adjusts webview zoom factor and persists domain zoom preference |
| `get_tab_zoom` | `tab_id: String` | `f64` | Retrieves current zoom factor for target tab |
| `report_audio_status` | `tab_id: String, is_playing: bool` | `()` | Updates audio sentry state for background audio retention |
| `toggle_tab_playback` | `tab_id: String` | `()` | Toggles play/pause on HTML media elements in tab |
| `set_top_offset` | `offset: u32` | `()` | Repositions top margin of active webview below chrome header |
| `set_webview_visible`| `visible: bool` | `()` | Direct HWND show/hide toggle for native webviews |
| `minimize_window` | None | `()` | Minimizes main Tauri application window |
| `toggle_maximize_window`| None | `()` | Toggles maximize / restore state |
| `toggle_fullscreen` | None | `()` | Toggles native fullscreen |
| `close_window` | None | `()` | Triggers clean shutdown sequence |
| `toggle_pin_tab` | `tab_id: String` | `TabItem` | Toggles pinned state of a tab |
| `toggle_mute_tab` | `tab_id: String` | `TabItem` | Mutes or unmutes audio in target tab |
| `hibernate_tab_manual` | `tab_id: String` | `TabItem` | Forcibly hibernates and unloads an inactive tab |
| `get_memory_stats` | None | `MemoryStatsResponse` | Samples working set of all processes via sysinfo |
| `purge_all_inactive_tabs`| None | `PurgeResult` | Destroys all non-active, non-audio webview instances |
| `search_history` | `query: String, limit: Option<usize>`| `Vec<HistoryItem>` | Autocomplete queries for Omnibox suggestions |
| `get_bookmarks` | None | `Vec<BookmarkItem>` | Fetches all stored bookmarks |
| `add_bookmark` | `url: String, title: String, folder: Option<String>`| `BookmarkItem` | Persists a new bookmark with favicon |
| `delete_bookmark` | `id: i64` | `()` | Removes bookmark by ID |
| `clear_history` | None | `()` | Truncates history table in SQLite |
| `save_session_state` | `active_tab_id: String` | `()` | Serializes open tabs to SQLite session store |
| `close_app` | None | `()` | Gracefully exits application |
| `get_shield_status` | None | `ShieldStatus` | Retrieves global shield enabled state & blocked totals |
| `toggle_shield` | `enabled: bool` | `ShieldStatus` | Enables/disables network filtering engine |
| `report_shield_blocked`| `tab_id: String, blocked_count: u32`| `()` | Increments blocked count for current tab |
| `get_tab_shield_stats` | `tab_id: String` | `TabShieldStats` | Retrieves blocked tracker stats for specific tab |
| `get_downloads` | None | `Vec<DownloadItem>` | Retrieves active and historical downloads |
| `start_download` | `url: String, filename: Option<String>` | `DownloadItem` | Initiates background chunked download |
| `cancel_download` | `id: String` | `()` | Cancels active download task |
| `reveal_download` | `file_path: String` | `()` | Opens Windows Explorer with file selected |
| `open_download` | `file_path: String` | `()` | Executes or opens downloaded file with default OS handler |
| `clear_completed_downloads`| None | `()` | Clears completed downloads list |
| `detect_installed_browsers`| None | `Vec<DetectedBrowser>` | Detects Chrome, Edge, Brave profiles in AppData |
| `import_browser_data` | `browser_id: String, import_bookmarks: bool, import_history: bool` | `ImportResult` | Imports bookmarks/history from chosen browser |
| `get_imported_accounts`| None | `Vec<AccountItem>` | Returns synced Google/Brave accounts |

---

## 5. Keyboard Shortcuts & User Controls

| Keybinding | Scope | Action |
| :--- | :--- | :--- |
| **`Ctrl + K`** | Global | Toggle Spotlight / Command Palette |
| **`Ctrl + T`** | Global | Create a new blank tab |
| **`Ctrl + W`** | Global | Close the current active tab |
| **`Ctrl + Shift + T`** | Global | Reopen the most recently closed tab (LIFO stack) |
| **`Alt + ArrowLeft`** | In-Page / Webview | Navigate backward in page history (Mouse 4) |
| **`Alt + ArrowRight`** | In-Page / Webview | Navigate forward in page history (Mouse 5) |
| **`Ctrl + Plus` / `Ctrl + =`** | In-Page / Webview | Zoom in (+10%) |
| **`Ctrl + -`** | In-Page / Webview | Zoom out (-10%) |
| **`Ctrl + 0`** | In-Page / Webview | Reset zoom to 100% |
| **`Ctrl + WheelUp / WheelDown`** | In-Page / Webview | Smooth page zooming |
| **`Ctrl + Shift + PageUp`** | Tab Bar | Move active tab to the left |
| **`Ctrl + Shift + PageDown`** | Tab Bar | Move active tab to the right |
| **`Ctrl + Tab`** | Global | Cycle to the next tab |
| **`Ctrl + Shift + Tab`** | Global | Cycle to the previous tab |
| **`Ctrl + 1` .. `Ctrl + 8`** | Global | Jump directly to tab index 1 through 8 |
| **`Ctrl + 9`** | Global | Jump directly to the last tab |
| **`Ctrl + R` / `F5`** | Global | Reload active page |
| **`F11`** | Global | Toggle borderless fullscreen |
| **`Esc`** | Global | Close active overlay, popup, or Command Palette |

---

## 6. Build, Verification & Runbook

Commands must be executed in Windows PowerShell:

### 6.1 Clean Rebuild Sequence
```powershell
# 1. Terminate any running instances of Aether Browser
Get-Process -Name tauri-app -ErrorAction SilentlyContinue | Stop-Process -Force

# 2. Build the SvelteKit frontend bundle
npm run build

# 3. Compile the optimized release binary in Rust
cd src-tauri
cargo build --release

# 4. Verify binary creation and timestamp
Get-Item target\release\tauri-app.exe | Select-Object Name, Length, LastWriteTime
```

### 6.2 Running the Application
```powershell
# From src-tauri:
Start-Process "target\release\tauri-app.exe"

# Or from project root:
Start-Process "src-tauri\target\release\tauri-app.exe"
```

### 6.3 Diagnostic Logs
- **Tauri Log Output:** `src-tauri/aether_debug.log`
- **Console Inspector:** Open DevTools on the frontend (`Ctrl + Shift + I` in dev mode, or inspect via Edge DevTools protocol).

---

## 7. Known Constraints & Invariants for Future Contributors

1. **Never Call `setWebviewVisible` Directly in Components:**
   Always import and use `pushOverlay()` and `popOverlay()` from `src/lib/api.ts`. Direct calls break the depth counter and lead to popups being hidden behind WebView2.
2. **Never Re-introduce Redundant `set_bounds` in Tab Switching:**
   Calling `wv.set_bounds` on an already-sized webview triggers an internal Win32 HWND re-layout and DirectX swapchain reallocation, which causes tab switching to flicker. Use `show()` and `hide()`.
3. **No Decorative UI "Slop":**
   Maintain the clean, distraction-free obsidian aesthetic. Do not add colored gradient border highlights, multi-color blur backdrops, or non-functional marketing widgets.
4. **Preserve Audio Sentry Handlers:**
   The `report_audio_status` hook in `lib.rs` is critical for seamless YouTube, Spotify, and podcast playback when tabs are backgrounded. Do not forcibly terminate webviews with `is_playing_audio == true`.
5. **SQLite Concurrency Invariant:**
   The database operates in WAL mode (`PRAGMA journal_mode = WAL; PRAGMA synchronous = NORMAL;`). When interacting with SQLite, use `BrowserDb` methods or scoped locks to avoid contention.
