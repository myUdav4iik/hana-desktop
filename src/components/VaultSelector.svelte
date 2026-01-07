<script lang="ts">
  import {
    ChevronDown,
    FolderOpen,
    Cloud,
    Server,
    Plus,
    Check,
  } from "@lucide/svelte";
  import { getContext } from "svelte";
  import type { VaultMetadata } from "$lib/vaults";
  import { activeVaultIdState, vaultsState } from "../states/vaults.svelte";

  const openCreateVaultDialog = getContext<() => void>("openCreateVaultDialog");

  let isOpen = $state(false);
  let dropdownRef: HTMLDivElement;

  let vaults = $state<VaultMetadata[]>([]);

  function getActiveVault() {
    return vaults[activeVaultIdState.value];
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

  const vaultsContext = getContext<() => { vaults: VaultMetadata[] }>("vaults");
  // Fetch vaults on mount
  $effect(() => {
    vaults = vaultsState.value || [];
  });

  // Close dropdown on escape key
  function handleKeydown(event: KeyboardEvent) {
    if (event.key === "Escape") {
      isOpen = false;
    }
  }

  function toggleDropdown() {
    isOpen = !isOpen;
  }

  function handleVaultClick(vaultId: number) {
    activeVaultIdState.set(vaultId);
    isOpen = false;
  }

  function handleAddVault() {
    if (openCreateVaultDialog) openCreateVaultDialog();
    isOpen = false;
  }

  function getIconComponent(sourceType: VaultMetadata["sourceType"]) {
    console.log("sourceType:", sourceType, "type:", typeof sourceType)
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
</script>

<svelte:window onkeydown={handleKeydown} />

<div class="relative flex items-center" bind:this={dropdownRef}>
  <button
    class="flex items-center gap-1.5 px-2 py-1 h-7 bg-transparent border border-border rounded-md text-white text-[11px] font-medium cursor-pointer transition-all duration-200 min-w-[90px] max-w-[130px] hover:bg-white/5 hover:border-border"
    onclick={toggleDropdown}
    aria-label="Select workspace"
    aria-expanded={isOpen}
  >
    <div
      class="w-1.5 h-1.5 rounded-full shrink-0"
      style="background-color: {'#666'}"
    ></div>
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
        {#each vaults as vault}
          <button
            class="w-full flex items-center gap-3 px-3 py-2 rounded-lg hover:bg-white/5 transition-colors text-left group"
            onclick={() => handleVaultClick(vault.id)}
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
              <div class="text-sm font-medium text-white truncate">
                {vault.name}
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
              </div>
            </div>
            {#if activeVaultIdState.value === vault.id}
              <Check size={14} class="text-primary" />
            {/if}
          </button>
        {/each}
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
