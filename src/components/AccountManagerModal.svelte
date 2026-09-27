<script lang="ts">
  import { onMount } from 'svelte';
  import { 
    X, 
    User, 
    Mail, 
    ExternalLink, 
    Download, 
    Check, 
    RefreshCw, 
    Bookmark, 
    History, 
    ShieldCheck, 
    Globe, 
    Compass
  } from 'lucide-svelte';
  import { 
    detectInstalledBrowsers, 
    importBrowserData, 
    getImportedAccounts 
  } from '../lib/api';
  import type { DetectedBrowser, AccountItem, ImportResult } from '../types';
  import { playHaptic } from '../lib/haptics';

  let { 
    isOpen = false, 
    onClose,
    onOpenUrl
  }: { 
    isOpen: boolean; 
    onClose: () => void;
    onOpenUrl: (url: string) => void;
  } = $props();

  let browsers = $state<DetectedBrowser[]>([]);
  let accounts = $state<AccountItem[]>([]);
  let importingBrowser = $state<string | null>(null);
  let importSuccess = $state<Record<string, ImportResult>>({});
  let isLoading = $state(false);

  onMount(async () => {
    if (isOpen) {
      await refreshData();
    }
  });

  $effect(() => {
    if (isOpen) {
      refreshData();
    }
  });

  async function refreshData() {
    isLoading = true;
    try {
      const [detected, accs] = await Promise.all([
        detectInstalledBrowsers(),
        getImportedAccounts()
      ]);
      browsers = detected;
      accounts = accs;
    } catch (e) {
      console.error('Failed to load accounts/browsers:', e);
    } finally {
      isLoading = false;
    }
  }

  async function handleImport(browserId: string) {
    playHaptic('pop');
    importingBrowser = browserId;
    try {
      const res = await importBrowserData(browserId);
      importSuccess[browserId] = res;
      await refreshData();
    } catch (e) {
      console.error('Import failed:', e);
    } finally {
      importingBrowser = null;
    }
  }

  function handleOpenService(url: string) {
    playHaptic('tap');
    onOpenUrl(url);
    onClose();
  }

  function handleKeyDown(e: KeyboardEvent) {
    if (!isOpen) return;
    if (e.key === 'Escape') {
      e.preventDefault();
      onClose();
    }
  }
</script>

<svelte:window onkeydown={handleKeyDown} />

{#if isOpen}
  <!-- Modal Backdrop -->
  <div 
    class="fixed inset-0 z-50 flex items-center justify-center bg-black/60 backdrop-blur-md transition-all duration-200"
    role="presentation"
    onclick={onClose}
  >
    <!-- Modal Card -->
    <div 
      class="w-full max-w-lg mx-4 apple-glass rounded-2xl border border-white/15 p-6 shadow-2xl overflow-hidden relative text-white"
      role="dialog"
      aria-modal="true"
      tabindex="-1"
      onclick={(e) => e.stopPropagation()}
      onkeydown={(e) => e.stopPropagation()}
    >
      <!-- Header -->
      <div class="flex items-center justify-between pb-4 border-b border-white/10">
        <div class="flex items-center gap-3">
          <div class="w-10 h-10 rounded-xl bg-gradient-to-tr from-indigo-500/20 to-blue-500/20 border border-white/15 flex items-center justify-center text-indigo-400">
            <User class="w-5 h-5" />
          </div>
          <div>
            <h2 class="text-base font-semibold tracking-tight text-white">
              Accounts & Data Import
            </h2>
            <p class="text-xs text-zinc-400">Sync Gmail, Google accounts, and browser bookmarks/history</p>
          </div>
        </div>

        <button 
          type="button"
          class="p-1.5 rounded-lg hover:bg-white/10 text-zinc-400 hover:text-white transition-colors cursor-pointer"
          onclick={onClose}
          title="Close modal"
        >
          <X class="w-4 h-4" />
        </button>
      </div>

      <!-- Scrollable content -->
      <div class="mt-4 max-h-[60vh] overflow-y-auto space-y-5 pr-1 scrollbar-thin">
        
        <!-- Connected Accounts & Quick Workspace Launch -->
        <div>
          <div class="flex items-center justify-between mb-2.5">
            <span class="text-xs font-medium text-zinc-300 uppercase tracking-wider flex items-center gap-1.5">
              <Mail class="w-3.5 h-3.5 text-indigo-400" />
              Connected Google Accounts ({accounts.length})
            </span>
            <button 
              type="button"
              class="text-[11px] text-zinc-400 hover:text-white flex items-center gap-1 transition-colors"
              onclick={refreshData}
            >
              <RefreshCw class="w-3 h-3 {isLoading ? 'animate-spin' : ''}" />
              Refresh
            </button>
          </div>

          {#if accounts.length > 0}
            <div class="space-y-2">
              {#each accounts as acc (acc.id)}
                <div class="p-3 rounded-xl bg-white/[0.03] border border-white/10 flex items-center justify-between hover:bg-white/[0.06] transition-all">
                  <div class="flex items-center gap-3 min-w-0">
                    {#if acc.avatar_url}
                      <img src={acc.avatar_url} alt="" class="w-8 h-8 rounded-full border border-white/20 object-cover" />
                    {:else}
                      <div class="w-8 h-8 rounded-full bg-indigo-500/20 border border-indigo-500/30 flex items-center justify-center text-xs font-semibold text-indigo-300">
                        {acc.email.charAt(0).toUpperCase()}
                      </div>
                    {/if}
                    <div class="min-w-0">
                      <div class="text-xs font-medium text-white truncate">{acc.display_name || acc.email}</div>
                      <div class="text-[11px] text-zinc-400 truncate">{acc.email}</div>
                    </div>
                  </div>

                  <!-- Quick Launch Services with Unblocked Google Session -->
                  <div class="flex items-center gap-1.5">
                    <button
                      type="button"
                      class="px-2.5 py-1 rounded-lg bg-white/10 hover:bg-white/20 text-[11px] font-medium text-white flex items-center gap-1 transition-all"
                      onclick={() => handleOpenService(`https://mail.google.com/mail/u/?authuser=${encodeURIComponent(acc.email)}`)}
                      title="Open Gmail"
                    >
                      <Mail class="w-3 h-3 text-red-400" />
                      Gmail
                    </button>
                    <button
                      type="button"
                      class="px-2.5 py-1 rounded-lg bg-white/10 hover:bg-white/20 text-[11px] font-medium text-white flex items-center gap-1 transition-all"
                      onclick={() => handleOpenService('https://drive.google.com')}
                      title="Open Google Drive"
                    >
                      <ExternalLink class="w-3 h-3 text-amber-400" />
                      Drive
                    </button>
                  </div>
                </div>
              {/each}
            </div>
          {:else}
            <div class="p-4 rounded-xl bg-white/[0.02] border border-white/5 text-center">
              <p class="text-xs text-zinc-400">No accounts synced yet. Import from Chrome, Edge, or Brave below, or log into Gmail directly.</p>
              <button
                type="button"
                class="mt-2.5 inline-flex items-center gap-1.5 px-3 py-1.5 rounded-lg bg-indigo-500/20 hover:bg-indigo-500/30 border border-indigo-500/30 text-xs font-medium text-indigo-300 transition-colors"
                onclick={() => handleOpenService('https://accounts.google.com')}
              >
                <Compass class="w-3.5 h-3.5" />
                Sign in with Google
              </button>
            </div>
          {/if}
        </div>

        <!-- 1-Click Browser Importer -->
        <div>
          <span class="text-xs font-medium text-zinc-300 uppercase tracking-wider flex items-center gap-1.5 mb-2.5">
            <Download class="w-3.5 h-3.5 text-blue-400" />
            Import from Installed Browsers
          </span>

          <div class="space-y-2">
            {#each browsers as b (b.id)}
              {@const isImporting = importingBrowser === b.id}
              {@const res = importSuccess[b.id]}

              <div class="p-3.5 rounded-xl bg-white/[0.03] border border-white/10 flex flex-col gap-2.5">
                <div class="flex items-center justify-between">
                  <div class="flex items-center gap-2.5">
                    <Globe class="w-4 h-4 {b.id === 'chrome' ? 'text-amber-400' : b.id === 'edge' ? 'text-blue-400' : 'text-orange-400'}" />
                    <div>
                      <div class="text-xs font-semibold text-white">{b.name}</div>
                      <div class="text-[11px] text-zinc-400 flex items-center gap-2">
                        {#if b.accounts.length > 0}
                          <span>{b.accounts.length} account{b.accounts.length > 1 ? 's' : ''} detected</span>
                          <span>•</span>
                        {/if}
                        <span>{b.has_bookmarks ? 'Bookmarks' : ''}</span>
                        {#if b.has_bookmarks && b.has_history}<span>•</span>{/if}
                        <span>{b.has_history ? 'History' : ''}</span>
                      </div>
                    </div>
                  </div>

                  <button
                    type="button"
                    disabled={isImporting}
                    class="px-3 py-1.5 rounded-lg text-xs font-medium transition-all flex items-center gap-1.5
                      {res 
                        ? 'bg-emerald-500/20 border border-emerald-500/30 text-emerald-300' 
                        : 'bg-white/10 hover:bg-white/20 text-white border border-white/15'}"
                    onclick={() => handleImport(b.id)}
                  >
                    {#if isImporting}
                      <RefreshCw class="w-3.5 h-3.5 animate-spin" />
                      Importing...
                    {:else if res}
                      <Check class="w-3.5 h-3.5 text-emerald-400" />
                      Imported
                    {:else}
                      <Download class="w-3.5 h-3.5" />
                      Import All
                    {/if}
                  </button>
                </div>

                {#if res}
                  <div class="text-[11px] text-emerald-300/90 bg-emerald-500/10 px-2.5 py-1.5 rounded-lg border border-emerald-500/20 flex items-center gap-3">
                    <span class="flex items-center gap-1">
                      <Bookmark class="w-3 h-3" /> {res.bookmarks_imported} Bookmarks
                    </span>
                    <span class="flex items-center gap-1">
                      <History class="w-3 h-3" /> {res.history_imported} History
                    </span>
                    <span class="flex items-center gap-1">
                      <User class="w-3 h-3" /> {res.accounts_imported} Accounts
                    </span>
                  </div>
                {/if}
              </div>
            {/each}

            {#if browsers.length === 0 && !isLoading}
              <div class="p-3 text-center text-xs text-zinc-400 bg-white/[0.02] rounded-xl border border-white/5">
                No compatible browsers detected in default Windows AppData locations.
              </div>
            {/if}
          </div>
        </div>

        <!-- Privacy & Protection Note -->
        <div class="p-3 rounded-xl bg-indigo-500/[0.05] border border-indigo-500/15 flex items-start gap-2.5">
          <ShieldCheck class="w-4 h-4 text-indigo-400 flex-shrink-0 mt-0.5" />
          <p class="text-[11px] text-zinc-300 leading-relaxed">
            Data is stored strictly in your local Aether SQLite database. Google login is powered with a standard desktop Chrome identity to prevent OAuth blocking.
          </p>
        </div>

      </div>
    </div>
  </div>
{/if}
