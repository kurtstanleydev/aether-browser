<script lang="ts">
  import type { TabItem } from '../types';
  import { Volume2, VolumeX, Play, Pause, ExternalLink } from 'lucide-svelte';
  import { getFaviconUrl } from '../lib/favicon';
  import { playHaptic } from '../lib/haptics';

  let {
    tab,
    onSelectTab,
    onToggleMute
  }: {
    tab: TabItem;
    onSelectTab: (id: string) => void;
    onToggleMute: (id: string) => void;
  } = $props();

  let fav = $derived(tab.favicon || getFaviconUrl(tab.url));
</script>

<div 
  class="flex items-center gap-2 h-7 px-2.5 rounded-full apple-glass border border-indigo-500/30 bg-indigo-950/40 text-xs shadow-lg backdrop-blur-md animate-in fade-in slide-in-from-top-1 duration-200 select-none cursor-pointer group hover:border-indigo-400/50"
  onclick={() => { playHaptic('tap'); onSelectTab(tab.id); }}
  role="button"
  tabindex="0"
  onkeydown={(e) => e.key === 'Enter' && onSelectTab(tab.id)}
  title="Click to jump to audio tab ({tab.title || tab.url})"
>
  <!-- Animated Equalizer Bars -->
  <div class="flex items-end gap-0.5 h-3 w-3 flex-shrink-0">
    <span class="w-0.5 bg-indigo-400 rounded-full animate-pulse h-2.5"></span>
    <span class="w-0.5 bg-indigo-300 rounded-full animate-bounce h-3"></span>
    <span class="w-0.5 bg-indigo-400 rounded-full animate-pulse h-1.5"></span>
  </div>

  {#if fav}
    <img src={fav} alt="" class="w-3.5 h-3.5 object-contain rounded-xs flex-shrink-0" />
  {/if}

  <!-- Track Title -->
  <span class="truncate max-w-[140px] text-[11px] font-medium text-indigo-200 group-hover:text-white transition-colors">
    {tab.title || 'Playing Audio'}
  </span>

  <!-- Mute Button -->
  <button 
    type="button"
    class="p-0.5 rounded-full hover:bg-white/20 text-zinc-300 hover:text-white transition-colors flex-shrink-0"
    title={tab.is_muted ? 'Unmute Tab' : 'Mute Tab'}
    onclick={(e) => { e.stopPropagation(); playHaptic('snap'); onToggleMute(tab.id); }}
  >
    {#if tab.is_muted}
      <VolumeX class="w-3 h-3 text-red-400" />
    {:else}
      <Volume2 class="w-3 h-3 text-indigo-300" />
    {/if}
  </button>
</div>
