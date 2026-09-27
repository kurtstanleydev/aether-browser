<script lang="ts">
  import { onMount } from 'svelte';
  import type { TabItem, MemoryStatsResponse, BookmarkItem } from '../types';
  import { 
    getTabs, 
    createTab, 
    switchTab, 
    closeTab, 
    navigateTab, 
    togglePin, 
    toggleMute, 
    hibernateManual, 
    getMemoryStats,
    getBookmarks,
    addBookmark,
    deleteBookmark,
    purgeAllInactiveTabs,
    clearHistory,
    saveSessionState,
    setTopOffset,
    toggleFullscreen,
    pushOverlay,
    popOverlay,
    goBackTab,
    goForwardTab,
    reopenClosedTab,
    reorderTabs,
    setTabZoom,
    getTabZoom
  } from '../lib/api';

  import TabBar from '../components/TabBar.svelte';
  import Omnibox from '../components/Omnibox.svelte';
  import BookmarksBar from '../components/BookmarksBar.svelte';
  import LandingPage from '../components/LandingPage.svelte';
  import CommandPalette from '../components/CommandPalette.svelte';
  import AccountManagerModal from '../components/AccountManagerModal.svelte';
  import { Moon, RefreshCw } from 'lucide-svelte';

  let tabs = $state<TabItem[]>([]);
  let activeTabId = $state<string>('');
  let bookmarks = $state<BookmarkItem[]>([]);
  let isSpotlightOpen = $state(false);
  let isAccountManagerOpen = $state(false);
  let memoryStats = $state<MemoryStatsResponse>({
    app_memory_mb: 85.0,
    total_system_memory_mb: 16384,
    used_system_memory_mb: 7200,
    memory_saved_mb: 0,
  });

  let isTauriEnv = $state(false);
  let isLoading = $state(false);
  let headerRef = $state<HTMLElement | null>(null);

  let activeTab = $derived(tabs.find(t => t.id === activeTabId) || tabs[0]);
  let isBookmarked = $derived(
    Boolean(activeTab && bookmarks.some(b => b.url === activeTab.url))
  );

  let lastTopOffset = 112;

  let prevSpotlight = false;
  let prevAccount = false;

  $effect(() => {
    if (isSpotlightOpen !== prevSpotlight) {
      if (isSpotlightOpen) pushOverlay();
      else popOverlay();
      prevSpotlight = isSpotlightOpen;
    }
  });

  $effect(() => {
    if (isAccountManagerOpen !== prevAccount) {
      if (isAccountManagerOpen) pushOverlay();
      else popOverlay();
      prevAccount = isAccountManagerOpen;
    }
  });
  function syncTopOffset() {
    if (headerRef) {
      const rect = headerRef.getBoundingClientRect();
      const h = Math.round(rect.height);
      if (Math.abs(h - lastTopOffset) >= 1) {
        lastTopOffset = h;
        setTopOffset(h);
      }
    }
  }

  async function loadData() {
    try {
      const { isTauri } = await import('@tauri-apps/api/core');
      isTauriEnv = isTauri();
    } catch {
      isTauriEnv = false;
    }

    tabs = await getTabs();
    if (tabs.length === 0) {
      await handleCreateTab('aether://newtab');
      return;
    }
    const active = tabs.find(t => t.is_active) || tabs[0];
    if (active) {
      activeTabId = active.id;
    }
    bookmarks = await getBookmarks();
    memoryStats = await getMemoryStats();
    syncTopOffset();
  }

  onMount(() => {
    loadData();

    // Listen for tabs-updated events from Rust (e.g. link opened from Messenger or external app)
    let unlistenTabs: (() => void) | null = null;
    import('@tauri-apps/api/event').then(({ listen }) => {
      listen('tabs-updated', async () => {
        await loadData();
      }).then(fn => { unlistenTabs = fn; });
    });

    // Resize observer to sync header height with native webview top offset
    let observer: ResizeObserver | null = null;
    if (headerRef && typeof ResizeObserver !== 'undefined') {
      observer = new ResizeObserver(() => {
        syncTopOffset();
      });
      observer.observe(headerRef);
    }

    // Poll memory stats every 3 seconds
    const interval = setInterval(async () => {
      memoryStats = await getMemoryStats();
    }, 3000);

    // Auto-save session state every 20 seconds
    const sessionInterval = setInterval(() => {
      saveSessionState();
    }, 20000);

    return () => {
      if (unlistenTabs) unlistenTabs();
      if (observer) observer.disconnect();
      clearInterval(interval);
      clearInterval(sessionInterval);
    };
  });

  async function handleSelectTab(id: string) {
    if (activeTabId === id) return;
    activeTabId = id;
    // Optimistic instant UI update
    tabs = tabs.map(t => ({ ...t, is_active: t.id === id }));
    switchTab(id);
  }

  async function handleCloseTab(id: string) {
    const nextId = await closeTab(id);
    if (nextId) activeTabId = nextId;
    await loadData();
    await saveSessionState();
  }

  async function handleCreateTab(url: string = 'aether://newtab') {
    isLoading = true;
    try {
      const newTab = await createTab(url);
      activeTabId = newTab.id;
      await loadData();
      await saveSessionState();
    } finally {
      setTimeout(() => { isLoading = false; }, 800);
    }
  }

  async function handleNavigate(url: string) {
    if (!activeTab) return;
    isLoading = true;
    try {
      const title = url.replace(/^https?:\/\//, '').replace(/\/.*$/, '');
      await navigateTab(activeTab.id, url, title);
      await loadData();
      await saveSessionState();
    } finally {
      setTimeout(() => { isLoading = false; }, 1200);
    }
  }

  async function handleTogglePin(id: string) {
    await togglePin(id);
    await loadData();
  }

  async function handleToggleMute(id: string) {
    await toggleMute(id);
    await loadData();
  }

  async function handleHibernate(id: string) {
    await hibernateManual(id);
    await loadData();
    await saveSessionState();
  }

  async function handleAddBookmark() {
    if (!activeTab) return;
    await addBookmark(activeTab.url, activeTab.title || activeTab.url);
    bookmarks = await getBookmarks();
    syncTopOffset();
  }

  async function handleDeleteBookmark(id: number) {
    await deleteBookmark(id);
    bookmarks = await getBookmarks();
    syncTopOffset();
  }

  async function handlePurgeMemory() {
    await purgeAllInactiveTabs();
    await loadData();
  }

  async function handleClearHistory() {
    await clearHistory();
    await loadData();
  }

  async function handleGoBack() {
    if (activeTabId) {
      await goBackTab(activeTabId);
    }
  }

  async function handleGoForward() {
    if (activeTabId) {
      await goForwardTab(activeTabId);
    }
  }

  async function handleReopenClosedTab() {
    const restored = await reopenClosedTab();
    if (restored) {
      activeTabId = restored.id;
      await loadData();
      await saveSessionState();
    }
  }

  async function handleReorderTabs(tabIds: string[]) {
    tabs = tabIds.map(id => tabs.find(t => t.id === id)!).filter(Boolean);
    await reorderTabs(tabIds);
    await saveSessionState();
  }

  async function handleSetZoom(factor: number) {
    if (!activeTabId) return;
    const clamped = Math.min(3.0, Math.max(0.3, Math.round(factor * 100) / 100));
    await setTabZoom(activeTabId, clamped);
    await loadData();
  }

  async function handleResetZoom() {
    if (activeTabId) {
      await setTabZoom(activeTabId, 1.0);
      await loadData();
    }
  }

  function handleKeyShortcuts(e: KeyboardEvent) {
    // Ctrl+Shift+T: Reopen Closed Tab
    if ((e.ctrlKey || e.metaKey) && e.shiftKey && e.key.toLowerCase() === 't') {
      e.preventDefault();
      handleReopenClosedTab();
      return;
    }

    // Alt + LeftArrow: Go Back
    if (e.altKey && e.key === 'ArrowLeft') {
      e.preventDefault();
      handleGoBack();
      return;
    }

    // Alt + RightArrow: Go Forward
    if (e.altKey && e.key === 'ArrowRight') {
      e.preventDefault();
      handleGoForward();
      return;
    }

    // Ctrl + Plus / Ctrl + =: Zoom In (+10%)
    if ((e.ctrlKey || e.metaKey) && (e.key === '=' || e.key === '+')) {
      e.preventDefault();
      const cur = activeTab?.zoom_factor ?? 1.0;
      handleSetZoom(cur + 0.1);
      return;
    }

    // Ctrl + -: Zoom Out (-10%)
    if ((e.ctrlKey || e.metaKey) && e.key === '-') {
      e.preventDefault();
      const cur = activeTab?.zoom_factor ?? 1.0;
      handleSetZoom(cur - 0.1);
      return;
    }

    // Ctrl + 0: Reset Zoom (100%)
    if ((e.ctrlKey || e.metaKey) && e.key === '0') {
      e.preventDefault();
      handleResetZoom();
      return;
    }

    // Ctrl + Shift + PageUp: Move tab left
    if ((e.ctrlKey || e.metaKey) && e.shiftKey && e.key === 'PageUp') {
      e.preventDefault();
      const idx = tabs.findIndex(t => t.id === activeTabId);
      if (idx > 0) {
        const updated = [...tabs];
        const [moved] = updated.splice(idx, 1);
        updated.splice(idx - 1, 0, moved);
        handleReorderTabs(updated.map(t => t.id));
      }
      return;
    }

    // Ctrl + Shift + PageDown: Move tab right
    if ((e.ctrlKey || e.metaKey) && e.shiftKey && e.key === 'PageDown') {
      e.preventDefault();
      const idx = tabs.findIndex(t => t.id === activeTabId);
      if (idx !== -1 && idx < tabs.length - 1) {
        const updated = [...tabs];
        const [moved] = updated.splice(idx, 1);
        updated.splice(idx + 1, 0, moved);
        handleReorderTabs(updated.map(t => t.id));
      }
      return;
    }

    // Ctrl+K / Cmd+K: Spotlight Command Palette
    if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === 'k') {
      e.preventDefault();
      isSpotlightOpen = !isSpotlightOpen;
      return;
    }

    // Ctrl+T: New Tab
    if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === 't') {
      e.preventDefault();
      handleCreateTab();
      return;
    }

    // Ctrl+W: Close Current Tab
    if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === 'w' && activeTabId) {
      e.preventDefault();
      handleCloseTab(activeTabId);
      return;
    }

    // Ctrl+Tab / Ctrl+Shift+Tab: Next / Previous Tab
    if ((e.ctrlKey || e.metaKey) && e.key === 'Tab') {
      e.preventDefault();
      if (tabs.length > 1) {
        const currentIdx = tabs.findIndex(t => t.id === activeTabId);
        const nextIdx = e.shiftKey
          ? (currentIdx - 1 + tabs.length) % tabs.length
          : (currentIdx + 1) % tabs.length;
        handleSelectTab(tabs[nextIdx].id);
      }
      return;
    }

    // Ctrl+1 through Ctrl+9: Direct Tab Jump
    if ((e.ctrlKey || e.metaKey) && e.key >= '1' && e.key <= '9') {
      const idx = parseInt(e.key) - 1;
      if (idx === 8 && tabs.length > 0) {
        // Ctrl+9 jumps to last tab
        e.preventDefault();
        handleSelectTab(tabs[tabs.length - 1].id);
      } else if (idx < tabs.length) {
        e.preventDefault();
        handleSelectTab(tabs[idx].id);
      }
      return;
    }

    // Ctrl+R / F5: Reload active tab
    if (((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === 'r') || e.key === 'F5') {
      if (activeTab && activeTab.url && activeTab.url !== 'aether://newtab') {
        e.preventDefault();
        handleNavigate(activeTab.url);
      }
      return;
    }

    // F11: Toggle Fullscreen
    if (e.key === 'F11') {
      e.preventDefault();
      toggleFullscreen().then(() => syncTopOffset());
      return;
    }
  }
</script>

<svelte:window onkeydown={handleKeyShortcuts} />

<CommandPalette 
  isOpen={isSpotlightOpen}
  {tabs}
  {bookmarks}
  onClose={() => { isSpotlightOpen = false; }}
  onSelectTab={handleSelectTab}
  onCreateTab={(url) => handleCreateTab(url || 'aether://newtab')}
  onNavigate={handleNavigate}
  onPurgeMemory={handlePurgeMemory}
  onClearHistory={handleClearHistory}
  onToggleMute={handleToggleMute}
  onReopenTab={handleReopenClosedTab}
/>

<!-- Top Chrome: Native Glass Tab Bar, Omnibox, and Bookmarks -->
<header bind:this={headerRef} class="flex-shrink-0 flex flex-col z-30 shadow-md">
  <TabBar 
    {tabs}
    {activeTabId}
    onSelectTab={handleSelectTab}
    onCloseTab={handleCloseTab}
    onCreateTab={() => handleCreateTab()}
    onTogglePin={handleTogglePin}
    onToggleMute={handleToggleMute}
    onHibernateTab={handleHibernate}
    onOpenSpotlight={() => { isSpotlightOpen = true; }}
    onReorderTabs={handleReorderTabs}
  />

  {#if activeTab}
    <Omnibox 
      currentUrl={activeTab.url}
      currentTitle={activeTab.title}
      activeTabId={activeTab.id}
      {isLoading}
      {memoryStats}
      canGoBack={activeTab?.can_go_back ?? false}
      canGoForward={activeTab?.can_go_forward ?? false}
      zoomFactor={activeTab?.zoom_factor ?? 1.0}
      onGoBack={handleGoBack}
      onGoForward={handleGoForward}
      onResetZoom={handleResetZoom}
      onNavigate={handleNavigate}
      onAddBookmark={handleAddBookmark}
      onPurgeMemory={handlePurgeMemory}
      onClearHistory={handleClearHistory}
      {isBookmarked}
      onOpenAccountManager={() => { isAccountManagerOpen = true; }}
    />
  {/if}

  <BookmarksBar 
    {bookmarks}
    onNavigate={handleNavigate}
    onDeleteBookmark={handleDeleteBookmark}
  />

  {#if isLoading}
    <div class="h-[2px] w-full progress-glow"></div>
  {/if}
</header>

<!-- Main Browser Viewport Area -->
<main class="flex-1 relative bg-transparent overflow-hidden">
  {#if activeTab && activeTab.is_hibernated}
    <!-- Hibernated Tab State UI -->
    <div class="absolute inset-0 z-40 flex flex-col items-center justify-center p-6 text-center bg-zinc-950/95 backdrop-blur-md">
      <div class="w-14 h-14 rounded-2xl glass-pill flex items-center justify-center mb-4 text-indigo-400 shadow-xl shadow-indigo-950/20">
        <Moon class="w-7 h-7" />
      </div>

      <h2 class="text-lg font-medium text-zinc-100 mb-1">Tab Sleeping</h2>
      <p class="text-xs text-zinc-400 max-w-sm mb-5 leading-relaxed">
        This tab was hibernated to save physical memory. Click below to restore its full session immediately.
      </p>

      <button 
        type="button"
        class="flex items-center gap-2 px-4 py-2 rounded-lg bg-indigo-600 hover:bg-indigo-500 text-white font-medium text-xs shadow-md transition-all cursor-pointer"
        onclick={() => handleSelectTab(activeTab.id)}
      >
        <RefreshCw class="w-3.5 h-3.5" />
        <span>Wake Up Tab</span>
      </button>

      <div class="mt-6 px-3 py-1.5 rounded-full glass-pill text-[11px] font-mono text-zinc-400 max-w-md truncate">
        {activeTab.url}
      </div>
    </div>
  {:else if activeTab && (activeTab.url === 'aether://newtab' || !activeTab.url || activeTab.url === 'about:blank')}
    <!-- Apple / iOS Style Glassmorphism Start Page -->
    <LandingPage 
      onNavigate={handleNavigate} 
      {bookmarks} 
      onOpenAccountManager={() => { isAccountManagerOpen = true; }} 
    />
  {:else if !isTauriEnv && activeTab}
    <!-- In-browser preview fallback when running `npm run dev` in standard browser -->
    <div class="w-full h-full flex flex-col items-center justify-center bg-zinc-900/40 text-zinc-400 p-8 text-center">
      <p class="text-xs text-zinc-400 max-w-md mb-2">
        Preview mode: in native desktop Aether, the content area displays the live web page directly via Windows WebView2.
      </p>
      <div class="px-3 py-1 rounded glass-pill text-xs font-mono text-indigo-300">
        {activeTab.url}
      </div>
    </div>
  {/if}
</main>

<AccountManagerModal
  isOpen={isAccountManagerOpen}
  onClose={() => { isAccountManagerOpen = false; }}
  onOpenUrl={handleNavigate}
/>
