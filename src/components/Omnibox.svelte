<script lang="ts">
  import { 
    ArrowLeft, 
    ArrowRight, 
    RotateCw, 
    Search, 
    Star, 
    Lock,
    ExternalLink,
    X,
    Copy,
    Check,
    Cpu,
    Trash2,
    Sparkles,
    Compass,
    User
  } from 'lucide-svelte';
  import type { HistoryItem, MemoryStatsResponse } from '../types';
  import { searchHistory, pushOverlay, popOverlay } from '../lib/api';
  import { getFaviconUrl } from '../lib/favicon';
  import { playHaptic } from '../lib/haptics';
  import ShieldPill from './ShieldPill.svelte';
  import DownloadPill from './DownloadPill.svelte';

  let { 
    currentUrl = '', 
    currentTitle = '',
    isLoading = false,
    memoryStats = null,
    onNavigate, 
    onAddBookmark,
    onPurgeMemory,
    onClearHistory,
    isBookmarked = false,
    activeTabId = '',
    onOpenAccountManager,
    canGoBack = false,
    canGoForward = false,
    zoomFactor = 1.0,
    onGoBack,
    onGoForward,
    onResetZoom
  }: {
    currentUrl: string;
    currentTitle: string;
    isLoading?: boolean;
    memoryStats?: MemoryStatsResponse | null;
    onNavigate: (url: string) => void;
    onAddBookmark: () => void;
    onPurgeMemory?: () => void;
    onClearHistory?: () => void;
    isBookmarked: boolean;
    activeTabId?: string;
    onOpenAccountManager?: () => void;
    canGoBack?: boolean;
    canGoForward?: boolean;
    zoomFactor?: number;
    onGoBack?: () => void;
    onGoForward?: () => void;
    onResetZoom?: () => void;
  } = $props();

  let inputUrl = $state('');
  let isFocused = $state(false);
  let suggestions = $state<HistoryItem[]>([]);
  let showDropdown = $state(false);
  let showPerfMenu = $state(false);
  let selectedIndex = $state(-1);
  let copied = $state(false);
  let faviconFailed = $state(false);

  let isNewTab = $derived(currentUrl === 'aether://newtab' || !currentUrl || currentUrl === 'about:blank');
  let activeFavicon = $derived(!isNewTab && !faviconFailed ? getFaviconUrl(currentUrl) : null);

  $effect(() => {
    inputUrl = isNewTab ? '' : currentUrl;
    faviconFailed = false;
  });

  let prevMenu = false;
  $effect(() => {
    const isMenuOpen = showDropdown || showPerfMenu;
    if (isMenuOpen !== prevMenu) {
      if (isMenuOpen) pushOverlay();
      else popOverlay();
      prevMenu = isMenuOpen;
    }
  });

  async function handleInput(e: Event) {
    const val = (e.target as HTMLInputElement).value;
    inputUrl = val;
    selectedIndex = -1;

    if (val.trim().length > 1 && !val.startsWith('http://') && !val.startsWith('https://')) {
      const results = await searchHistory(val);
      suggestions = results;
      showDropdown = results.length > 0;
    } else {
      suggestions = [];
      showDropdown = false;
    }
  }

  function handleKeydown(e: KeyboardEvent) {
    if (e.key === 'Enter') {
      e.preventDefault();
      handleSubmit();
      return;
    }

    if (e.key === 'ArrowDown' && suggestions.length > 0) {
      e.preventDefault();
      selectedIndex = (selectedIndex + 1) % suggestions.length;
      inputUrl = suggestions[selectedIndex].url;
    } else if (e.key === 'ArrowUp' && suggestions.length > 0) {
      e.preventDefault();
      selectedIndex = (selectedIndex - 1 + suggestions.length) % suggestions.length;
      inputUrl = suggestions[selectedIndex].url;
    } else if (e.key === 'Escape') {
      showDropdown = false;
      showPerfMenu = false;
      inputUrl = isNewTab ? '' : currentUrl;
    }
  }

  function handleSubmit(e?: SubmitEvent) {
    if (e) e.preventDefault();
    showDropdown = false;
    const query = inputUrl.trim();
    if (!query) return;

    let targetUrl = query;

    // Search bangs
    if (query.startsWith('!g ')) {
      targetUrl = `https://www.google.com/search?q=${encodeURIComponent(query.slice(3))}`;
    } else if (query.startsWith('!yt ')) {
      targetUrl = `https://www.youtube.com/results?search_query=${encodeURIComponent(query.slice(4))}`;
    } else if (query.startsWith('!w ')) {
      targetUrl = `https://en.wikipedia.org/wiki/Special:Search?search=${encodeURIComponent(query.slice(3))}`;
    } else if (query.startsWith('!gh ')) {
      targetUrl = `https://github.com/search?q=${encodeURIComponent(query.slice(4))}`;
    } else if (!query.includes('.') || query.includes(' ')) {
      targetUrl = `https://duckduckgo.com/?q=${encodeURIComponent(query)}`;
    } else if (!targetUrl.startsWith('http://') && !targetUrl.startsWith('https://')) {
      targetUrl = `https://${targetUrl}`;
    }

    playHaptic('pop');
    onNavigate(targetUrl);
  }

  function selectSuggestion(item: HistoryItem) {
    inputUrl = item.url;
    showDropdown = false;
    playHaptic('pop');
    onNavigate(item.url);
  }

  async function copyCurrentUrl() {
    if (currentUrl && !isNewTab) {
      await navigator.clipboard.writeText(currentUrl);
      playHaptic('click');
      copied = true;
      setTimeout(() => { copied = false; }, 1800);
    }
  }
</script>

<div data-tauri-drag-region class="relative flex items-center h-10 px-3 gap-2 border-b border-white/10 apple-glass">
  <!-- Navigation Controls (Apple Safari style) -->
  <div class="flex items-center gap-1">
    <button 
      type="button"
      class="liquid-spring p-1 rounded-md hover:bg-white/10 text-zinc-400 hover:text-white cursor-pointer disabled:opacity-30 disabled:pointer-events-none"
      title="Back (Alt+Left)"
      disabled={!canGoBack}
      onclick={() => { playHaptic('tap'); onGoBack?.(); }}
    >
      <ArrowLeft class="w-3.5 h-3.5" />
    </button>
    <button 
      type="button"
      class="liquid-spring p-1 rounded-md hover:bg-white/10 text-zinc-400 hover:text-white cursor-pointer disabled:opacity-30 disabled:pointer-events-none"
      title="Forward (Alt+Right)"
      disabled={!canGoForward}
      onclick={() => { playHaptic('tap'); onGoForward?.(); }}
    >
      <ArrowRight class="w-3.5 h-3.5" />
    </button>
    <button 
      type="button"
      class="liquid-spring p-1 rounded-md hover:bg-white/10 text-zinc-400 hover:text-white cursor-pointer"
      title={isLoading ? "Loading..." : "Reload"}
      onclick={() => { playHaptic('click'); onNavigate(currentUrl || 'aether://newtab'); }}
    >
      <RotateCw class="w-3.5 h-3.5 {isLoading ? 'animate-spin text-indigo-400' : ''}" />
    </button>
  </div>

  <!-- Omnibox Search & Address Capsule (Safari Floating Glass Capsule) -->
  <form class="flex-1 relative flex items-center" onsubmit={handleSubmit}>
    <button type="submit" class="hidden" tabindex="-1" aria-hidden="true"></button>
    <div 
      class="flex items-center w-full h-7 px-3 rounded-xl transition-all duration-200
        {isFocused 
          ? 'bg-white/12 border border-indigo-400/60 shadow-lg shadow-indigo-950/20 ring-1 ring-indigo-400/20' 
          : 'bg-white/[0.05] border border-white/10 hover:border-white/20'}"
    >
      <!-- Protocol / Website Favicon / Security Badge -->
      <span class="mr-2 text-zinc-400 flex-shrink-0 flex items-center gap-1.5">
        {#if isNewTab}
          <Compass class="w-3.5 h-3.5 text-indigo-400" />
        {:else if activeFavicon}
          <img 
            src={activeFavicon} 
            alt="" 
            class="w-3.5 h-3.5 rounded-xs object-contain"
            onerror={() => { faviconFailed = true; }}
          />
          {#if inputUrl.startsWith('https://')}
            <Lock class="w-2.5 h-2.5 text-emerald-400/80 -ml-0.5" />
          {/if}
        {:else if inputUrl.startsWith('https://')}
          <Lock class="w-3.5 h-3.5 text-emerald-400" />
        {:else}
          <Search class="w-3.5 h-3.5 text-zinc-400" />
        {/if}
      </span>

      <!-- Text Input -->
      <input 
        type="text" 
        bind:value={inputUrl}
        oninput={handleInput}
        onkeydown={handleKeydown}
        onfocus={() => { isFocused = true; if (suggestions.length > 0) showDropdown = true; }}
        onblur={() => { setTimeout(() => { isFocused = false; showDropdown = false; }, 200); }}
        placeholder={isNewTab ? "Search the web or type a URL..." : "Search or enter address"}
        class="w-full bg-transparent text-xs text-white placeholder-zinc-500 outline-none font-sans"
      />

      <!-- Clear Text Button -->
      {#if inputUrl && isFocused}
        <button
          type="button"
          class="liquid-spring p-0.5 text-zinc-400 hover:text-white cursor-pointer"
          title="Clear address bar"
          onmousedown={(e) => { e.preventDefault(); inputUrl = ''; }}
        >
          <X class="w-3 h-3" />
        </button>
      {/if}

      <!-- Copy URL Button (only if not on newtab) -->
      {#if !isNewTab}
        <button 
          type="button"
          class="liquid-spring ml-1 p-0.5 rounded hover:bg-white/10 text-zinc-400 hover:text-white cursor-pointer"
          title={copied ? "Copied to Clipboard" : "Copy URL"}
          onclick={copyCurrentUrl}
        >
          {#if copied}
            <Check class="w-3 h-3 text-emerald-400" />
          {:else}
            <Copy class="w-3 h-3" />
          {/if}
        </button>

        <!-- Bookmark Button -->
        <button 
          type="button"
          class="liquid-spring p-0.5 rounded hover:bg-white/10 text-zinc-400 hover:text-amber-400 cursor-pointer"
          title={isBookmarked ? "Bookmarked" : "Bookmark this page"}
          onclick={() => { playHaptic('snap'); onAddBookmark(); }}
        >
          <Star class="w-3 h-3 {isBookmarked ? 'fill-amber-400 text-amber-400' : ''}" />
        </button>

        <!-- Zoom Level Pill (Visible when zoom != 100%) -->
        {#if zoomFactor && Math.abs(zoomFactor - 1.0) > 0.01}
          <button 
            type="button"
            class="liquid-spring px-1.5 py-0.5 rounded-md bg-indigo-500/20 hover:bg-indigo-500/30 text-indigo-300 border border-indigo-400/30 text-[10px] font-mono cursor-pointer transition-all flex items-center gap-0.5 ml-1"
            title="Reset Zoom to 100% (Ctrl+0)"
            onclick={() => { playHaptic('snap'); onResetZoom?.(); }}
          >
            <span>{Math.round(zoomFactor * 100)}%</span>
          </button>
        {/if}
      {/if}
    </div>

    <!-- Dropdown Autocomplete (Apple Glass Menu) -->
    {#if showDropdown && suggestions.length > 0}
      <div class="absolute top-9 left-0 right-0 apple-glass-card rounded-xl shadow-2xl py-1 z-50 overflow-hidden">
        <div class="px-3 py-1 text-[10px] font-semibold text-zinc-400 uppercase tracking-wider border-b border-white/5">
          History Suggestions
        </div>
        {#each suggestions as item, idx}
          {@const isSelected = idx === selectedIndex}
          <button 
            type="button"
            class="w-full px-3 py-1.5 flex items-center justify-between text-left transition-colors text-xs cursor-pointer
              {isSelected ? 'bg-indigo-600/40 text-white' : 'hover:bg-white/10 text-zinc-200'}"
            onmousedown={() => selectSuggestion(item)}
          >
            <div class="flex items-center gap-2 truncate">
              <Search class="w-3 h-3 text-zinc-400 flex-shrink-0" />
              <span class="font-medium truncate">{item.title}</span>
              <span class="text-zinc-500 text-[11px] truncate">{item.url}</span>
            </div>
            <ExternalLink class="w-3 h-3 text-zinc-500 flex-shrink-0 ml-2" />
          </button>
        {/each}
      </div>
    {/if}
  </form>

  <!-- Action Pills: Shield, Downloads & Performance -->
  <div class="flex items-center gap-1.5 flex-shrink-0">
    <ShieldPill {activeTabId} />
    <DownloadPill />

    <!-- Apple-style Profiles & Migration Button -->
    <button
      type="button"
      class="liquid-spring flex items-center justify-center w-7 h-7 rounded-xl apple-pill text-xs text-zinc-300 hover:text-white cursor-pointer"
      title="Accounts, Gmail & Browser Migration"
      onclick={() => { playHaptic('tap'); onOpenAccountManager?.(); }}
    >
      <User class="w-3.5 h-3.5 text-indigo-400" />
    </button>

    <!-- Performance & Memory Gauge Button -->
    <div class="relative flex items-center flex-shrink-0">
      <button 
      type="button"
      class="liquid-spring flex items-center gap-1.5 px-2.5 py-1 rounded-xl apple-pill text-xs cursor-pointer"
      title="Performance & Memory Management"
      onclick={() => { playHaptic('tap'); showPerfMenu = !showPerfMenu; }}
    >
      <Cpu class="w-3 h-3 text-indigo-400" />
      {#if memoryStats}
        <span class="font-mono text-[10.5px] text-zinc-300 font-medium">{memoryStats.app_memory_mb.toFixed(0)} MB</span>
        {#if memoryStats.memory_saved_mb > 0}
          <span class="text-[10px] text-emerald-400 font-semibold" title="LRU RAM preserved">
            +{memoryStats.memory_saved_mb.toFixed(0)}M
          </span>
        {/if}
      {/if}
    </button>

    {#if showPerfMenu && memoryStats}
      <div class="absolute right-0 top-9 w-64 apple-glass-card rounded-2xl shadow-2xl p-3.5 z-50 text-xs">
        <div class="flex items-center justify-between pb-2 mb-2 border-b border-white/10">
          <span class="font-semibold text-white">Memory Optimizer</span>
          <button 
            type="button"
            class="liquid-spring p-0.5 rounded text-zinc-400 hover:text-white cursor-pointer"
            onclick={() => { showPerfMenu = false; }}
          >
            <X class="w-3 h-3" />
          </button>
        </div>

        <div class="space-y-2 mb-3 font-mono text-[11px]">
          <div class="flex justify-between text-zinc-400">
            <span>App Working Set:</span>
            <span class="text-white font-semibold">{memoryStats.app_memory_mb.toFixed(1)} MB</span>
          </div>
          <div class="flex justify-between text-zinc-400">
            <span>LRU RAM Saved:</span>
            <span class="text-emerald-400 font-semibold">+{memoryStats.memory_saved_mb.toFixed(0)} MB</span>
          </div>
          <div class="flex justify-between text-zinc-400">
            <span>System Used:</span>
            <span class="text-zinc-300">{(memoryStats.used_system_memory_mb / 1024).toFixed(1)} / {(memoryStats.total_system_memory_mb / 1024).toFixed(0)} GB</span>
          </div>
        </div>

        <div class="space-y-1.5 pt-2 border-t border-white/10">
          {#if onPurgeMemory}
            <button
              type="button"
              class="liquid-spring w-full flex items-center justify-center gap-1.5 py-1.5 px-3 rounded-xl bg-indigo-600/30 hover:bg-indigo-600/50 text-indigo-200 border border-indigo-500/30 font-medium transition-colors cursor-pointer"
              onclick={() => { playHaptic('snap'); onPurgeMemory(); }}
            >
              <Sparkles class="w-3 h-3" />
              <span>Trim Working Set</span>
            </button>
          {/if}

          {#if onClearHistory}
            <button
              type="button"
              class="liquid-spring w-full flex items-center justify-center gap-1.5 py-1.5 px-3 rounded-xl hover:bg-white/10 text-zinc-400 hover:text-red-400 transition-colors cursor-pointer"
              onclick={() => { playHaptic('click'); onClearHistory(); }}
            >
              <Trash2 class="w-3 h-3" />
              <span>Clear Browsing History</span>
            </button>
          {/if}
        </div>
      </div>
    {/if}
  </div>
  </div>

  <!-- Real-time Loading Accent Bar -->
  {#if isLoading}
    <div class="absolute bottom-0 left-0 right-0 h-[2px] bg-zinc-800/80 overflow-hidden">
      <div class="h-full bg-gradient-to-r from-indigo-500 via-sky-400 to-indigo-500 animate-pulse w-full"></div>
    </div>
  {/if}
</div>
