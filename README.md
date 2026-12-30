<div align="center">

<img src="src-tauri/icons/128x128@2x.png" alt="Aether Browser" width="96" />

<h1>Aether Browser</h1>

<p><strong>A ~100 MB physical-RAM desktop web browser engineered in Rust, Tauri v2, Svelte 5, and SQLite.</strong></p>

<p>
  <a href="#memory-compaction-architecture">Memory Engine</a>
  &nbsp;&middot;&nbsp;
  <a href="#rust-subsystems--svelte-5-chrome">Subsystems</a>
  &nbsp;&middot;&nbsp;
  <a href="#keyboard-shortcuts">Shortcuts</a>
  &nbsp;&middot;&nbsp;
  <a href="#build--run">Build &amp; Run</a>
</p>

</div>

---

Modern Chromium-derived browsers routinely consume 1.5–4 GB of RAM with a dozen tabs open. **Aether Browser** pairs a native **Rust / Tauri v2** backend and **Microsoft Edge WebView2** with aggressive Win32 working-set compaction, virtualized tab destruction, a headless background audio sentry, and a liquid-glass **Svelte 5** interface.

## Memory Compaction Architecture

```mermaid
flowchart TB
  Root["Aether Root Process (Rust / Tauri v2)"] --> Pool["tab_pool.rs<br/>Tab Lifecycle Manager"]
  Pool -->|Active Tab| Active["Live WebView2 Surface<br/>Full GPU Rasterization"]
  Pool -->|Inactive · Playing Audio| Audio["Dynamic Audio Sentry<br/>wv.hide() + Compact (~25–35 MB)"]
  Pool -->|Inactive · Silent| Cold["Destroyed WebView2 (0.0 MB RAM)<br/>URL & Session Persisted in SQLite WAL"]

  Root --> Sampler["memory_sampler.rs<br/>BFS Descendant PID Crawler"]
  Sampler --> Sweep["Win32 K32EmptyWorkingSet<br/>Trims Manager, GPU, Utility & Renderer PIDs"]
```

- **Zero-Footprint Inactive Tabs:** Silent background tabs close their underlying WebView2 process completely (`0.0 MB` RAM), restoring seamlessly from bundled `rusqlite` SQLite storage when re-selected.
- **Dynamic Audio Sentry:** Background tabs playing `<audio>` or `<video>` remain alive without GPU compositing (`wv.hide()`), shrinking to `~25–35 MB` until playback ends.
- **BFS Descendant Sweeps:** Walks the full process tree from the Tauri host through child WebView2 renderer, utility, and GPU processes to invoke `K32EmptyWorkingSet` on schedule and on tab transitions, holding total physical RAM near **~100 MB**.

## Rust Subsystems & Svelte 5 Chrome

| Rust Module (`src-tauri/src/`) | Paired UI (`src/components/`) | Responsibility |
| :--- | :--- | :--- |
| `tab_pool.rs` | `TabBar.svelte`, `MediaController.svelte` | Tab virtualization, WebView2 pooling, and headless audio sentry |
| `memory_sampler.rs` | `Omnibox.svelte` | BFS process-tree RAM telemetry and working-set compaction |
| `shield.rs` | `ShieldPill.svelte` | Native EasyList/EasyPrivacy navigation blocking (`on_navigation`), client `fetch`/`XHR` guard, cosmetic CSS injection, and live blocked-tracker flyout |
| `downloads.rs` | `DownloadPill.svelte` | Async `reqwest` chunked streaming downloader with rolling speed/ETA, circular SVG progress ring, and Explorer reveal (`explorer.exe /select`) |
| `database.rs` & `importer.rs` | `BookmarksBar.svelte`, `AccountManagerModal.svelte` | Bundled SQLite persistence for tabs, history, bookmarks, profiles, and browser imports |
| `lib.rs` & `main.rs` | `CommandPalette.svelte`, `LandingPage.svelte`, `haptics.ts` | Frameless Obsidian glass chrome, `Ctrl+K` Spotlight palette, and Web Audio micro-haptics (`tap`, `click`, `pop`, `snap`) |

## Keyboard Shortcuts

| Shortcut | Action |
| :--- | :--- |
| `Ctrl + K` | Toggle Spotlight Glass Command Palette |
| `Ctrl + T` / `Ctrl + W` | Open new tab / Close active tab |
| `Ctrl + Tab` / `Ctrl + Shift + Tab` | Cycle forward / backward through tabs |
| `Ctrl + 1` – `Ctrl + 8` | Jump directly to tab 1–8 |
| `Ctrl + 9` | Jump to last tab |
| `Ctrl + R` / `F5` | Reload current page |

## Build & Run

### Prerequisites
- **Windows 10/11** with WebView2 Runtime
- **Rust** toolchain (`cargo` / `rustc`) and **Node.js 20+**

### Development

```bash
git clone https://github.com/kurtstanleydev/aether-browser.git
cd aether-browser
npm install
npm run tauri dev
```

### Release Binary

```powershell
npm run build
cd src-tauri
cargo build --release
.\target\release\tauri-app.exe
```

For deeper notes on the Win32 working-set sweeper and WebView2 lifecycle, read [`ARCHITECTURE.md`](ARCHITECTURE.md).
