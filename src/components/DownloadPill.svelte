<script lang="ts">
  import { 
    Download, 
    ArrowDown, 
    Folder, 
    ExternalLink, 
    X, 
    Check, 
    AlertCircle, 
    Trash2, 
    FileText, 
    FileArchive, 
    FileCode, 
    FileImage, 
    File 
  } from 'lucide-svelte';
  import type { DownloadItem } from '../types';
  import { 
    getDownloads, 
    startDownload, 
    cancelDownload, 
    revealDownload, 
    openDownload, 
    clearCompletedDownloads,
    pushOverlay,
    popOverlay
  } from '../lib/api';
  import { playHaptic } from '../lib/haptics';

  let isOpen = $state(false);
  let downloads = $state<DownloadItem[]>([]);
  let manualUrl = $state('');
  let isSubmitting = $state(false);

  let activeDownloads = $derived(downloads.filter(d => d.status === 'downloading'));
  let completedDownloads = $derived(downloads.filter(d => d.status === 'completed'));
  let hasActive = $derived(activeDownloads.length > 0);

  // Calculate aggregate progress for the circular SVG ring
  let aggregateProgress = $derived(() => {
    if (activeDownloads.length === 0) return 0;
    const total = activeDownloads.reduce((acc, cur) => acc + cur.progress_percent, 0);
    return Math.round(total / activeDownloads.length);
  });

  // Calculate aggregate speed
  let aggregateSpeedBps = $derived(() => {
    return activeDownloads.reduce((acc, cur) => acc + cur.speed_bps, 0);
  });

  function formatBytes(bytes: number): string {
    if (bytes === 0) return '0 B';
    const k = 1024;
    const sizes = ['B', 'KB', 'MB', 'GB'];
    const i = Math.floor(Math.log(bytes) / Math.log(k));
    return parseFloat((bytes / Math.pow(k, i)).toFixed(1)) + ' ' + sizes[i];
  }

  function formatSpeed(bps: number): string {
    if (bps <= 0) return '';
    return `${formatBytes(bps)}/s`;
  }

  function getFileIcon(filename: string) {
    const ext = filename.split('.').pop()?.toLowerCase();
    if (['zip', 'rar', '7z', 'tar', 'gz'].includes(ext || '')) return FileArchive;
    if (['png', 'jpg', 'jpeg', 'webp', 'svg', 'gif'].includes(ext || '')) return FileImage;
    if (['js', 'ts', 'rs', 'py', 'json', 'html', 'css'].includes(ext || '')) return FileCode;
    if (['pdf', 'txt', 'md', 'doc', 'docx'].includes(ext || '')) return FileText;
    return File;
  }

  async function refreshDownloads() {
    downloads = await getDownloads();
  }

  $effect(() => {
    refreshDownloads();
  });

  // Poll downloads when active or when flyout is open
  $effect(() => {
    const intervalTime = hasActive ? 500 : (isOpen ? 1200 : 3500);
    const timer = setInterval(() => {
      refreshDownloads();
    }, intervalTime);

    return () => clearInterval(timer);
  });

  async function handleStartManualDownload(e: SubmitEvent) {
    e.preventDefault();
    const target = manualUrl.trim();
    if (!target) return;

    playHaptic('snap');
    isSubmitting = true;
    try {
      await startDownload(target);
      manualUrl = '';
      await refreshDownloads();
    } finally {
      isSubmitting = false;
    }
  }

  async function handleCancel(id: string) {
    playHaptic('tap');
    await cancelDownload(id);
    await refreshDownloads();
  }

  async function handleReveal(id: string) {
    playHaptic('click');
    await revealDownload(id);
  }

  async function handleOpen(id: string) {
    playHaptic('pop');
    await openDownload(id);
  }

  async function handleClearCompleted() {
    playHaptic('tap');
    await clearCompletedDownloads();
    await refreshDownloads();
  }

  let prevOpen = false;
  $effect(() => {
    if (isOpen !== prevOpen) {
      if (isOpen) pushOverlay();
      else popOverlay();
      prevOpen = isOpen;
    }
  });
</script>

<svelte:window onkeydown={(e) => { if (isOpen && e.key === 'Escape') isOpen = false; }} />

{#if isOpen}
  <div 
    class="fixed inset-0 z-40 bg-black/10"
    role="presentation"
    onclick={() => { isOpen = false; }}
  ></div>
{/if}

<div class="relative flex items-center flex-shrink-0 z-50">
  <!-- Apple Glass Download Pill Button with Dynamic SVG Circular Progress Ring -->
  <button
    type="button"
    class="liquid-spring relative flex items-center gap-1.5 px-2.5 py-1 rounded-xl apple-pill text-xs cursor-pointer transition-colors
      {hasActive 
        ? 'text-indigo-300 border-indigo-400/40 bg-indigo-500/10 shadow-lg shadow-indigo-950/20' 
        : 'text-zinc-400 hover:text-white'}"
    title={hasActive ? `Downloading (${aggregateProgress()}% - ${formatSpeed(aggregateSpeedBps())})` : "Downloads"}
    onclick={() => { playHaptic('tap'); isOpen = !isOpen; }}
  >
    {#if hasActive}
      <!-- Circular Progress Ring SVG -->
      <div class="relative w-4 h-4 flex items-center justify-center">
        <svg class="w-4 h-4 -rotate-90" viewBox="0 0 36 36">
          <!-- Background Track -->
          <circle
            cx="18"
            cy="18"
            r="14"
            fill="none"
            stroke="rgba(255, 255, 255, 0.15)"
            stroke-width="3.5"
          />
          <!-- Active Progress Stroke -->
          <circle
            cx="18"
            cy="18"
            r="14"
            fill="none"
            stroke="#818cf8"
            stroke-width="3.5"
            stroke-dasharray="87.96"
            stroke-dashoffset={87.96 - (87.96 * aggregateProgress()) / 100}
            stroke-linecap="round"
            class="transition-all duration-300"
          />
        </svg>
        <ArrowDown class="w-2.5 h-2.5 text-indigo-300 absolute" />
      </div>

      <span class="font-mono text-[10.5px] font-medium text-indigo-200">
        {aggregateProgress()}%
      </span>
    {:else}
      <Download class="w-3.5 h-3.5" />
      {#if completedDownloads.length > 0}
        <span class="w-1.5 h-1.5 rounded-full bg-indigo-400 ring-1 ring-black/60"></span>
      {/if}
    {/if}
  </button>

  <!-- Apple Glass Download Flyout Card -->
  {#if isOpen}
    <div 
      class="absolute right-0 top-9 w-80 apple-glass-card rounded-2xl shadow-2xl p-4 z-50 text-xs border border-white/15 animate-in zoom-in-95 duration-150"
    >
      <!-- Header -->
      <div class="flex items-center justify-between pb-3 mb-3 border-b border-white/10">
        <div class="flex items-center gap-2">
          <div class="w-7 h-7 rounded-lg bg-indigo-500/20 text-indigo-400 flex items-center justify-center">
            <Download class="w-4 h-4" />
          </div>
          <div>
            <div class="font-medium text-zinc-100 leading-tight">Downloads</div>
            <div class="text-[10px] text-zinc-400 font-mono">
              {#if hasActive}
                {activeDownloads.length} active • {formatSpeed(aggregateSpeedBps())}
              {:else}
                {downloads.length} items total
              {/if}
            </div>
          </div>
        </div>

        {#if completedDownloads.length > 0}
          <button 
            type="button"
            class="p-1 rounded-md hover:bg-white/10 text-zinc-400 hover:text-zinc-200 cursor-pointer text-[10.5px] flex items-center gap-1"
            title="Clear completed downloads"
            onclick={handleClearCompleted}
          >
            <Trash2 class="w-3 h-3" />
            <span>Clear</span>
          </button>
        {/if}
      </div>

      <!-- Quick Download URL Input -->
      <form onsubmit={handleStartManualDownload} class="mb-3">
        <div class="flex items-center rounded-xl bg-white/[0.05] border border-white/10 px-2.5 py-1 focus-within:border-indigo-400/50">
          <input 
            type="url"
            bind:value={manualUrl}
            placeholder="Paste download URL..."
            class="w-full bg-transparent text-[11px] text-zinc-200 placeholder-zinc-500 outline-none font-sans"
          />
          <button 
            type="submit"
            disabled={!manualUrl.trim() || isSubmitting}
            class="liquid-spring ml-1.5 px-2 py-0.5 rounded-lg bg-indigo-600 hover:bg-indigo-500 disabled:opacity-30 disabled:pointer-events-none text-white text-[10px] font-medium cursor-pointer"
          >
            Fetch
          </button>
        </div>
      </form>

      <!-- Downloads List -->
      <div class="max-h-56 overflow-y-auto space-y-2 pr-1 scrollbar-thin">
        {#if downloads.length === 0}
          <div class="py-6 text-center text-zinc-500 text-[11.5px] font-normal">
            No downloads yet
          </div>
        {:else}
          {#each downloads as item (item.id)}
            {@const IconComponent = getFileIcon(item.filename)}
            <div class="p-2.5 rounded-xl bg-white/[0.03] border border-white/5 space-y-2">
              <div class="flex items-start justify-between gap-2">
                <div class="flex items-start gap-2 min-w-0">
                  <div class="w-6 h-6 rounded-lg bg-white/5 border border-white/10 flex items-center justify-center flex-shrink-0 mt-0.5 text-zinc-400">
                    <IconComponent class="w-3.5 h-3.5" />
                  </div>
                  <div class="min-w-0 flex-1">
                    <div class="font-medium text-zinc-200 text-xs truncate" title={item.filename}>
                      {item.filename}
                    </div>
                    <div class="text-[10px] text-zinc-400 font-mono">
                      {#if item.status === 'downloading'}
                        <span>{formatBytes(item.downloaded_bytes)}</span>
                        {#if item.total_bytes > 0}
                          <span> / {formatBytes(item.total_bytes)}</span>
                        {/if}
                        {#if item.speed_bps > 0}
                          <span> • {formatSpeed(item.speed_bps)}</span>
                        {/if}
                        {#if item.eta_seconds}
                          <span> • {item.eta_seconds}s left</span>
                        {/if}
                      {:else if item.status === 'completed'}
                        <span class="text-emerald-400">Completed</span>
                        {#if item.total_bytes > 0}
                          <span> • {formatBytes(item.total_bytes)}</span>
                        {/if}
                      {:else if item.status === 'cancelled'}
                        <span class="text-zinc-500">Cancelled</span>
                      {:else}
                        <span class="text-rose-400">Failed</span>
                      {/if}
                    </div>
                  </div>
                </div>

                <!-- Action Buttons -->
                <div class="flex items-center gap-1 flex-shrink-0">
                  {#if item.status === 'downloading'}
                    <button 
                      type="button"
                      class="p-1 rounded hover:bg-white/10 text-zinc-400 hover:text-rose-400 cursor-pointer"
                      title="Cancel download"
                      onclick={() => handleCancel(item.id)}
                    >
                      <X class="w-3.5 h-3.5" />
                    </button>
                  {:else if item.status === 'completed'}
                    <button 
                      type="button"
                      class="p-1 rounded hover:bg-white/10 text-zinc-400 hover:text-indigo-300 cursor-pointer"
                      title="Show in folder"
                      onclick={() => handleReveal(item.id)}
                    >
                      <Folder class="w-3.5 h-3.5" />
                    </button>
                    <button 
                      type="button"
                      class="p-1 rounded hover:bg-white/10 text-zinc-400 hover:text-white cursor-pointer"
                      title="Open file"
                      onclick={() => handleOpen(item.id)}
                    >
                      <ExternalLink class="w-3.5 h-3.5" />
                    </button>
                  {/if}
                </div>
              </div>

              <!-- Linear Progress Bar for Ongoing Download -->
              {#if item.status === 'downloading'}
                <div class="h-1 w-full bg-white/10 rounded-full overflow-hidden">
                  <div 
                    class="h-full bg-indigo-500 transition-all duration-300 rounded-full"
                    style="width: {item.progress_percent}%"
                  ></div>
                </div>
              {/if}
            </div>
          {/each}
        {/if}
      </div>

      <!-- Footer -->
      <div class="mt-3 pt-2.5 border-t border-white/10 flex items-center justify-between text-[10px] text-zinc-400">
        <span>Files saved to Downloads</span>
        <button 
          type="button" 
          class="hover:text-zinc-200 cursor-pointer text-[10.5px]"
          onclick={() => { isOpen = false; }}
        >
          Done
        </button>
      </div>
    </div>
  {/if}
</div>
