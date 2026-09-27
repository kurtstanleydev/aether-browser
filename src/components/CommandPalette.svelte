<script lang="ts">
  import { onMount } from 'svelte';
  import type { TabItem, BookmarkItem, HistoryItem, ClosedTabItem } from '../types';
  import { 
    Search, 
    Sparkles, 
    ExternalLink, 
    Globe, 
    Trash2, 
    VolumeX, 
    Volume2, 
    Plus, 
    X, 
    ShieldAlert, 
    Command,
    Bookmark,
    History,
    Zap,
    RotateCcw
  } from 'lucide-svelte';
  import { getFaviconUrl } from '../lib/favicon';
  import { playHaptic } from '../lib/haptics';
  import { getRecentlyClosedTabs } from '../lib/api';

  let {
    isOpen = false,
    tabs = [] as TabItem[],
    bookmarks = [] as BookmarkItem[],
    onClose,
    onSelectTab,
    onCreateTab,
    onNavigate,
    onPurgeMemory,
    onClearHistory,
    onToggleMute,
    onReopenTab
  }: {
    isOpen: boolean;
    tabs: TabItem[];
    bookmarks: BookmarkItem[];
    onClose: () => void;
    onSelectTab: (id: string) => void;
    onCreateTab: (url?: string) => void;
    onNavigate: (url: string) => void;
    onPurgeMemory: () => void;
    onClearHistory: () => void;
    onToggleMute: (id: string) => void;
    onReopenTab?: () => void;
  } = $props();

  let query = $state('');
  let selectedIndex = $state(0);
  let inputRef = $state<HTMLInputElement | null>(null);
  let recentlyClosed = $state<ClosedTabItem[]>([]);

  interface PaletteItem {
    id: string;
    type: 'action' | 'tab' | 'bookmark' | 'closed';
    title: string;
    subtitle?: string;
    icon?: any;
    favicon?: string;
    action: () => void;
  }

  let actions: PaletteItem[] = [
    {
      id: 'act-purge',
      type: 'action',
      title: 'Optimize RAM & Flush Memory',
      subtitle: 'Perform recursive working-set compaction across all processes',
      icon: Zap,
      action: () => onPurgeMemory()
    },
    {
      id: 'act-newtab',
      type: 'action',
      title: 'New Tab',
      subtitle: 'Open a blank startpage',
      icon: Plus,
      action: () => onCreateTab()
    },
    {
      id: 'act-reopen',
      type: 'action',
      title: 'Reopen Closed Tab',
      subtitle: 'Restore the most recently closed tab (Ctrl+Shift+T)',
      icon: RotateCcw,
      action: () => onReopenTab?.()
    },
    {
      id: 'act-clearhist',
      type: 'action',
      title: 'Clear Browsing History',
      subtitle: 'Wipe all recorded SQLite page visits',
      icon: Trash2,
      action: () => onClearHistory()
    }
  ];

  let filteredItems = $derived.by(() => {
    const q = query.trim().toLowerCase();
    const result: PaletteItem[] = [];

    // Filter actions
    for (const a of actions) {
      if (!q || a.title.toLowerCase().includes(q) || (a.subtitle && a.subtitle.toLowerCase().includes(q))) {
        result.push(a);
      }
    }

    // Filter open tabs
    for (const t of tabs) {
      if (!q || t.title.toLowerCase().includes(q) || t.url.toLowerCase().includes(q)) {
        result.push({
          id: `tab-${t.id}`,
          type: 'tab',
          title: t.title || t.url,
          subtitle: `Open Tab • ${t.is_hibernated ? 'Sleeping' : 'Active'}`,
          favicon: (t.favicon || getFaviconUrl(t.url)) ?? undefined,
          action: () => onSelectTab(t.id)
        });
      }
    }

    // Filter recently closed tabs
    for (const c of recentlyClosed) {
      if (!q || c.title.toLowerCase().includes(q) || c.url.toLowerCase().includes(q)) {
        result.push({
          id: `closed-${c.id}`,
          type: 'closed',
          title: c.title || c.url,
          subtitle: 'Recently Closed Tab • Click to restore',
          favicon: getFaviconUrl(c.url) ?? undefined,
          action: () => onCreateTab(c.url)
        });
      }
    }

    // Filter bookmarks
    for (const b of bookmarks) {
      if (!q || b.title.toLowerCase().includes(q) || b.url.toLowerCase().includes(q)) {
        result.push({
          id: `bm-${b.id}`,
          type: 'bookmark',
          title: b.title,
          subtitle: `Bookmark • ${b.folder || 'Imported'}`,
          favicon: (b.favicon || getFaviconUrl(b.url)) ?? undefined,
          action: () => onNavigate(b.url)
        });
      }
    }

    return result.slice(0, 20);
  });

  $effect(() => {
    if (isOpen) {
      query = '';
      selectedIndex = 0;
      getRecentlyClosedTabs().then(res => {
        recentlyClosed = res;
      });
      setTimeout(() => inputRef?.focus(), 50);
    }
  });

  function handleKeyDown(e: KeyboardEvent) {
    if (!isOpen) return;

    if (e.key === 'ArrowDown') {
      e.preventDefault();
      selectedIndex = (selectedIndex + 1) % Math.max(1, filteredItems.length);
      playHaptic('tap');
    } else if (e.key === 'ArrowUp') {
      e.preventDefault();
      selectedIndex = (selectedIndex - 1 + filteredItems.length) % Math.max(1, filteredItems.length);
      playHaptic('tap');
    } else if (e.key === 'Enter') {
      e.preventDefault();
      if (filteredItems[selectedIndex]) {
        playHaptic('pop');
        filteredItems[selectedIndex].action();
        onClose();
      }
    } else if (e.key === 'Escape') {
      e.preventDefault();
      onClose();
    }
  }
</script>

<svelte:window onkeydown={handleKeyDown} />

{#if isOpen}
  <!-- Backdrop -->
  <div 
    class="fixed inset-0 bg-black/60 backdrop-blur-md z-50 flex items-start justify-center pt-24 animate-in fade-in duration-150"
    onclick={onClose}
    role="presentation"
  >
    <!-- Spotlight Modal Dialog -->
    <div 
      class="w-full max-w-xl mx-4 rounded-2xl apple-glass border border-white/20 shadow-2xl overflow-hidden flex flex-col max-h-[70vh] animate-in zoom-in-95 duration-180"
      onclick={(e) => e.stopPropagation()}
      onkeydown={(e) => e.stopPropagation()}
      role="dialog"
      aria-modal="true"
      tabindex="-1"
    >
      <!-- Search Input Header -->
      <div class="flex items-center px-4 py-3.5 border-b border-white/10 gap-3">
        <Search class="w-5 h-5 text-indigo-400 flex-shrink-0" />
        <input 
          bind:this={inputRef}
          bind:value={query}
          type="text"
          placeholder="Type a command, search tabs, or bookmarks... (Esc to exit)"
          class="w-full bg-transparent text-sm text-zinc-100 placeholder-zinc-400 focus:outline-none font-medium"
        />
        <div class="flex items-center gap-1 px-1.5 py-0.5 rounded text-[10px] font-mono text-zinc-400 bg-white/5 border border-white/10">
          <span>ESC</span>
        </div>
      </div>

      <!-- Results List -->
      <div class="overflow-y-auto p-2 space-y-1 scrollbar-none flex-1">
        {#if filteredItems.length === 0}
          <div class="py-12 text-center text-zinc-400 text-xs font-normal">
            No matching tabs, bookmarks, or commands found.
          </div>
        {:else}
          {#each filteredItems as item, idx}
            {@const isSelected = idx === selectedIndex}
            <div 
              role="button"
              tabindex="0"
              class="flex items-center px-3 py-2.5 rounded-xl cursor-pointer transition-all duration-120 select-none gap-3
                {isSelected ? 'bg-indigo-500/20 border border-indigo-500/30 text-white' : 'hover:bg-white/5 text-zinc-300'}"
              onmouseenter={() => { selectedIndex = idx; }}
              onclick={() => { playHaptic('pop'); item.action(); onClose(); }}
              onkeydown={(e) => e.key === 'Enter' && (playHaptic('pop'), item.action(), onClose())}
            >
              <!-- Icon / Favicon -->
              <div class="w-6 h-6 rounded-lg bg-white/5 border border-white/10 flex items-center justify-center flex-shrink-0">
                {#if item.favicon}
                  <img src={item.favicon} alt="" class="w-3.5 h-3.5 object-contain rounded-xs" />
                {:else if item.icon}
                  {@const IconComp = item.icon}
                  <IconComp class="w-3.5 h-3.5 {isSelected ? 'text-indigo-400' : 'text-zinc-400'}" />
                {:else}
                  <Globe class="w-3.5 h-3.5 text-zinc-400" />
                {/if}
              </div>

              <!-- Title & Subtitle -->
              <div class="flex-1 min-w-0">
                <div class="text-xs font-medium truncate {isSelected ? 'text-zinc-100' : 'text-zinc-200'}">
                  {item.title}
                </div>
                {#if item.subtitle}
                  <div class="text-[10.5px] truncate text-zinc-400 font-normal">
                    {item.subtitle}
                  </div>
                {/if}
              </div>

              <!-- Type Badge -->
              <div class="flex-shrink-0 text-[10px] uppercase font-mono px-1.5 py-0.5 rounded bg-white/5 border border-white/10 text-zinc-400">
                {item.type}
              </div>
            </div>
          {/each}
        {/if}
      </div>

      <!-- Footer Quick Keys -->
      <div class="px-4 py-2 bg-black/20 border-t border-white/5 flex items-center justify-between text-[10.5px] text-zinc-400 font-mono">
        <div class="flex items-center gap-3">
          <span>↑↓ Navigate</span>
          <span>↵ Open</span>
        </div>
        <div class="flex items-center gap-1.5">
          <span>Aether Spotlight</span>
        </div>
      </div>
    </div>
  </div>
{/if}
