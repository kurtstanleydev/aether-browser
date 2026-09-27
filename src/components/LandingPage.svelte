<script lang="ts">
  import { onMount } from 'svelte';
  import { 
    Search, 
    Compass, 
    ArrowUpRight, 
    Bookmark, 
    Sparkles, 
    Globe, 
    Cpu,
    User,
    Download
  } from 'lucide-svelte';
  import type { BookmarkItem } from '../types';
  import { getFaviconUrl } from '../lib/favicon';
  import { playHaptic } from '../lib/haptics';

  let { 
    onNavigate, 
    bookmarks = [] as BookmarkItem[],
    onOpenAccountManager
  }: {
    onNavigate: (url: string) => void;
    bookmarks: BookmarkItem[];
    onOpenAccountManager?: () => void;
  } = $props();

  let query = $state('');
  let greeting = $state('Good day');
  let currentTime = $state('');

  const favorites = [
    { title: 'Facebook', url: 'https://www.facebook.com/', domain: 'facebook.com', color: 'from-blue-600/20 to-blue-800/10' },
    { title: 'GitHub', url: 'https://github.com/', domain: 'github.com', color: 'from-zinc-400/20 to-zinc-600/10' },
    { title: 'Antigravity', url: 'https://antigravity.google/', domain: 'antigravity.google', color: 'from-indigo-500/20 to-purple-600/10' },
    { title: 'X', url: 'https://x.com/home', domain: 'x.com', color: 'from-zinc-500/20 to-zinc-700/10' },
    { title: 'YouTube', url: 'https://www.youtube.com/', domain: 'youtube.com', color: 'from-red-500/20 to-red-600/10' },
    { title: 'LikhangKamay', url: 'https://www.likhangkamay.app/', domain: 'likhangkamay.app', color: 'from-emerald-500/20 to-teal-600/10' },
    { title: 'Reddit', url: 'https://www.reddit.com/', domain: 'reddit.com', color: 'from-orange-500/20 to-orange-600/10' },
    { title: 'Gemini', url: 'https://gemini.google.com/app', domain: 'gemini.google.com', color: 'from-sky-500/20 to-indigo-600/10' },
  ];

  function updateGreeting() {
    const hour = new Date().getHours();
    if (hour >= 5 && hour < 12) greeting = 'Good morning';
    else if (hour >= 12 && hour < 17) greeting = 'Good afternoon';
    else greeting = 'Good evening';

    currentTime = new Date().toLocaleTimeString([], { hour: '2-digit', minute: '2-digit' });
  }

  onMount(() => {
    updateGreeting();
    const interval = setInterval(updateGreeting, 10000);
    return () => clearInterval(interval);
  });

  function handleSearch(e?: SubmitEvent) {
    if (e) e.preventDefault();
    const q = query.trim();
    if (!q) return;

    if (q.startsWith('http://') || q.startsWith('https://')) {
      onNavigate(q);
    } else if (q.includes('.') && !q.includes(' ')) {
      onNavigate(`https://${q}`);
    } else if (q.startsWith('!g ')) {
      onNavigate(`https://www.google.com/search?q=${encodeURIComponent(q.slice(3))}`);
    } else if (q.startsWith('!yt ')) {
      onNavigate(`https://www.youtube.com/results?search_query=${encodeURIComponent(q.slice(4))}`);
    } else if (q.startsWith('!w ')) {
      onNavigate(`https://en.wikipedia.org/wiki/Special:Search?search=${encodeURIComponent(q.slice(3))}`);
    } else if (q.startsWith('!gh ')) {
      onNavigate(`https://github.com/search?q=${encodeURIComponent(q.slice(4))}`);
    } else {
      onNavigate(`https://duckduckgo.com/?q=${encodeURIComponent(q)}`);
    }
  }
</script>

<div class="relative w-full h-full flex flex-col items-center justify-between p-8 overflow-y-auto select-none bg-[#0c0c0e]">
  <!-- Top Spacer & Header -->
  <div class="relative z-10 w-full max-w-4xl flex flex-col items-center pt-10 pb-4">
    <div class="flex items-center gap-2 mb-3 text-xs text-zinc-400 font-medium">
      <Compass class="w-3.5 h-3.5 text-zinc-400" />
      <span>{currentTime}</span>
    </div>

    <h1 class="text-3xl font-semibold tracking-tight text-white/95 mb-6">
      {greeting}
    </h1>

    <!-- Minimalist Search Capsule -->
    <form onsubmit={handleSearch} class="w-full max-w-xl relative">
      <div class="relative flex items-center w-full h-11 px-4 rounded-xl bg-white/[0.05] hover:bg-white/[0.07] border border-white/10 shadow-sm transition-all focus-within:border-white/20 focus-within:bg-white/[0.08]">
        <Search class="w-4 h-4 text-zinc-400 mr-3 flex-shrink-0" />
        <input 
          type="text"
          bind:value={query}
          placeholder="Search the web or type a URL..."
          class="w-full bg-transparent text-sm text-white placeholder-zinc-500 outline-none font-sans"
        />
        {#if query}
          <button 
            type="submit"
            class="flex items-center gap-1 ml-2 px-2.5 py-1 rounded-lg bg-white/15 hover:bg-white/25 text-white text-xs font-medium transition-colors cursor-pointer"
          >
            <span>Go</span>
            <ArrowUpRight class="w-3 h-3" />
          </button>
        {/if}
      </div>
    </form>
  </div>

  <!-- Favorites Grid -->
  <div class="relative z-10 w-full max-w-3xl my-6">
    <div class="flex items-center justify-between mb-3 px-1">
      <span class="text-xs font-semibold uppercase tracking-wider text-zinc-400">Favorites</span>
    </div>

    <div class="grid grid-cols-4 sm:grid-cols-8 gap-3.5">
      {#each favorites as fav}
        <button
          type="button"
          class="liquid-spring group flex flex-col items-center gap-2 p-2 rounded-2xl apple-glass-card cursor-pointer"
          onclick={() => { playHaptic('pop'); onNavigate(fav.url); }}
        >
          <!-- Squircle Icon Tile with Real Website Favicon -->
          <div class="w-12 h-12 rounded-xl bg-gradient-to-br {fav.color} border border-white/10 flex items-center justify-center shadow-lg group-hover:scale-105 transition-transform duration-200 overflow-hidden">
            <img 
              src="https://www.google.com/s2/favicons?domain={fav.domain}&sz=64" 
              alt={fav.title}
              class="w-6 h-6 rounded-md object-contain"
              loading="eager"
            />
          </div>

          <!-- Label -->
          <span class="text-[11px] font-medium text-zinc-300 group-hover:text-white truncate max-w-[64px] text-center">
            {fav.title}
          </span>
        </button>
      {/each}
    </div>
  </div>

  <!-- Quick Bookmarks Shelf -->
  {#if bookmarks.length > 0}
    <div class="relative z-10 w-full max-w-3xl mb-8">
      <div class="flex items-center gap-1.5 mb-2.5 px-1">
        <Bookmark class="w-3.5 h-3.5 text-zinc-400" />
        <span class="text-xs font-semibold uppercase tracking-wider text-zinc-400">Saved Bookmarks</span>
      </div>

      <div class="flex items-center gap-2 overflow-x-auto scrollbar-none py-1">
        {#each bookmarks.slice(0, 8) as b}
          {@const bFav = b.favicon || getFaviconUrl(b.url)}
          <button
            type="button"
            class="liquid-spring flex items-center gap-2 px-3 py-1.5 rounded-xl apple-glass-card text-xs text-zinc-300 hover:text-white cursor-pointer flex-shrink-0"
            onclick={() => { playHaptic('pop'); onNavigate(b.url); }}
          >
            {#if bFav}
              <img src={bFav} alt="" class="w-3.5 h-3.5 rounded-xs object-contain" />
            {:else}
              <Globe class="w-3.5 h-3.5 text-indigo-400" />
            {/if}
            <span class="font-normal truncate max-w-[140px]">{b.title}</span>
          </button>
        {/each}
      </div>
    </div>
  {/if}
</div>
