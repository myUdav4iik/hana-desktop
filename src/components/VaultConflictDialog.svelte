<script lang="ts">
  import { X, AlertCircle, Cloud, HardDrive } from "@lucide/svelte";
  import Button from "./ui/Button.svelte";
  import Input from "./ui/Input.svelte";
  import { resolveVaultConflict } from "../states/vault.svelte";
  import type { VaultState, ConflictStrategy } from "../types/vault";
  import { cn } from "$lib/utils";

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

      await resolveVaultConflict(
        vault.id,
        selectedStrategy,
        selectedStrategy === "auto-merge" ? password : undefined
      );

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

        <div class="p-4 rounded-lg bg-yellow-500/5 border border-yellow-500/20">
          <p class="text-sm text-foreground mb-2">
            This vault has been modified on another device while you had local changes.
          </p>
          <p class="text-xs text-muted-foreground">
            Choose how to resolve this conflict:
          </p>
        </div>

        <!-- Strategy Options -->
        <div class="space-y-3">
          <!-- Keep Remote -->
          <label
            class={cn("flex items-start gap-3 p-4 rounded-lg border transition-all cursor-pointer", 
              selectedStrategy === "keep-remote" && "border-primary bg-primary/5",
              selectedStrategy !== "keep-remote" && "border-border"
            )}
          >
            <input
              type="radio"
              name="strategy"
              value="keep-remote"
              bind:group={selectedStrategy}
              class="mt-1"
            />
            <div class="flex-1">
              <div class="flex items-center gap-2 mb-1">
                <Cloud size={16} class="text-blue-400" />
                <span class="font-medium text-foreground">Keep Remote Version</span>
              </div>
              <p class="text-xs text-muted-foreground">
                Discard your local changes and use the version from the cloud
              </p>
            </div>
          </label>

          <!-- Keep Local -->
          <label
            class={cn("flex items-start gap-3 p-4 rounded-lg border transition-all cursor-pointer", selectedStrategy === "keep-local" && "border-primary bg-primary/5",
              selectedStrategy !== "keep-local" && "border-border"
            )}
          >
            <input
              type="radio"
              name="strategy"
              value="keep-local"
              bind:group={selectedStrategy}
              class="mt-1"
            />
            <div class="flex-1">
              <div class="flex items-center gap-2 mb-1">
                <HardDrive size={16} class="text-green-400" />
                <span class="font-medium text-foreground">Keep Local Version</span>
              </div>
              <p class="text-xs text-muted-foreground">
                Overwrite the cloud version with your local changes
              </p>
            </div>
          </label>

          <!-- Auto Merge (Disabled for now) -->
          <label
            class="flex items-start gap-3 p-4 rounded-lg border border-border opacity-50 cursor-not-allowed"
          >
            <input
              type="radio"
              name="strategy"
              value="auto-merge"
              disabled
              class="mt-1"
            />
            <div class="flex-1">
              <div class="flex items-center gap-2 mb-1">
                <AlertCircle size={16} class="text-purple-400" />
                <span class="font-medium text-foreground">Auto Merge</span>
                <span class="text-xs px-2 py-0.5 rounded bg-secondary text-muted-foreground">
                  Coming soon
                </span>
              </div>
              <p class="text-xs text-muted-foreground">
                Automatically merge both versions (requires vault password)
              </p>
            </div>
          </label>
        </div>

        {#if selectedStrategy === "auto-merge"}
          <div class="space-y-2">
            <label for="mergePassword" class="text-sm font-medium text-foreground">
              Vault Password (required for merge)
            </label>
            <Input
              id="mergePassword"
              type="password"
              bind:value={password}
              placeholder="Enter vault password"
              disabled={isResolving}
              onkeydown={handleKeyDown}
            />
          </div>
        {/if}

        <div class="p-3 rounded-lg bg-blue-500/5 border border-blue-500/20">
          <p class="text-xs text-muted-foreground">
            <strong class="text-foreground">Tip:</strong> To avoid conflicts in the future, ensure
            you sync before making changes or use auto-sync.
          </p>
        </div>
      </div>

      <!-- Footer -->
      <div class="flex items-center justify-end gap-3 p-6 border-t border-border">
        <Button
          variant="ghost"
          onclick={onClose}
          disabled={isResolving}
        >
          Cancel
        </Button>
        <Button
          variant="primary"
          onclick={handleResolve}
          disabled={isResolving || (selectedStrategy === "auto-merge" && !password.trim())}
        >
          {isResolving ? "Resolving..." : "Resolve Conflict"}
        </Button>
      </div>
    </div>
  </div>
{/if}
