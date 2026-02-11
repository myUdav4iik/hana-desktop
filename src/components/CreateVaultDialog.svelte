<script lang="ts">
  import { FolderOpen } from "@lucide/svelte";
  import Button from "./ui/Button.svelte";
  import Input from "./ui/Input.svelte";
  import Dialog from "./ui/Dialog.svelte";
  import { createVault, listVaults } from "$lib/vaults";
  import { createVaultDialogState } from "../states/misc.svelte";
  import { vaultsState, activeVaultIdState } from "../states/vaults.svelte";

  let vaultName = $state("");
  let storageType = $state<"Cloud" | "Local" | "SyncServer">("Local");
  let isSubmitting = $state(false);
  let error = $state<string | null>(null);

  function onClose() {
    createVaultDialogState.set(false);
  }

  async function handleSubmit() {
    if (!vaultName.trim() || isSubmitting) return;

    try {
      isSubmitting = true;
      error = null;

      const newVault = await createVault(vaultName.trim(), storageType);
      
      // Refresh vault list
      const vaults = await listVaults();
      vaultsState.set(vaults);
      
      // Select the new vault
      activeVaultIdState.set(newVault.id);
      
      // Reset form and close
      resetForm();
      onClose();
    } catch (err) {
      error = err instanceof Error ? err.message : String(err);
      console.error("Failed to create vault:", err);
    } finally {
      isSubmitting = false;
    }
  }

  function handleKeyDown(e: KeyboardEvent) {
    if (e.key === "Enter" && !e.shiftKey) {
      handleSubmit();
    } else if (e.key === "Escape") {
      onClose();
    }
  }

  function resetForm() {
    vaultName = "";
    error = null;
    isSubmitting = false;
  }

  // Reset form when dialog opens
  $effect(() => {
    if (createVaultDialogState.value) {
      resetForm();
    }
  });
</script>

<Dialog bind:open={createVaultDialogState.value} title="Create Vault" onclose={onClose}>
  <div class="space-y-4">
    <p class="text-sm text-muted-foreground -mt-2 mb-4">
      Store your SSH credentials securely
    </p>

      {#if error}
        <div class="p-3 rounded-lg bg-red-500/10 border border-red-500/30 text-red-400 text-sm">
          {error}
        </div>
      {/if}

      <div class="space-y-2">
        <label for="vaultName" class="text-sm font-medium text-foreground">
          Vault Name
        </label>
        <Input
          id="vaultName"
          type="text"
          bind:value={vaultName}
          placeholder="My SSH Vault"
          disabled={isSubmitting}
          autofocus
          onkeydown={handleKeyDown}
        />
      </div>

      <div class="space-y-2">
        <label for="storageType" class="text-sm font-medium text-foreground">
          Storage Type
        </label>
        <select
          id="storageType"
          bind:value={storageType}
          disabled={isSubmitting}
          class="w-full px-3 py-2 rounded-lg bg-background border border-border text-foreground text-sm focus:outline-none focus:ring-2 focus:ring-primary"
        >
          <option value="Local">Local</option>
          <option value="Cloud">Cloud (Auto-sync)</option>
          <option value="SyncServer" disabled>Self-hosted (Coming soon)</option>
        </select>
        <p class="text-xs text-muted-foreground">
          {#if storageType === "Cloud"}
            Vault will be synced automatically with your Hana account
          {:else if storageType === "Local"}
            Vault data is stored locally in the app database
          {:else}
            Connect to your own sync server (not yet available)
          {/if}
        </p>
      </div>

      <p class="text-xs text-muted-foreground">
        Sensitive data like passwords and private keys are encrypted at rest.
      </p>
    </div>

    {#snippet footer()}
      <div class="flex items-center justify-end gap-3 w-full">
        <Button
          variant="ghost"
          onclick={onClose}
          disabled={isSubmitting}
        >
          Cancel
        </Button>
        <Button
          variant="primary"
          onclick={handleSubmit}
          disabled={isSubmitting || !vaultName.trim() || storageType === "SyncServer"}
        >
          {isSubmitting ? "Creating..." : "Create Vault"}
        </Button>
      </div>
    {/snippet}
  </Dialog>

<style>
</style>
