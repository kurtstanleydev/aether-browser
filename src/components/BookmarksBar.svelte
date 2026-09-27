<script lang="ts">
  import type { BookmarkItem } from '../types';
  import { Folder, ChevronDown, Globe, X } from 'lucide-svelte';
  import { getFaviconUrl } from '../lib/favicon';
  import { playHaptic } from '../lib/haptics';
  import { pushOverlay, popOverlay } from '../lib/api';

  let { 
    bookmarks = [] as BookmarkItem[], 
    onNavigate,
    onDeleteBookmark
  }: {
    bookmarks: BookmarkItem[];
    onNavigate: (url: string) => void;
    onDeleteBookmark: (id: number) => void;
  } = $props();

  let failedFavicons = $state<Record<number, boolean>>({});
  let openFolder = $state<string | null>(null);
  let dropdownPos = $state<{ top: number; left: number }>({ top: 0, left: 0 });

  // Group bookmarks by folder using Svelte 5 $derived.by rune
  let groupedData = $derived.by(() => {
    const folders: Record<string, BookmarkItem[]> = {};
    const direct: BookmarkItem[] = [];

    for (const b of bookmarks) {
      const rawF = (b.folder || '').trim();
      // Strip "Bookmarks Bar", "Bookmarks bar", "bookmark_bar" root prefixes
      const segments = rawF.split('/')
        .map(s => s.trim())
        .filter(s => s && !s.toLowerCase().includes('bookmark'));

      const cleanFolder = segments.join('/');

      if (cleanFolder) {
        if (!folders[cleanFolder]) folders[cleanFolder] = [];
        folders[cleanFolder].push(b);
      } else {
        direct.push(b);
      }
    }

    const folderList = Object.entries(folders).map(([name, items]) => ({
      name,
      displayName: name.split('/').filter(Boolean).pop() || name,
      items
    }));

    return { folderList, direct };
  });

  let activeGroup = $derived(
    openFolder ? groupedData.folderList.find(g => g.name === openFolder) || null : null
  );

  function handleSelect(url: string) {
    playHaptic('pop');
    closeFolder();
    onNavigate(url);
  }

  function toggleFolder(e: MouseEvent, folderName: string) {
    e.stopPropagation();
    playHaptic('tap');
    if (openFolder === folderName) {
      closeFolder();
    } else {
      const target = e.currentTarget as HTMLElement;
      if (target) {
        const rect = target.getBoundingClientRect();
        dropdownPos = {
          top: rect.bottom + 6,
          left: Math.max(8, Math.min(rect.left, window.innerWidth - 260))
        };
      }
      if (!openFolder) {
        pushOverlay();
      }
      openFolder = folderName;
    }
  }

  function closeFolder() {
    if (openFolder !== null) {
      openFolder = null;
      popOverlay();
    }
  }

  function handleDelete(e: MouseEvent, id: number) {
    e.stopPropagation();
    playHaptic('click');
    onDeleteBookmark(id);
  }

  function handleKeydown(e: KeyboardEvent) {
    if (e.key === 'Escape' && openFolder !== null) {
      closeFolder();
    }
  }
</script>

<svelte:window onclick={closeFolder} onkeydown={handleKeydown} />

{#if bookmarks.length > 0}
  {@const { folderList, direct } = groupedData}
  <div class="relative flex items-center h-8 px-3 gap-1.5 border-b border-white/5 apple-glass overflow-x-auto scrollbar-none text-[11px] select-none z-40">
    <!-- Folder Groups -->
    {#each folderList as group (group.name)}
      {@const isOpen = openFolder === group.name}
      <button
        type="button"
        class="liquid-spring flex items-center gap-1.5 px-2.5 py-1 rounded-lg text-zinc-300 hover:text-white cursor-pointer transition-colors duration-150 flex-shrink-0 whitespace-nowrap
          {isOpen ? 'bg-white/15 text-white border border-white/20 shadow-xs' : 'apple-pill hover:bg-white/10'}"
        onclick={(e) => toggleFolder(e, group.name)}
      >
        <Folder class="w-3.5 h-3.5 text-amber-400/90 flex-shrink-0" />
        <span class="font-medium">{group.displayName}</span>
        <ChevronDown class="w-2.5 h-2.5 text-zinc-400 transition-transform duration-150 {isOpen ? 'rotate-180 text-white' : ''}" />
      </button>
    {/each}

    <!-- Direct Standalone Bookmarks on Bar -->
    {#each direct as b (b.id)}
      {@const favSrc = !failedFavicons[b.id] ? (b.favicon || getFaviconUrl(b.url)) : null}
      <div 
        role="button"
        tabindex="0"
        class="liquid-spring group flex items-center gap-1.5 px-2.5 py-1 rounded-lg apple-pill text-zinc-300 hover:text-white cursor-pointer flex-shrink-0 whitespace-nowrap"
        onclick={() => handleSelect(b.url)}
        onkeydown={(e) => e.key === 'Enter' && handleSelect(b.url)}
      >
        {#if favSrc}
          <img 
            src={favSrc} 
            alt="" 
            class="w-3.5 h-3.5 rounded-xs object-contain flex-shrink-0"
            onerror={() => { failedFavicons[b.id] = true; }}
          />
        {:else}
          <Globe class="w-3.5 h-3.5 text-zinc-400 group-hover:text-indigo-400 flex-shrink-0 transition-colors" />
        {/if}

        <span class="font-normal text-[11.5px] max-w-[150px] truncate">{b.title || b.url}</span>

        <button 
          type="button"
          class="opacity-0 group-hover:opacity-100 p-0.5 rounded hover:bg-white/20 text-zinc-400 hover:text-red-400 transition-opacity cursor-pointer ml-0.5"
          title="Remove bookmark"
          onclick={(e) => handleDelete(e, b.id)}
        >
          <X class="w-2.5 h-2.5" />
        </button>
      </div>
    {/each}
  </div>

  <!-- Apple Liquid Glass Folder Dropdown (Rendered fixed outside scroll container) -->
  {#if openFolder && activeGroup}
    <!-- Invisible Backdrop to intercept outside clicks -->
    <div 
      class="fixed inset-0 z-40 bg-black/20 backdrop-blur-[1px]"
      onclick={closeFolder}
      onkeydown={closeFolder}
      role="presentation"
    ></div>

    <div 
      class="fixed p-1.5 apple-glass-card rounded-2xl shadow-2xl z-50 text-xs overflow-hidden min-w-[240px] max-w-[340px] animate-in fade-in zoom-in-95 duration-120"
      style="top: {dropdownPos.top}px; left: {dropdownPos.left}px;"
      role="menu"
      tabindex="-1"
      onclick={(e) => e.stopPropagation()}
      onkeydown={(e) => e.stopPropagation()}
    >
      <div class="px-2.5 py-1 text-[10px] font-semibold text-zinc-400 uppercase tracking-wider border-b border-white/5 flex items-center justify-between gap-1.5 mb-1">
        <div class="flex items-center gap-1.5">
          <Folder class="w-3 h-3 text-amber-400/80" />
          <span>{activeGroup.displayName}</span>
          <span class="text-zinc-500 font-mono text-[9px]">({activeGroup.items.length})</span>
        </div>
        <button
          type="button"
          class="p-0.5 rounded hover:bg-white/10 text-zinc-400 hover:text-white cursor-pointer"
          onclick={closeFolder}
          title="Close menu"
        >
          <X class="w-3 h-3" />
        </button>
      </div>

      <div class="max-h-[360px] overflow-y-auto space-y-0.5 scrollbar-none">
        {#each activeGroup.items as b (b.id)}
          {@const favSrc = !failedFavicons[b.id] ? (b.favicon || getFaviconUrl(b.url)) : null}
          <div
            role="menuitem"
            tabindex="0"
            class="liquid-spring group flex items-center justify-between px-2.5 py-1.5 rounded-xl hover:bg-white/10 text-zinc-300 hover:text-white cursor-pointer transition-colors"
            onclick={() => handleSelect(b.url)}
            onkeydown={(e) => e.key === 'Enter' && handleSelect(b.url)}
          >
            <div class="flex items-center gap-2 truncate flex-1 min-w-0 mr-2">
              {#if favSrc}
                <img 
                  src={favSrc} 
                  alt="" 
                  class="w-3.5 h-3.5 rounded-xs object-contain flex-shrink-0"
                  onerror={() => { failedFavicons[b.id] = true; }}
                />
              {:else}
                <Globe class="w-3.5 h-3.5 text-zinc-400 flex-shrink-0" />
              {/if}
              <span class="truncate font-normal text-[11.5px]">{b.title || b.url}</span>
            </div>

            <button
              type="button"
              class="opacity-0 group-hover:opacity-100 p-1 rounded-md hover:bg-white/20 text-zinc-400 hover:text-red-400 transition-all cursor-pointer flex-shrink-0"
              title="Delete bookmark"
              onclick={(e) => handleDelete(e, b.id)}
            >
              <X class="w-3 h-3" />
            </button>
          </div>
        {/each}
      </div>
    </div>
  {/if}
{/if}
