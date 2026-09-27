# Aether Browser

> **Ultra-lightweight, high-performance web browser engineered with Tauri v2, Svelte 5, SQLite, and Microsoft Edge WebView2.**  
> Features Apple/iOS liquid glassmorphism, tactile micro-haptics, virtualized tabs, background audio sentry, a recursive memory compaction engine capping physical RAM under **~100 MB**, a native Rust Network Shield (ad/tracker blocker), and an Apple Glass Download Manager with circular SVG progress rings.

---

## Key Features

1. **Process & Memory Management Architecture**
   - **BFS Descendant Compaction Engine:** Recursive process crawler (`get_all_descendant_pids`) traversing the root `tauri-app` down through WebView2 manager, GPU, utility, and renderer processes.
   - **K32EmptyWorkingSet Sweeps:** Routine and event-driven physical working set trimming maintaining physical RAM consumption around **~100 MB** total across all processes.
   - **Zero-Footprint Inactive Tabs:** Non-audio inactive tabs have their underlying WebView2 instances closed immediately (0.0 MB RAM), retaining full URL and session state in SQLite.

2. **Dynamic Audio Sentry**
   - Headless background audio retention: tabs playing `<audio>` or `<video>` are kept alive when hidden, but GPU rasterization and compositing are halted (`wv.hide()`) and working set is compacted to **~25–35 MB**.
   - Immediate RAM recovery when playback stops.

3. **Native Network Shield (Rust Ad & Tracker Blocker)**
   - Pre-dispatch network filtering using compiled EasyList/EasyPrivacy rules.
   - Blocks ad network exchanges, tracking telemetry, and malicious redirectors at the Rust level via `WebviewBuilder::on_navigation`.
   - Injected client-side guard intercepting `fetch` and `XMLHttpRequest` requests before network dispatch.
   - Injected cosmetic stylesheet hiding ad banners, sponsored containers, and video ad slots.
   - Apple Glass Shield Pill in the toolbar with live blocked tracker count, iOS-style toggle switch, and real-time telemetry flyout.

4. **Apple Glass Download Progress Pill**
   - Native asynchronous chunked streaming download engine with rolling speed calculation (bytes/sec) and ETA.
   - Circular SVG progress ring button directly in the toolbar animating stroke dashoffset based on live progress.
   - Apple Glass flyout displaying active/completed downloads, filenames, download speeds, and progress bars.
   - Click-to-reveal in Windows Explorer (`explorer.exe /select, <path>`) and click-to-open file execution.
   - Manual URL download support.

5. **Apple Glass Design System & Tactile Micro-Haptics**
   - Obsidian dark glassmorphism styling (`backdrop-filter: blur(20px)`).
   - Traffic lights window controls.
   - Web Audio synthesized micro-haptic clicks (`tap`, `click`, `pop`, `snap`).
   - Spotlight / Raycast Command Palette (`Ctrl + K`).

---

## Keyboard Shortcuts

| Hotkey | Action |
| :--- | :--- |
| **`Ctrl + K`** | Toggle Spotlight Glass Command Palette |
| **`Ctrl + T`** | Open new blank startpage tab |
| **`Ctrl + W`** | Close current active tab |
| **`Ctrl + Tab`** | Cycle forward through tabs |
| **`Ctrl + Shift + Tab`** | Cycle backward through tabs |
| **`Ctrl + 1` .. `Ctrl + 8`** | Jump directly to tab index 1–8 |
| **`Ctrl + 9`** | Jump directly to the last tab |
| **`Ctrl + R` / `F5`** | Reload current web page |

---

## Build & Run

### 1. Build Frontend Distribution
```powershell
npm run build
```

### 2. Build and Launch Release Binary
```powershell
cd src-tauri
cargo build --release
Start-Process "target\release\tauri-app.exe"
```
