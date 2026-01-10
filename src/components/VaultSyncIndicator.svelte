<script lang="ts">
  import { Cloud, CloudOff, RefreshCw, AlertCircle } from "@lucide/svelte";

  // Mock state
  let syncStatus = $state<"idle" | "syncing" | "conflict" | "error" | "none">("idle");
  let vaultCount = $state(2);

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

{#snippet content()}
  {@const Icon = getStatusIcon(syncStatus)}
  <Icon
    size={14}
    class="{getStatusColor(syncStatus)} {syncStatus === 'syncing' ? 'animate-spin' : ''}"
  />

  <span class="text-xs {getStatusColor(syncStatus)}">
    {getStatusText(syncStatus)}
  </span>

  {#if vaultCount > 0}
    <span class="text-xs text-muted-foreground ml-1">
      ({vaultCount})
    </span>
  {/if}
{/snippet}

<div class="flex items-center gap-2 px-3 py-1.5 rounded-lg bg-background/50 border border-border">
  {@render content()}
</div>
