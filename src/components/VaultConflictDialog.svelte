<script lang="ts">
  import { X, AlertCircle, Cloud, HardDrive } from "@lucide/svelte";
  import Button from "./ui/Button.svelte";
  import Input from "./ui/Input.svelte";
  import { cn } from "$lib/utils";

  // Mock types
  interface VaultState {
    id: string;
    name: string;
    storageType: 'local' | 'cloud' | 'self-hosted';
    syncStatus: 'idle' | 'syncing' | 'conflict' | 'error';
  }
  
  type ConflictStrategy = "keep-local" | "keep-remote" | "auto-merge";

  interface Props {
    isOpen: boolean;
    vault: VaultState;
    onClose: () => void;
    onResolved: () => void;
  }

  let { isOpen, vault, onClose, onResolved }: Props = $props();

  let selectedStrategy = $state<ConflictStrategy>("keep-remote");
  let password = $state("");
  let isResolving = $state(false);
  let error = $state<string | null>(null);

  async function handleResolve() {
    if (isResolving) return;

    try {
      isResolving = true;
      error = null;

      // Mock resolve
      console.log("Resolve conflict", { vaultId: vault.id, selectedStrategy });

      onResolved();
      onClose();
    } catch (err) {
      error = err instanceof Error ? err.message : "Failed to resolve conflict";
    } finally {
      isResolving = false;
    }
  }

  function handleKeyDown(e: KeyboardEvent) {
    if (e.key === "Escape") {
      onClose();
    }
  }

  // Reset form when dialog opens
  $effect(() => {
    if (isOpen) {
      selectedStrategy = "keep-remote";
      password = "";
      error = null;
      isResolving = false;
    }
  });
</script>

{#if isOpen}
  <!-- Backdrop -->
  <div
    class="fixed inset-0 bg-black/60 backdrop-blur-sm z-50 flex items-center justify-center"
    onclick={onClose}
  >
    <!-- Dialog -->
    <div
      class="bg-background border border-border rounded-2xl shadow-2xl w-full max-w-lg mx-4"
      onclick={(e) => e.stopPropagation()}
    >
      <!-- Header -->
      <div class="flex items-center justify-between p-6 border-b border-border">
        <div class="flex items-center gap-3">
          <div class="p-2 rounded-lg bg-yellow-500/10">
            <AlertCircle size={20} class="text-yellow-400" />
          </div>
          <div>
            <h2 class="text-xl font-semibold text-foreground">Resolve Sync Conflict</h2>
            <p class="text-sm text-muted-foreground mt-1">
              {vault.name}
            </p>
          </div>
        </div>
        <button
          onclick={onClose}
          class="h-8 w-8 rounded-lg hover:bg-secondary/60 transition-colors flex items-center justify-center text-foreground"
        >
          <X size={18} />
        </button>
      </div>

      <!-- Content -->
      <div class="p-6 space-y-4">
        {#if error}
          <div class="p-3 rounded-lg bg-red-500/10 border border-red-500/30 text-red-400 text-sm">
            {error}
          </div>
        {/if}

        <div class="p-4 rounded-lg bg-secondary/30 border border-border">
          <p class="text-sm text-foreground">
            This vault has been modified on another device since your last sync.
            Please choose how you want to resolve this conflict.
          </p>
        </div>

        <div class="space-y-3">
          <button
            class={cn(
              "w-full p-4 rounded-lg border text-left transition-all",
              selectedStrategy === "keep-remote"
                ? "bg-primary/10 border-primary ring-1 ring-primary"
                : "bg-background border-border hover:bg-secondary/30"
            )}
            onclick={() => selectedStrategy = "keep-remote"}
          >
            <div class="flex items-center gap-3 mb-1">
              <Cloud size={18} class={selectedStrategy === "keep-remote" ? "text-primary" : "text-muted-foreground"} />
              <span class="font-medium text-foreground">Keep Cloud Version</span>
            </div>
            <p class="text-xs text-muted-foreground ml-7">
              Discard local changes and use the version from the cloud.
            </p>
          </button>

          <button
            class={cn(
              "w-full p-4 rounded-lg border text-left transition-all",
              selectedStrategy === "keep-local"
                ? "bg-primary/10 border-primary ring-1 ring-primary"
                : "bg-background border-border hover:bg-secondary/30"
            )}
            onclick={() => selectedStrategy = "keep-local"}
          >
            <div class="flex items-center gap-3 mb-1">
              <HardDrive size={18} class={selectedStrategy === "keep-local" ? "text-primary" : "text-muted-foreground"} />
              <span class="font-medium text-foreground">Keep Local Version</span>
            </div>
            <p class="text-xs text-muted-foreground ml-7">
              Overwrite the cloud version with your local changes.
            </p>
          </button>
        </div>
      </div>

      <!-- Footer -->
      <div class="p-6 border-t border-border flex justify-end gap-3">
        <Button variant="ghost" onclick={onClose} disabled={isResolving}>
          Cancel
        </Button>
        <Button variant="primary" onclick={handleResolve} disabled={isResolving}>
          {isResolving ? "Resolving..." : "Resolve Conflict"}
        </Button>
      </div>
    </div>
  </div>
{/if}
