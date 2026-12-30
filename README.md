<div align="center">

<img src="src-tauri/icons/128x128@2x.png" alt="Aether Browser" width="96" />

<h1>Aether Browser</h1>

<p><em>Where did your browser's 3 GB of RAM go? Aether takes it back — a ~100 MB desktop browser in Rust, Tauri v2, Svelte 5, and SQLite.</em></p>

<p>
  <a href="#the-three-lives-of-a-tab">Tab Lifecycle</a>
  &nbsp;&middot;&nbsp;
  <a href="#rust-core--svelte-5-chrome">Subsystems</a>
  &nbsp;&middot;&nbsp;
  <a href="#keyboard-shortcuts">Shortcuts</a>
  &nbsp;&middot;&nbsp;
  <a href="#build--run">Build &amp; Run</a>
</p>

</div>

```text
  TYPICAL MULTI-TAB BROWSER   [████████████████████████████████████]  ~2,400 MB RAM
  AETHER BROWSER (COMPACTED)  [██░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░]    ~100 MB RAM
```

---

Every modern browser treats 15 open tabs like 15 permanently awake virtual machines. **Aether Browser** pairs a native **Rust / Tauri v2** core and **Microsoft Edge WebView2** with recursive Win32 working-set compaction, ruthless tab virtualization, a headless audio sentry, a native Rust ad/tracker shield, and a liquid-glass **Svelte 5** interface.

## The Three Lives of a Tab

1. **Awake (Active Tab)** — Full hardware-accelerated WebView2 surface with Obsidian liquid-glass chrome and subtle Web Audio micro-haptics (`tap`, `click`, `pop`, `snap`).
2. **Whispering (Dynamic Audio Sentry)** — Switch away from a YouTube mix or podcast and Aether keeps the audio alive, halts GPU rasterization (`wv.hide()`), and compacts its working set down to **~25–35 MB**. The moment playback stops, its memory is reclaimed.
3. **Asleep (Cold SQLite Tab)** — Silent inactive tabs destroy their WebView2 instance completely (**0.0 MB RAM**), persisting URL, title, and session state in bundled `rusqlite` SQLite WAL until you click back.

```mermaid
flowchart TB
  Host["Aether Host (Rust / Tauri v2)"] --> Pool["tab_pool.rs"]
  Pool -->|Active| Live["Live WebView2 Surface"]
  Pool -->|Hidden + Playing Audio| Sentry["Audio Sentry · wv.hide() (~25–35 MB)"]
  Pool -->|Hidden + Silent| Cold["Destroyed WebView2 (0.0 MB) · Saved in SQLite"]

  Host --> BFS["memory_sampler.rs · BFS Descendant PID Crawler"]
  BFS --> Trim["Win32 K32EmptyWorkingSet Sweep<br/>Trims Manager, GPU, Utility & Renderer PIDs"]
```

## Rust Core & Svelte 5 Chrome

| Rust Subsystem (`src-tauri/src/`) | Svelte 5 Surface (`src/components/`) | What It Powers |
| :--- | :--- | :--- |
| `tab_pool.rs` | `TabBar.svelte`, `MediaController.svelte` | Virtualized tab lifecycle and headless background audio sentry |
| `memory_sampler.rs` | `Omnibox.svelte` | BFS process-tree RAM telemetry and Win32 working-set sweeps |
| `shield.rs` | `ShieldPill.svelte` | EasyList/EasyPrivacy `on_navigation` blocking, injected `fetch`/`XHR` guard, cosmetic ad-slot hiding, and live tracker counter flyout |
| `downloads.rs` | `DownloadPill.svelte` | Async `reqwest` chunked downloader with live speed/ETA, circular SVG progress ring, and Explorer reveal (`explorer.exe /select`) |
| `database.rs` & `importer.rs` | `BookmarksBar.svelte`, `AccountManagerModal.svelte` | Bundled SQLite storage for sessions, history, bookmarks, profiles, and imports |
| `lib.rs` & `main.rs` | `CommandPalette.svelte`, `LandingPage.svelte`, `haptics.ts` | Frameless glass windowing, `Ctrl+K` Spotlight command palette, and synthesized haptic feedback |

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

Requires **Windows 10/11** (WebView2), **Rust**, and **Node.js 20+**.

```bash
git clone https://github.com/kurtstanleydev/aether-browser.git
cd aether-browser
npm install
npm run tauri dev
```

Build the optimized release executable (`lto = "thin"`, `opt-level = 3`):

```powershell
npm run build
cd src-tauri
cargo build --release
.\target\release\tauri-app.exe
```

Deep dive on the Win32 working-set sweeper and WebView2 lifecycle: [`ARCHITECTURE.md`](ARCHITECTURE.md).
