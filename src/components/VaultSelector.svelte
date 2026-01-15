<script lang="ts">
  import {
    ChevronDown,
    FolderOpen,
    Cloud,
    Server,
    Plus,
    Check,
    Lock,
    Unlock,
    KeyRound,
  } from "@lucide/svelte";
  import type { VaultMetadata } from "$lib/vaults";
  import { listVaults, selectVault, getHosts, getCredentials } from "$lib/vaults";
  import { activeVaultIdState, vaultsState, vaultUnlockDialogState, hostsState, credentialsState, vaultInitializingState } from "../states/vaults.svelte";
  import { createVaultDialogState } from "../states/misc.svelte";
  import { setPreference, getPreference } from "$lib/misc";
  import { onMount } from "svelte";

  let isOpen = $state(false);
  let dropdownRef: HTMLDivElement;
  let isLoading = $state(false);
  let isSwitchingVault = $state(false);

  function getActiveVault(): VaultMetadata | undefined {
    if (activeVaultIdState.value === null) return undefined;
    return vaultsState.value.find(v => v.id === activeVaultIdState.value);
  }

  // Close dropdown when clicking outside
  $effect(() => {
    function handleClickOutside(event: MouseEvent) {
      if (dropdownRef && !dropdownRef.contains(event.target as Node)) {
        isOpen = false;
      }
    }

    document.addEventListener("click", handleClickOutside);
    return () => document.removeEventListener("click", handleClickOutside);
  });

  // Load vaults on mount
  onMount(async () => {
    await loadVaults();
  });

  async function loadVaults() {
    try {
      isLoading = true;
      const vaults = await listVaults();
      vaultsState.set(vaults);
      
      // If there's an unlocked vault, set it as active
      const unlockedVault = vaults.find(v => v.isUnlocked);
      if (unlockedVault) {
        activeVaultIdState.set(unlockedVault.id);
        await loadVaultData();
      } else if (vaults.length > 0) {
        // Try to restore the last selected vault
        const lastVaultId = await getPreference("lastSelectedVaultId") as number | undefined;
        if (lastVaultId !== undefined) {
          const lastVault = vaults.find(v => v.id === lastVaultId);
          if (lastVault) {
            // Attempt to auto-unlock with stored keyring password
            await handleVaultClick(lastVault);
          }
        }
      }
    } catch (err) {
      console.error("Failed to load vaults:", err);
    } finally {
      isLoading = false;
      vaultInitializingState.set(false);
    }
  }

  async function loadVaultData() {
    if (activeVaultIdState.value === null) return;
    
    const vault = getActiveVault();
    if (!vault?.isUnlocked) return;

    try {
      hostsState.setLoading(true);
      credentialsState.setLoading(true);
      
      const [hosts, credentials] = await Promise.all([
        getHosts(),
        getCredentials(),
      ]);
      
      hostsState.set(hosts);
      credentialsState.set(credentials);
    } catch (err) {
      console.error("Failed to load vault data:", err);
      hostsState.setError(String(err));
      credentialsState.setError(String(err));
    } finally {
      hostsState.setLoading(false);
      credentialsState.setLoading(false);
    }
  }

  // Close dropdown on escape key
  function handleKeydown(event: KeyboardEvent) {
    if (event.key === "Escape") {
      isOpen = false;
    }
  }

  function toggleDropdown() {
    isOpen = !isOpen;
  }

  async function handleVaultClick(vault: VaultMetadata) {
    isOpen = false;
    
    // Prevent concurrent vault switches
    if (isSwitchingVault) return;
    
    if (vault.id === activeVaultIdState.value && vault.isUnlocked) {
      // Already selected and unlocked
      return;
    }

    isSwitchingVault = true;

    // Clear current hosts and show loading state immediately
    hostsState.clear();
    hostsState.setLoading(true);
    credentialsState.clear();
    credentialsState.setLoading(true);

    // Check if vault can auto-unlock from KeyStore
    if (vault.canAutoUnlock) {
      try {
        // Try automatic unlock with KeyStore
        await selectVault(vault.id);
        activeVaultIdState.set(vault.id);
        
        // Save as last selected vault
        await setPreference("lastSelectedVaultId", vault.id);
        
        // Refresh vault list to update unlock status
        const vaults = await listVaults();
        vaultsState.set(vaults);
        
        await loadVaultData();
      } catch (err) {
        // KeyStore password didn't work, ask user
        console.error("Auto-unlock failed:", err);
        hostsState.setLoading(false);
        credentialsState.setLoading(false);
        vaultUnlockDialogState.open(vault);
      }
    } else {
      // No key in KeyStore, prompt for password
      hostsState.setLoading(false);
      credentialsState.setLoading(false);
      vaultUnlockDialogState.open(vault);
    }
    
    isSwitchingVault = false;
  }

  function handleAddVault() {
    createVaultDialogState.set(true);
    isOpen = false;
  }

  function getIconComponent(sourceType: VaultMetadata["sourceType"]) {
    switch (sourceType) {
      case "local":
        return FolderOpen;
      case "cloud":
        return Cloud;
      case "syncServer":
        return Server;
      default:
        console.log("Unknown sourceType, defaulting to FolderOpen")
        return FolderOpen;
    }
  }

  // Expose loadVaults for external refresh
  export { loadVaults, loadVaultData };
</script>

<svelte:window onkeydown={handleKeydown} />

<div class="relative flex items-center" bind:this={dropdownRef}>
  <button
    class="flex items-center gap-1.5 px-2 py-1 h-7 bg-transparent border border-border rounded-md text-white text-[11px] font-medium cursor-pointer transition-all duration-200 min-w-[90px] max-w-[130px] hover:bg-white/5 hover:border-border disabled:opacity-50 disabled:cursor-not-allowed disabled:hover:bg-transparent"
    onclick={toggleDropdown}
    aria-label="Select workspace"
    aria-expanded={isOpen}
    disabled={isLoading || isSwitchingVault}
  >
    {#if getActiveVault()?.isUnlocked}
      <Unlock size={10} class="shrink-0 text-green-400" />
    {:else if getActiveVault()?.canAutoUnlock}
      <Lock size={10} class="shrink-0 text-muted-foreground" />
    {:else if getActiveVault()}
      <KeyRound size={10} class="shrink-0 text-yellow-400" />
    {:else}
      <div
        class="w-1.5 h-1.5 rounded-full shrink-0 bg-muted-foreground"
      ></div>
    {/if}
    <span
      class="flex-1 text-left overflow-hidden text-ellipsis whitespace-nowrap leading-none"
    >
      {getActiveVault()?.name || "No Vault"}
    </span>
    <ChevronDown
      size={12}
      class="shrink-0 transition-transform duration-200 text-white/60 -ml-0.5 {isOpen
        ? 'rotate-180'
        : ''}"
    />
  </button>

  {#if isOpen}
    <div
      class="absolute top-[calc(100%+8px)] left-0 min-w-[280px] bg-[#1f1f1f] border border-border rounded-xl shadow-[0_20px_25px_-5px_rgba(0,0,0,0.3),0_10px_10px_-5px_rgba(0,0,0,0.2)] z-[1000] animate-in fade-in slide-in-from-top-2 duration-150"
    >
      <div class="px-4 py-3 border-b border-border">
        <span
          class="text-xs font-semibold text-white/60 uppercase tracking-wide"
          >Vaults</span
        >
      </div>

      <div class="p-2 space-y-1">
        {#each vaultsState.value as vault}
          <button
            class="w-full flex items-center gap-3 px-3 py-2 rounded-lg hover:bg-white/5 transition-colors text-left group"
            onclick={() => handleVaultClick(vault)}
          >
            <div
              class="p-1.5 rounded-md bg-white/5 text-white/80 group-hover:text-white transition-colors"
            >
              {#key vault.sourceType}
                {@const IconComponent = getIconComponent(vault.sourceType)}
                <IconComponent size={14} />
              {/key}
            </div>
            <div class="flex-1 min-w-0">
              <div class="text-sm font-medium text-white truncate flex items-center gap-2">
                {vault.name}
                {#if vault.isUnlocked}
                  <Unlock size={12} class="text-green-400" />
                {:else if vault.canAutoUnlock}
                  <Lock size={12} class="text-muted-foreground" />
                {:else}
                  <KeyRound size={12} class="text-yellow-400" title="Manual unlock required" />
                {/if}
              </div>
              <div class="text-[10px] text-white/40 truncate capitalize">
                {#if vault.sourceType === 'local'}
                  Local File
                {:else if vault.sourceType === 'cloud'}
                  Hana Cloud
                {:else if vault.sourceType === 'syncServer'}
                  Sync Server Vault
                {:else}
                  Unknown Location
                {/if}
                {#if !vault.canAutoUnlock && !vault.isUnlocked}
                  <span class="text-yellow-400/70"> · Requires password</span>
                {/if}
              </div>
            </div>
            {#if activeVaultIdState.value === vault.id}
              <Check size={14} class="text-primary" />
            {/if}
          </button>
        {/each}

        {#if vaultsState.value.length === 0}
          <div class="px-3 py-4 text-center text-sm text-muted-foreground">
            No vaults yet. Create one to get started.
          </div>
        {/if}
      </div>

      <div class="p-2 border-t border-border">
        <button
          class="w-full flex items-center gap-2 px-3 py-2 rounded-lg hover:bg-white/5 transition-colors text-left text-sm text-white/60 hover:text-white"
          onclick={handleAddVault}
        >
          <Plus size={14} />
          <span>Add New Vault</span>
        </button>
      </div>
    </div>
  {/if}
</div>
