<script lang="ts">
  import type { TabItem } from '../types';
  import { 
    Plus, 
    X, 
    Minus,
    Maximize2,
    Volume2, 
    VolumeX, 
    Pin, 
    Moon, 
    Globe,
    Compass,
    Command
  } from 'lucide-svelte';
  import { closeWindow, minimizeWindow, toggleMaximizeWindow } from '../lib/api';
  import { getFaviconUrl } from '../lib/favicon';
  import { playHaptic } from '../lib/haptics';
  import MediaController from './MediaController.svelte';

  let { 
    tabs = [] as TabItem[], 
    activeTabId = '', 
    onSelectTab, 
    onCloseTab, 
    onCreateTab, 
    onTogglePin, 
    onToggleMute,
    onHibernateTab,
    onOpenSpotlight,
    onReorderTabs
  }: {
    tabs: TabItem[];
    activeTabId: string;
    onSelectTab: (id: string) => void;
    onCloseTab: (id: string) => void;
    onCreateTab: () => void;
    onTogglePin: (id: string) => void;
    onToggleMute: (id: string) => void;
    onHibernateTab: (id: string) => void;
    onOpenSpotlight?: () => void;
    onReorderTabs?: (tabIds: string[]) => void;
  } = $props();

  let activeAudioTab = $derived(tabs.find(t => t.is_playing_audio));

  let trafficHovered = $state(false);
  let failedFavicons = $state<Record<string, boolean>>({});
  let draggedTabId = $state<string | null>(null);
  let dragOverTabId = $state<string | null>(null);

  function handleDragStart(e: DragEvent, tabId: string) {
    draggedTabId = tabId;
    if (e.dataTransfer) {
      e.dataTransfer.effectAllowed = 'move';
      e.dataTransfer.setData('text/plain', tabId);
    }
  }

  function handleDragOver(e: DragEvent, tabId: string) {
    if (draggedTabId && draggedTabId !== tabId) {
      e.preventDefault();
      if (e.dataTransfer) {
        e.dataTransfer.dropEffect = 'move';
      }
      dragOverTabId = tabId;
    }
  }

  function handleDragLeave(tabId: string) {
    if (dragOverTabId === tabId) {
      dragOverTabId = null;
    }
  }

  function handleDrop(e: DragEvent, targetTabId: string) {
    e.preventDefault();
    if (!draggedTabId || draggedTabId === targetTabId) {
      draggedTabId = null;
      dragOverTabId = null;
      return;
    }

    const fromIdx = tabs.findIndex(t => t.id === draggedTabId);
    const toIdx = tabs.findIndex(t => t.id === targetTabId);

    if (fromIdx !== -1 && toIdx !== -1) {
      const updated = [...tabs];
      const [moved] = updated.splice(fromIdx, 1);
      updated.splice(toIdx, 0, moved);
      playHaptic('snap');
      onReorderTabs?.(updated.map(t => t.id));
    }

    draggedTabId = null;
    dragOverTabId = null;
  }

  function handleDragEnd() {
    draggedTabId = null;
    dragOverTabId = null;
  }

  function handleSelect(id: string) {
    playHaptic('tap');
    onSelectTab(id);
  }

  function handleClose(e: MouseEvent, id: string) {
    e.stopPropagation();
    playHaptic('click');
    onCloseTab(id);
  }

  function handleCreate() {
    playHaptic('pop');
    onCreateTab();
  }

  function handleTraffic(action: 'close' | 'min' | 'max') {
    playHaptic('click');
    if (action === 'close') closeWindow();
    else if (action === 'min') minimizeWindow();
    else toggleMaximizeWindow();
  }

  function handleFaviconError(tabId: string) {
    failedFavicons[tabId] = true;
  }
</script>

<div 
  data-tauri-drag-region
  class="flex items-center h-10 px-3 gap-2.5 select-none apple-glass border-b border-white/10"
>
  <!-- Apple macOS/iOS Traffic Light Window Controls -->
  <div 
    class="flex items-center gap-2 pr-2 border-r border-white/10 flex-shrink-0"
    role="group"
    aria-label="Window Controls"
    onmouseenter={() => { trafficHovered = true; }}
    onmouseleave={() => { trafficHovered = false; }}
  >
    <!-- Close (Red) -->
    <button 
      type="button"
      class="traffic-dot flex items-center justify-center w-3 h-3 rounded-full bg-[#ff5f56] border border-[#e0443e] cursor-pointer"
      title="Close Window"
      onclick={() => handleTraffic('close')}
    >
      <X class="w-2 h-2 text-[#4c0002] transition-opacity duration-150 {trafficHovered ? 'opacity-100' : 'opacity-0'}" />
    </button>

    <!-- Minimize (Amber) -->
    <button 
      type="button"
      class="traffic-dot flex items-center justify-center w-3 h-3 rounded-full bg-[#ffbd2e] border border-[#dea123] cursor-pointer"
      title="Minimize Window"
      onclick={() => handleTraffic('min')}
    >
      <Minus class="w-2 h-2 text-[#5a3600] transition-opacity duration-150 {trafficHovered ? 'opacity-100' : 'opacity-0'}" />
    </button>

    <!-- Maximize (Green) -->
    <button 
      type="button"
      class="traffic-dot flex items-center justify-center w-3 h-3 rounded-full bg-[#27c93f] border border-[#1aab29] cursor-pointer"
      title="Zoom / Maximize"
      onclick={() => handleTraffic('max')}
    >
      <Maximize2 class="w-1.5 h-1.5 text-[#004d11] transition-opacity duration-150 {trafficHovered ? 'opacity-100' : 'opacity-0'}" />
    </button>
  </div>

  <!-- Tabs Stream -->
  <div data-tauri-drag-region class="flex items-center gap-1.5 flex-1 min-w-0 overflow-x-auto overflow-y-hidden scrollbar-none py-1">
    {#each tabs as tab (tab.id)}
      {@const isActive = tab.id === activeTabId}
      {@const isNewTab = tab.url === 'aether://newtab' || !tab.url || tab.url === 'about:blank'}
      {@const favSrc = !isNewTab && !failedFavicons[tab.id] ? (tab.favicon || getFaviconUrl(tab.url)) : null}

      <div 
        role="tab"
        tabindex="0"
        aria-selected={isActive}
        draggable={!tab.is_pinned}
        ondragstart={(e) => handleDragStart(e, tab.id)}
        ondragover={(e) => handleDragOver(e, tab.id)}
        ondragleave={() => handleDragLeave(tab.id)}
        ondrop={(e) => handleDrop(e, tab.id)}
        ondragend={handleDragEnd}
        class="group relative flex items-center h-7 px-2.5 rounded-lg text-xs font-medium cursor-pointer transition-all duration-150 select-none
          {isActive ? 'apple-tab-active' : 'apple-tab-inactive'}
          {tab.is_pinned ? 'max-w-[120px]' : 'max-w-[210px] flex-1'}
          {tab.is_hibernated ? 'opacity-60' : ''}
          {draggedTabId === tab.id ? 'opacity-30 scale-95' : ''}
          {dragOverTabId === tab.id ? 'ring-2 ring-indigo-400/80 shadow-md shadow-indigo-500/20' : ''}"
        onclick={() => handleSelect(tab.id)}
        onkeydown={(e) => e.key === 'Enter' && handleSelect(tab.id)}
      >
        <!-- Website Icon / State Icon -->
        <span class="mr-2 flex-shrink-0 flex items-center justify-center w-3.5 h-3.5 relative">
          {#if isNewTab}
            <Compass class="w-3.5 h-3.5 {isActive ? 'text-indigo-400' : 'text-zinc-400'}" />
          {:else if favSrc}
            <img 
              src={favSrc} 
              alt="" 
              loading="eager"
              decoding="async"
              class="w-3.5 h-3.5 rounded-xs object-contain"
              onerror={() => handleFaviconError(tab.id)}
            />
            {#if tab.is_hibernated}
              <span class="absolute -bottom-0.5 -right-0.5 w-1.5 h-1.5 rounded-full bg-indigo-400 ring-1 ring-black/60" title="Sleeping to save memory"></span>
            {/if}
          {:else if tab.is_pinned}
            <Pin class="w-3.5 h-3.5 text-amber-400" />
          {:else if tab.is_hibernated}
            <span title="Tab is sleeping to preserve RAM" class="inline-flex items-center"><Moon class="w-3.5 h-3.5 text-indigo-400" /></span>
          {:else}
            <Globe class="w-3.5 h-3.5 text-zinc-400 group-hover:text-zinc-200" />
          {/if}
        </span>

        <!-- Tab Title -->
        <span class="truncate flex-1 font-normal text-[11.5px] leading-tight" title={tab.title || tab.url}>
          {isNewTab ? 'Startpage' : (tab.title || tab.url)}
        </span>

        <!-- Audio Indicator & Close Tab Controls -->
        <div class="flex items-center gap-1 ml-1 flex-shrink-0">
          {#if tab.is_playing_audio}
            <button
              type="button"
              class="p-0.5 rounded-full hover:bg-white/15 text-zinc-300 hover:text-white transition-colors cursor-pointer"
              title={tab.is_muted ? "Unmute Tab" : "Mute Tab"}
              onclick={(e) => { e.stopPropagation(); playHaptic('snap'); onToggleMute(tab.id); }}
            >
              {#if tab.is_muted}
                <VolumeX class="w-2.5 h-2.5 text-red-400" />
              {:else}
                <Volume2 class="w-2.5 h-2.5 text-emerald-400 animate-pulse" />
              {/if}
            </button>
          {/if}

          <!-- Close Tab Button -->
          <button 
            type="button"
            class="p-0.5 rounded-full hover:bg-white/20 text-zinc-400 hover:text-white transition-opacity duration-150 cursor-pointer {isActive ? 'opacity-70 group-hover:opacity-100' : 'opacity-0 group-hover:opacity-100'}"
            title="Close Tab (Ctrl+W)"
            onclick={(e) => handleClose(e, tab.id)}
          >
            <X class="w-3 h-3" />
          </button>
        </div>
      </div>
    {/each}

    <!-- New Tab Button -->
    <button 
      type="button"
      class="liquid-spring flex items-center justify-center w-6 h-6 rounded-full bg-white/[0.04] hover:bg-white/[0.12] border border-white/10 text-zinc-400 hover:text-white cursor-pointer shadow-xs flex-shrink-0"
      title="Open New Tab (Ctrl+T)"
      onclick={handleCreate}
    >
      <Plus class="w-3.5 h-3.5" />
    </button>
  </div>

  <!-- Right Actions: Media Controller & Spotlight Quick Launcher -->
  <div class="flex items-center gap-2 flex-shrink-0 pl-1">
    {#if activeAudioTab}
      <MediaController tab={activeAudioTab} {onSelectTab} {onToggleMute} />
    {/if}

    <button
      type="button"
      class="flex items-center gap-1.5 h-6 px-2 rounded-lg bg-white/[0.04] hover:bg-white/[0.1] border border-white/10 text-zinc-400 hover:text-white text-[11px] transition-colors cursor-pointer"
      title="Spotlight Command Palette (Ctrl+K)"
      onclick={() => { playHaptic('tap'); onOpenSpotlight?.(); }}
    >
      <Command class="w-3 h-3 text-indigo-400" />
      <span class="font-mono text-[10px] text-zinc-400">Ctrl K</span>
    </button>
  </div>

  <!-- Draggable Spacer on right -->
  <div data-tauri-drag-region class="w-4 h-full flex-shrink-0"></div>
</div>
