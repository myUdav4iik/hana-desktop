<script lang="ts">
  import { Cloud, CloudOff, RefreshCw, AlertCircle } from "@lucide/svelte";
  import { vaultState } from "../states/vault.svelte";

  // Compute overall sync status
  const overallStatus = $derived(() => {
    if (vaultState.isSyncing) return "syncing";

    const hasConflicts = vaultState.vaults.some(v => v.syncStatus === "conflict");
    if (hasConflicts) return "conflict";

    const hasErrors = vaultState.vaults.some(v => v.syncStatus === "error");
    if (hasErrors) return "error";

    const cloudVaults = vaultState.vaults.filter(v => v.storageType === "cloud");
    if (cloudVaults.length === 0) return "none";

    return "idle";
  });

  function getStatusColor(status: string) {
    switch (status) {
      case "syncing":
        return "text-blue-400";
      case "conflict":
        return "text-yellow-400";
      case "error":
        return "text-red-400";
      case "idle":
        return "text-green-400";
      case "none":
        return "text-muted-foreground";
      default:
        return "text-muted-foreground";
    }
  }

  function getStatusIcon(status: string) {
    switch (status) {
      case "syncing":
        return RefreshCw;
      case "conflict":
      case "error":
        return AlertCircle;
      case "idle":
        return Cloud;
      case "none":
        return CloudOff;
      default:
        return Cloud;
    }
  }

  function getStatusText(status: string) {
    switch (status) {
      case "syncing":
        return "Syncing vaults...";
      case "conflict":
        return "Sync conflict";
      case "error":
        return "Sync error";
      case "idle":
        return "Vaults synced";
      case "none":
        return "No cloud vaults";
      default:
        return "";
    }
  }
</script>

<div class="flex items-center gap-2 px-3 py-1.5 rounded-lg bg-background/50 border border-border">
  {@const status = overallStatus()}
  {@const Icon = getStatusIcon(status)}

  <Icon
    size={14}
    class="{getStatusColor(status)} {status === 'syncing' ? 'animate-spin' : ''}"
  />

  <span class="text-xs {getStatusColor(status)}">
    {getStatusText(status)}
  </span>

  {#if vaultState.vaults.length > 0}
    <span class="text-xs text-muted-foreground ml-1">
      ({vaultState.vaults.length})
    </span>
  {/if}
</div>
