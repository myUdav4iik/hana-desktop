<script lang="ts">
  import { Database, Cloud, HardDrive, Plus, RefreshCw, Trash2, AlertCircle } from "@lucide/svelte";
  import Button from "./ui/Button.svelte";
  import CreateVaultDialog from "./CreateVaultDialog.svelte";
  import VaultConflictDialog from "./VaultConflictDialog.svelte";
  import { vaultState, deleteVault, syncVault, syncCloudVaults, loadVaults } from "../states/vault.svelte";
  import type { VaultState } from "../types/vault";

  let showCreateDialog = $state(false);
  let conflictVault = $state<VaultState | null>(null);
  let isSyncing = $state(false);

  function getStorageIcon(storageType: string) {
    switch (storageType) {
      case "cloud":
        return Cloud;
      case "local":
        return HardDrive;
      case "self-hosted":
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
      case "self-hosted":
        return "Self-hosted";
      default:
        return storageType;
    }
  }

  function getSyncStatusBadge(status: string) {
    switch (status) {
      case "syncing":
        return "bg-blue-500/20 text-blue-400 border-blue-500/30";
      case "conflict":
        return "bg-yellow-500/20 text-yellow-400 border-yellow-500/30";
      case "error":
        return "bg-red-500/20 text-red-400 border-red-500/30";
      case "idle":
      default:
        return "bg-green-500/20 text-green-400 border-green-500/30";
    }
  }

  async function handleSyncVault(vaultId: string) {
    try {
      const result = await syncVault(vaultId);
      if (result === "conflict") {
        const vault = vaultState.vaults.find(v => v.id === vaultId);
        if (vault) {
          conflictVault = vault;
        }
      }
    } catch (error) {
      console.error("Failed to sync vault:", error);
    }
  }

  async function handleSyncAll() {
    try {
      isSyncing = true;
      await syncCloudVaults();
      await loadVaults();
    } catch (error) {
      console.error("Failed to sync vaults:", error);
    } finally {
      isSyncing = false;
    }
  }

  async function handleDeleteVault(vaultId: string) {
    const vault = vaultState.vaults.find(v => v.id === vaultId);
    if (!vault) return;

    const confirmed = confirm(`Are you sure you want to delete vault "${vault.name}"?`);
    if (!confirmed) return;

    try {
      await deleteVault(vaultId);
    } catch (error) {
      console.error("Failed to delete vault:", error);
      alert("Failed to delete vault: " + (error instanceof Error ? error.message : error));
    }
  }

  function handleConflictResolved() {
    conflictVault = null;
    loadVaults();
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
        disabled={isSyncing || vaultState.isSyncing}
        class="flex items-center gap-2"
      >
        <RefreshCw size={16} class={isSyncing || vaultState.isSyncing ? "animate-spin" : ""} />
        Sync All
      </Button>
      <Button
        variant="primary"
        onclick={() => showCreateDialog = true}
        class="flex items-center gap-2"
      >
        <Plus size={16} />
        Create Vault
      </Button>
    </div>
  </div>

  <!-- Error Display -->
  {#if vaultState.error}
    <div class="mb-4 p-3 rounded-lg bg-red-500/10 border border-red-500/30 text-red-400 text-sm flex items-start gap-2">
      <AlertCircle size={16} class="mt-0.5 flex-shrink-0" />
      <span>{vaultState.error}</span>
    </div>
  {/if}

  <!-- Loading State -->
  {#if vaultState.isLoading}
    <div class="flex items-center justify-center h-64">
      <RefreshCw size={24} class="animate-spin text-muted-foreground" />
    </div>
  {:else if vaultState.vaults.length === 0}
    <!-- Empty State -->
    <div class="flex flex-col items-center justify-center h-64 text-center">
      <Database size={48} class="text-muted-foreground mb-4" />
      <h3 class="text-lg font-medium text-foreground mb-2">No vaults yet</h3>
      <p class="text-sm text-muted-foreground mb-4 max-w-sm">
        Create your first vault to securely store SSH credentials and sync them across devices
      </p>
      <Button
        variant="primary"
        onclick={() => showCreateDialog = true}
        class="flex items-center gap-2"
      >
        <Plus size={16} />
        Create Your First Vault
      </Button>
    </div>
  {:else}
    <!-- Vault List -->
    <div class="flex-1 overflow-y-auto space-y-3">
      {#each vaultState.vaults as vault (vault.id)}
        <div
          class="p-4 rounded-lg border border-border bg-background/50 hover:bg-background/80 transition-colors"
          class:ring-2={vaultState.activeVaultId === vault.id}
          class:ring-primary={vaultState.activeVaultId === vault.id}
        >
          <div class="flex items-start justify-between">
            <div class="flex items-start gap-3 flex-1">
              <div class="p-2 rounded-lg bg-primary/10">
                <svelte:component this={getStorageIcon(vault.storageType)} size={20} class="text-primary" />
              </div>
              <div class="flex-1 min-w-0">
                <h3 class="font-medium text-foreground truncate">{vault.name}</h3>
                <div class="flex items-center gap-2 mt-1 text-xs text-muted-foreground">
                  <span>{getStorageLabel(vault.storageType)}</span>
                  {#if vault.secretsCount !== undefined}
                    <span>•</span>
                    <span>{vault.secretsCount} credentials</span>
                  {/if}
                  {#if vault.isDirty}
                    <span>•</span>
                    <span class="text-yellow-400">Unsaved changes</span>
                  {/if}
                </div>
                <div class="mt-2">
                  <span
                    class="inline-flex items-center px-2 py-1 rounded text-xs border {getSyncStatusBadge(vault.syncStatus)}"
                  >
                    {#if vault.syncStatus === "syncing"}
                      <RefreshCw size={12} class="mr-1 animate-spin" />
                      Syncing...
                    {:else if vault.syncStatus === "conflict"}
                      <AlertCircle size={12} class="mr-1" />
                      Conflict
                    {:else if vault.syncStatus === "error"}
                      <AlertCircle size={12} class="mr-1" />
                      Error
                    {:else}
                      Synced
                    {/if}
                  </span>
                </div>
              </div>
            </div>

            <!-- Actions -->
            <div class="flex items-center gap-2 ml-4">
              {#if vault.storageType === "cloud" && vault.syncStatus !== "syncing"}
                <button
                  onclick={() => handleSyncVault(vault.id)}
                  class="p-2 rounded-lg hover:bg-secondary/60 transition-colors text-foreground"
                  title="Sync vault"
                >
                  <RefreshCw size={16} />
                </button>
              {/if}
              <button
                onclick={() => handleDeleteVault(vault.id)}
                class="p-2 rounded-lg hover:bg-red-500/20 transition-colors text-red-400"
                title="Delete vault"
              >
                <Trash2 size={16} />
              </button>
            </div>
          </div>

          {#if vault.syncStatus === "conflict"}
            <div class="mt-3 p-3 rounded-lg bg-yellow-500/10 border border-yellow-500/30 text-yellow-400 text-sm">
              <div class="flex items-center gap-2 mb-2">
                <AlertCircle size={14} />
                <span class="font-medium">Sync Conflict Detected</span>
              </div>
              <p class="text-xs mb-2">
                This vault has been modified on another device. Please resolve the conflict.
              </p>
              <Button
                variant="ghost"
                onclick={() => conflictVault = vault}
                class="text-xs h-7"
              >
                Resolve Conflict
              </Button>
            </div>
          {/if}
        </div>
      {/each}
    </div>
  {/if}
</div>

<!-- Dialogs -->
<CreateVaultDialog
  isOpen={showCreateDialog}
  onClose={() => showCreateDialog = false}
/>

{#if conflictVault}
  <VaultConflictDialog
    isOpen={true}
    vault={conflictVault}
    onClose={() => conflictVault = null}
    onResolved={handleConflictResolved}
  />
{/if}
