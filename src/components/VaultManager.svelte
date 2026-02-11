<script lang="ts">
  import { Database, Cloud, HardDrive, Plus, RefreshCw, Trash2, AlertCircle, Lock, Unlock } from "@lucide/svelte";
  import Button from "./ui/Button.svelte";
  import { createVaultDialogState } from "../states/misc.svelte";
  import { vaultsState, activeVaultIdState } from "../states/vaults.svelte";
  import { listVaults, lockVault, selectVault, type VaultMetadata } from "$lib/vaults";
  import { onMount } from "svelte";

  let isSyncing = $state(false);
  let error = $state<string | null>(null);
  let isLoading = $state(false);

  onMount(async () => {
    await loadVaults();
  });

  async function loadVaults() {
    try {
      isLoading = true;
      error = null;
      const vaults = await listVaults();
      vaultsState.set(vaults);
    } catch (err) {
      error = err instanceof Error ? err.message : String(err);
      console.error("Failed to load vaults:", err);
    } finally {
      isLoading = false;
    }
  }

  function getStorageIcon(storageType: string) {
    switch (storageType) {
      case "cloud":
        return Cloud;
      case "local":
        return HardDrive;
      case "syncServer":
        return Database;
      default:
        return Database;
    }
  }

  function getStorageLabel(storageType: string) {
    switch (storageType) {
      case "cloud":
        return "Cloud";
      case "local":
        return "Local File";
      case "syncServer":
        return "Self-hosted";
      default:
        return storageType;
    }
  }

  async function handleSyncVault(vaultId: string) {
    // TODO: Implement sync for cloud vaults
    console.log("Sync vault", vaultId);
  }

  async function handleSyncAll() {
    isSyncing = true;
    try {
      await loadVaults();
    } finally {
      isSyncing = false;
    }
  }

  async function handleDeleteVault(vaultId: string) {
    // TODO: Implement vault deletion with confirmation
    console.log("Delete vault", vaultId);
  }

  async function handleSelectVault(vault: VaultMetadata) {
    try {
      await selectVault(vault.id);
      activeVaultIdState.set(vault.id);
      await loadVaults();
    } catch (err) {
      error = err instanceof Error ? err.message : String(err);
    }
  }

  async function handleLockVault() {
    try {
      await lockVault();
      await loadVaults();
      activeVaultIdState.set(null);
    } catch (err) {
      error = err instanceof Error ? err.message : String(err);
    }
  }
</script>

<div class="h-full flex flex-col p-6">
  <!-- Header -->
  <div class="flex items-center justify-between mb-6">
    <div>
      <h2 class="text-2xl font-semibold text-foreground">Vaults</h2>
      <p class="text-sm text-muted-foreground mt-1">
        Manage your encrypted SSH credential vaults
      </p>
    </div>
    <div class="flex gap-2">
      <Button
        variant="ghost"
        onclick={handleSyncAll}
        disabled={isSyncing}
        class="flex items-center gap-2"
      >
        <RefreshCw size={16} class={isSyncing ? "animate-spin" : ""} />
        Sync All
      </Button>
      <Button
        variant="primary"
        onclick={() => createVaultDialogState.set(true)}
        class="flex items-center gap-2"
      >
        <Plus size={16} />
        Create Vault
      </Button>
    </div>
  </div>

  <!-- Error Display -->
  {#if error}
    <div class="mb-4 p-3 rounded-lg bg-red-500/10 border border-red-500/30 text-red-400 text-sm flex items-start gap-2">
      <AlertCircle size={16} class="mt-0.5 flex-shrink-0" />
      <span>{error}</span>
    </div>
  {/if}

  <!-- Loading State -->
  {#if isLoading}
    <div class="flex items-center justify-center h-64">
      <RefreshCw size={24} class="animate-spin text-muted-foreground" />
    </div>
  {:else if vaultsState.value.length === 0}
    <!-- Empty State -->
    <div class="flex flex-col items-center justify-center h-64 text-center">
      <Database size={48} class="text-muted-foreground mb-4" />
      <h3 class="text-lg font-medium text-foreground mb-2">No vaults yet</h3>
      <p class="text-sm text-muted-foreground mb-4 max-w-sm">
        Create your first vault to securely store SSH credentials and sync them across devices
      </p>
      <Button
        variant="primary"
        onclick={() => createVaultDialogState.set(true)}
        class="flex items-center gap-2"
      >
        <Plus size={16} />
        Create Your First Vault
      </Button>
    </div>
  {:else}
    <!-- Vault List -->
    <div class="flex-1 overflow-y-auto space-y-3">
      {#each vaultsState.value as vault (vault.id)}
        <div
          class="w-full p-4 rounded-lg border border-border bg-background/50 hover:bg-background/80 transition-colors text-left cursor-pointer"
          class:ring-2={activeVaultIdState.value === vault.id}
          class:ring-primary={activeVaultIdState.value === vault.id}
          role="button"
          tabindex="0"
          onclick={() => handleSelectVault(vault)}
          onkeydown={(e) => e.key === 'Enter' && handleSelectVault(vault)}
        >
          <div class="flex items-start justify-between">
            <div class="flex items-start gap-3 flex-1">
              <div class="p-2 rounded-lg bg-primary/10">
                <svelte:component this={getStorageIcon(vault.sourceType)} size={20} class="text-primary" />
              </div>
              <div class="flex-1 min-w-0">
                <h3 class="font-medium text-foreground truncate flex items-center gap-2">
                  {vault.name}
                  {#if vault.isUnlocked}
                    <Unlock size={14} class="text-green-400" />
                  {:else}
                    <Lock size={14} class="text-muted-foreground" />
                  {/if}
                </h3>
                <div class="flex items-center gap-2 mt-1 text-xs text-muted-foreground">
                  <span>{getStorageLabel(vault.sourceType)}</span>
                  {#if vault.isUnlocked}
                    <span>•</span>
                    <span class="text-green-400">Unlocked</span>
                  {:else}
                    <span>•</span>
                    <span>Locked</span>
                  {/if}
                </div>
              </div>
            </div>

            <!-- Actions -->
            <div class="flex items-center gap-2 ml-4">
              {#if vault.sourceType === "cloud"}
                <button
                  onclick={(e) => { e.stopPropagation(); handleSyncVault(vault.id); }}
                  class="p-2 rounded-lg hover:bg-secondary/60 transition-colors text-foreground"
                  title="Sync vault"
                >
                  <RefreshCw size={16} />
                </button>
              {/if}
              {#if vault.isUnlocked && activeVaultIdState.value === vault.id}
                <button
                  onclick={(e) => { e.stopPropagation(); handleLockVault(); }}
                  class="p-2 rounded-lg hover:bg-yellow-500/20 transition-colors text-yellow-400"
                  title="Lock vault"
                >
                  <Lock size={16} />
                </button>
              {/if}
              <button
                onclick={(e) => { e.stopPropagation(); handleDeleteVault(vault.id); }}
                class="p-2 rounded-lg hover:bg-red-500/20 transition-colors text-red-400"
                title="Delete vault"
              >
                <Trash2 size={16} />
              </button>
            </div>
          </div>
        </div>
      {/each}
    </div>
  {/if}
</div>
