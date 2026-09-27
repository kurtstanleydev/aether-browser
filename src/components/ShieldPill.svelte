<script lang="ts">
  import { Shield, ShieldAlert, ShieldCheck, Check, Power, Activity } from 'lucide-svelte';
  import type { ShieldStatusResponse, TabShieldStats } from '../types';
  import { getShieldStatus, toggleShield, getTabShieldStats, pushOverlay, popOverlay } from '../lib/api';
  import { playHaptic } from '../lib/haptics';

  let { activeTabId = '' }: { activeTabId: string } = $props();

  let isOpen = $state(false);
  let status = $state<ShieldStatusResponse>({
    enabled: true,
    total_blocked: 0,
    tab_blocked_count: 0,
    recent_blocked: []
  });
  let tabStats = $state<TabShieldStats>({
    tab_id: '',
    blocked_count: 0,
    blocked_domains: []
  });

  async function refreshData() {
    status = await getShieldStatus(activeTabId);
    if (activeTabId) {
      tabStats = await getTabShieldStats(activeTabId);
    }
  }

  $effect(() => {
    if (activeTabId) {
      refreshData();
    }
  });

  // Poll status periodically when menu is open or active
  $effect(() => {
    const timer = setInterval(() => {
      refreshData();
    }, isOpen ? 1500 : 4000);

    return () => clearInterval(timer);
  });

  async function handleToggle() {
    playHaptic('snap');
    const newState = !status.enabled;
    const res = await toggleShield(newState);
    status.enabled = res;
    await refreshData();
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
  <!-- Shield Trigger Button -->
  <button
    type="button"
    class="liquid-spring flex items-center gap-1.5 px-2.5 py-1 rounded-xl apple-pill text-xs cursor-pointer transition-colors
      {status.enabled 
        ? tabStats.blocked_count > 0 
          ? 'text-emerald-400 border-emerald-500/30 bg-emerald-500/10' 
          : 'text-zinc-300'
        : 'text-zinc-500 border-dashed opacity-60'}"
    title={status.enabled ? `Aether Shield Active (${tabStats.blocked_count} blocked)` : "Shield Protection Paused"}
    onclick={() => { playHaptic('tap'); isOpen = !isOpen; }}
  >
    {#if !status.enabled}
      <ShieldAlert class="w-3.5 h-3.5 text-amber-400" />
    {:else if tabStats.blocked_count > 0}
      <ShieldCheck class="w-3.5 h-3.5 text-emerald-400" />
    {:else}
      <Shield class="w-3.5 h-3.5 text-zinc-400" />
    {/if}

    {#if status.enabled}
      <span class="font-mono text-[10.5px] font-medium text-zinc-200">
        {tabStats.blocked_count}
      </span>
    {:else}
      <span class="text-[10px] font-mono text-amber-400/80">OFF</span>
    {/if}
  </button>

  <!-- Apple Glass Shield Flyout Card -->
  {#if isOpen}
    <div 
      class="absolute right-0 top-9 w-72 apple-glass-card rounded-2xl shadow-2xl p-4 z-50 text-xs border border-white/15 animate-in zoom-in-95 duration-150"
    >
      <!-- Header with Status -->
      <div class="flex items-center justify-between pb-3 mb-3 border-b border-white/10">
        <div class="flex items-center gap-2">
          <div class="w-7 h-7 rounded-lg flex items-center justify-center {status.enabled ? 'bg-emerald-500/20 text-emerald-400' : 'bg-zinc-800 text-zinc-500'}">
            <Shield class="w-4 h-4" />
          </div>
          <div>
            <div class="font-medium text-zinc-100 leading-tight">Native Shield</div>
            <div class="text-[10px] text-zinc-400 font-mono">
              {status.enabled ? 'EasyList / uBlock Engine' : 'Protection Paused'}
            </div>
          </div>
        </div>

        <!-- iOS-style Switch -->
        <button 
          type="button"
          class="relative w-10 h-5 rounded-full transition-colors duration-200 cursor-pointer p-0.5
            {status.enabled ? 'bg-emerald-500' : 'bg-zinc-700'}"
          onclick={handleToggle}
          title={status.enabled ? "Disable Shield" : "Enable Shield"}
        >
          <span 
            class="block w-4 h-4 rounded-full bg-white shadow-md transform transition-transform duration-200
              {status.enabled ? 'translate-x-5' : 'translate-x-0'}"
          ></span>
        </button>
      </div>

      <!-- Quick Metrics Grid -->
      <div class="grid grid-cols-2 gap-2 mb-3">
        <div class="p-2.5 rounded-xl bg-white/[0.04] border border-white/5 flex flex-col">
          <span class="text-[10.5px] text-zinc-400 font-sans">This Page</span>
          <span class="font-mono text-base font-semibold text-emerald-400 mt-0.5">
            {tabStats.blocked_count}
          </span>
          <span class="text-[9.5px] text-zinc-500 mt-0.5">Trackers stopped</span>
        </div>

        <div class="p-2.5 rounded-xl bg-white/[0.04] border border-white/5 flex flex-col">
          <span class="text-[10.5px] text-zinc-400 font-sans">Lifetime</span>
          <span class="font-mono text-base font-semibold text-indigo-300 mt-0.5">
            {status.total_blocked}
          </span>
          <span class="text-[9.5px] text-zinc-500 mt-0.5">Ads & telemetry</span>
        </div>
      </div>

      <!-- Blocked Trackers List on Page -->
      <div class="space-y-1.5">
        <div class="flex items-center justify-between text-[10px] uppercase font-mono text-zinc-400 tracking-wider">
          <span>Blocked On Current Tab</span>
          <span>{tabStats.blocked_domains.length} Domains</span>
        </div>

        <div class="max-h-36 overflow-y-auto space-y-1 pr-1 scrollbar-thin">
          {#if tabStats.blocked_domains.length === 0}
            <div class="py-4 text-center text-zinc-500 text-[11px] font-normal">
              {status.enabled ? 'Clean page — no trackers detected' : 'Shield is paused for this session'}
            </div>
          {:else}
            {#each tabStats.blocked_domains as domain}
              <div class="flex items-center justify-between px-2.5 py-1.5 rounded-lg bg-black/20 border border-white/5 text-[11px]">
                <span class="text-zinc-300 font-mono truncate max-w-[170px]" title={domain}>
                  {domain}
                </span>
                <span class="text-[9px] uppercase font-mono px-1 py-0.5 rounded bg-emerald-500/10 text-emerald-400 border border-emerald-500/20 flex-shrink-0">
                  Blocked
                </span>
              </div>
            {/each}
          {/if}
        </div>
      </div>

      <!-- Footer Info -->
      <div class="mt-3 pt-2.5 border-t border-white/10 flex items-center justify-between text-[10px] text-zinc-400">
        <span class="flex items-center gap-1">
          <Activity class="w-3 h-3 text-emerald-400" />
          Pre-dispatch network filter
        </span>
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
