<script lang="ts">
  import { FolderOpen, Eye, EyeOff } from "@lucide/svelte";
  import Button from "./ui/Button.svelte";
  import Input from "./ui/Input.svelte";
  import Dialog from "./ui/Dialog.svelte";
  import Checkbox from "./ui/Checkbox.svelte";
  import { createVault, listVaults } from "$lib/vaults";
  import { createVaultDialogState } from "../states/misc.svelte";
  import { vaultsState, activeVaultIdState } from "../states/vaults.svelte";
  import { open as openDialog } from "@tauri-apps/plugin-dialog";

  let vaultName = $state("");
  let password = $state("");
  let confirmPassword = $state("");
  let showPassword = $state(false);
  let storageType = $state<"Cloud" | "Local" | "SyncServer">("Local");
  let localPath = $state("");
  let savePassword = $state(true);
  let isSubmitting = $state(false);
  let error = $state<string | null>(null);

  function onClose() {
    createVaultDialogState.set(false);
  }

  async function handleBrowseFolder() {
    try {
      const selected = await openDialog({
        directory: true,
        multiple: false,
        title: "Select folder for vault file",
      });
      
      if (selected && typeof selected === 'string') {
        localPath = selected;
      }
    } catch (err) {
      console.error("Failed to open folder dialog:", err);
    }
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

    if (storageType === "Local" && !localPath) {
      error = "Please select a folder for the vault file";
      return;
    }

    try {
      isSubmitting = true;
      error = null;

      const config = storageType === "Local" ? { path: localPath } : undefined;
      const newVault = await createVault(vaultName.trim(), password, storageType, config, savePassword);
      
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

  async function handleLoadFromFile() {
    try {
      isSubmitting = true;
      error = null;

      const selected = await openDialog({
        filters: [{ name: "Hana Vault", extensions: ["hev"] }],
        multiple: false,
        title: "Select vault file to import",
      });

      if (!selected || typeof selected !== 'string') {
        isSubmitting = false;
        return;
      }

      // TODO: Implement vault import from file
      // This would need a backend command to register an existing vault file
      console.log("Import vault from:", selected);
      error = "Vault import is not yet implemented";
    } catch (err) {
      error = err instanceof Error ? err.message : "Failed to load vault";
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
    password = "";
    confirmPassword = "";
    localPath = "";
    showPassword = false;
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
          <option value="Local">Local File</option>
          <option value="Cloud">Cloud (Auto-sync)</option>
          <option value="SyncServer" disabled>Self-hosted (Coming soon)</option>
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

      {#if storageType === "Local"}
        <div class="space-y-2">
          <label for="localPath" class="text-sm font-medium text-foreground">
            Save Location
          </label>
          <div class="flex gap-2">
            <Input
              id="localPath"
              type="text"
              bind:value={localPath}
              placeholder="Select folder..."
              disabled={isSubmitting}
              class="flex-1"
            />
            <Button
              variant="secondary"
              onclick={handleBrowseFolder}
              disabled={isSubmitting}
              class="shrink-0"
            >
              <FolderOpen size={16} />
            </Button>
          </div>
          <p class="text-xs text-muted-foreground">
            Vault file will be saved as <span class="font-mono text-foreground">{vaultName || 'VaultName'}.hev</span>
          </p>
        </div>
      {/if}

      <div class="space-y-2">
        <label for="password" class="text-sm font-medium text-foreground">
          Master Password
        </label>
        <div class="relative">
          <Input
            id="password"
            type={showPassword ? "text" : "password"}
            bind:value={password}
            placeholder="Enter master password"
            disabled={isSubmitting}
            onkeydown={handleKeyDown}
            class="pr-10"
          />
          <button
            type="button"
            class="absolute right-3 top-1/2 -translate-y-1/2 text-muted-foreground hover:text-foreground transition-colors"
            onclick={() => showPassword = !showPassword}
          >
            {#if showPassword}
              <EyeOff size={18} />
            {:else}
              <Eye size={18} />
            {/if}
          </button>
        </div>
      </div>

      <div class="space-y-2">
        <label for="confirmPassword" class="text-sm font-medium text-foreground">
          Confirm Password
        </label>
        <div class="relative">
          <Input
            id="confirmPassword"
            type={showPassword ? "text" : "password"}
            bind:value={confirmPassword}
            placeholder="Confirm master password"
            disabled={isSubmitting}
            onkeydown={handleKeyDown}
            class="pr-10"
          />
        </div>
      </div>

      <div class="flex items-center gap-2">
        <Checkbox id="savePassword" bind:checked={savePassword} />
        <label for="savePassword" class="text-sm text-muted-foreground cursor-pointer">
          Save to KeyStore for auto-unlock
        </label>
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
            disabled={isSubmitting || !vaultName.trim() || !password.trim() || !confirmPassword.trim() || storageType === "SyncServer" || (storageType === "Local" && !localPath)}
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
