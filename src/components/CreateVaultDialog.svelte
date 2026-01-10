<script lang="ts">
  import { X, FolderOpen } from "@lucide/svelte";
  import Button from "./ui/Button.svelte";
  import Input from "./ui/Input.svelte";
  import Dialog from "./ui/Dialog.svelte";
  import { createVault } from "$lib/vaults";
  import { createVaultDialogState } from "../states/misc.svelte";

  interface Props {
    isOpen: boolean;
    onClose: () => void;
  }

  let vaultName = $state("");
  let password = $state("");
  let confirmPassword = $state("");
  let storageType = $state<"Cloud" | "Local" | "SyncServer">("Cloud");
  let isSubmitting = $state(false);
  let error = $state<string | null>(null);

  function onClose() {
    createVaultDialogState.set(false);
  }

  async function handleSubmit() {
    if (!vaultName.trim() || !password.trim() || isSubmitting) return;

    if (password !== confirmPassword) {
      error = "Passwords do not match";
      return;
    }

    if (password.length < 8) {
      error = "Password must be at least 8 characters";
      return;
    }

    try {
      isSubmitting = true;
      error = null;

      console.log('create vault')
      await createVault(vaultName.trim(), password, storageType);
      
      // Reset form and close
      vaultName = "";
      password = "";
      confirmPassword = "";
      onClose();
    } catch (err) {
      error = err instanceof Error ? err.message : "Failed to create vault";
      console.log(err);
    } finally {
      isSubmitting = false;
    }
  }

  async function handleLoadFromFile() {
    try {
      isSubmitting = true;
      error = null;

      // Mock load
      console.log("Load vault from file");

      // Reset and close
      vaultName = "";
      password = "";
      confirmPassword = "";
      onClose();
    } catch (err) {
      error = err instanceof Error ? err.message : "Failed to load vault";
    } finally {
      isSubmitting = false;
    }
  }

  function handleKeyDown(e: KeyboardEvent) {
    if (e.key === "Enter") {
      handleSubmit();
    } else if (e.key === "Escape") {
      onClose();
    }
  }

  // Reset form when dialog opens
  $effect(() => {
    if (createVaultDialogState.value) {
      vaultName = "";
      password = "";
      confirmPassword = "";
      error = null;
      isSubmitting = false;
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
          <option value="Cloud">Cloud (Auto-sync)</option>
          <option value="Local">Local File</option>
          <option value="SyncServer">Self-hosted (Coming soon)</option>
        </select>
        <p class="text-xs text-muted-foreground">
          {#if storageType === "Cloud"}
            Vault will be synced automatically with your Hana account
          {:else if storageType === "Local"}
            Vault will be stored as a local encrypted file
          {:else}
            Connect to your own sync server (not yet available)
          {/if}
        </p>
      </div>

      <div class="space-y-2">
        <label for="password" class="text-sm font-medium text-foreground">
          Master Password
        </label>
        <Input
          id="password"
          type="password"
          bind:value={password}
          placeholder="Enter master password"
          disabled={isSubmitting}
          onkeydown={handleKeyDown}
        />
      </div>

      <div class="space-y-2">
        <label for="confirmPassword" class="text-sm font-medium text-foreground">
          Confirm Password
        </label>
        <Input
          id="confirmPassword"
          type="password"
          bind:value={confirmPassword}
          placeholder="Confirm master password"
          disabled={isSubmitting}
          onkeydown={handleKeyDown}
        />
      </div>

      <p class="text-xs text-muted-foreground">
        Your master password encrypts the vault. Keep it safe - it cannot be recovered if lost.
      </p>
    </div>

    {#snippet footer()}
      <div class="flex flex-col gap-3 w-full">
        <div class="flex items-center justify-end gap-3">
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
            disabled={isSubmitting || !vaultName.trim() || !password.trim() || !confirmPassword.trim() || storageType === "SyncServer"}
          >
            {isSubmitting ? "Creating..." : "Create Vault"}
          </Button>
        </div>

        <div class="border-t border-border pt-3">
          <Button
            variant="ghost"
            onclick={handleLoadFromFile}
            disabled={isSubmitting}
            class="w-full flex items-center justify-center gap-2"
          >
            <FolderOpen size={16} />
            Load Existing Vault from File
          </Button>
        </div>
      </div>
    {/snippet}
  </Dialog>

<style>
</style>
