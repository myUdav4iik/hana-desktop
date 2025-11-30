<script lang="ts">
  import { X, FolderOpen } from "@lucide/svelte";
  import Button from "./ui/Button.svelte";
  import Input from "./ui/Input.svelte";
  import { createVault, loadVaultFromFile } from "../states/vault.svelte";
  import { addWorkspace, switchWorkspace } from "../states/workspace.svelte";
  import type { VaultStorageType } from "../types/vault";
  import type { Workspace, WorkspaceSourceType } from "../types/workspace";
  import { open, save } from '@tauri-apps/plugin-dialog';

  interface Props {
    isOpen: boolean;
    onClose: () => void;
  }

  let { isOpen, onClose }: Props = $props();

  let vaultName = $state("");
  let password = $state("");
  let confirmPassword = $state("");
  let storageType = $state<VaultStorageType>("cloud");
  let isSubmitting = $state(false);
  let error = $state<string | null>(null);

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

      let vaultId: string;
      let filePath: string | null = null;

      if (storageType === "local") {
        // Open file picker for local vault
        const selectedPath = await save({
          filters: [{
            name: 'Hana Encrypted Vault (.hev)',
            extensions: ['hev']
          }],
          defaultPath: `${vaultName}.hev`
        });

        if (!selectedPath) {
          isSubmitting = false;
          return;
        }

        filePath = selectedPath as string;
        vaultId = await createVault(vaultName, password, storageType, filePath);
      } else {12345678
        vaultId = await createVault(vaultName, password, storageType);
      }

      // Create a workspace for this vault
      const workspace: Workspace = {
        id: vaultId,
        name: vaultName,
        sourceType: storageType as WorkspaceSourceType,
        vaultId: vaultId,
        color: "#3b82f6",
        lastAccessed: Date.now(),
        syncStatus: storageType === "cloud" ? "synced" : undefined,
        config: storageType === "local"
          ? { type: "local", path: filePath || "" }
          : { type: storageType, endpoint: "https://hanassh.com" }
      };

      await addWorkspace(workspace);
      await switchWorkspace(vaultId);

      // Reset form and close
      vaultName = "";
      password = "";
      confirmPassword = "";
      onClose();
    } catch (err) {
      error = err instanceof Error ? err.message : "Failed to create vault";
    } finally {
      isSubmitting = false;
    }
  }

  async function handleLoadFromFile() {
    try {
      isSubmitting = true;
      error = null;

      const selectedPath = await open({
        filters: [{
          name: 'Hana Encrypted Vault (.hev)',
          extensions: ['hev']
        }]
      });

      if (!selectedPath) {
        isSubmitting = false;
        return;
      }

      if (!password.trim()) {
        error = "Password is required";
        isSubmitting = false;
        return;
      }

      const filePath = selectedPath as string;
      const vaultId = await loadVaultFromFile(filePath, password);

      // Create a workspace for this vault
      const vaultFileName = filePath.split(/[/\\]/).pop()?.replace('.hev', '') || 'Vault';
      const workspace: Workspace = {
        id: vaultId,
        name: vaultFileName,
        sourceType: "local",
        vaultId: vaultId,
        color: "#10b981",
        lastAccessed: Date.now(),
        config: { type: "local", path: filePath }
      };

      await addWorkspace(workspace);
      await switchWorkspace(vaultId);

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
    if (isOpen) {
      vaultName = "";
      password = "";
      confirmPassword = "";
      error = null;
      isSubmitting = false;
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
      class="bg-background border border-border rounded-2xl shadow-2xl w-full max-w-md max-h-9/10 overflow-y-auto mx-4"
      onclick={(e) => e.stopPropagation()}
    >
      <!-- Header -->
      <div class="flex items-center justify-between p-6 border-b border-border">
        <div>
          <h2 class="text-xl font-semibold text-foreground">Create Vault</h2>
          <p class="text-sm text-muted-foreground mt-1">
            Store your SSH credentials securely
          </p>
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
            <option value="cloud">Cloud (Auto-sync)</option>
            <option value="local">Local File</option>
            <option value="self-hosted">Self-hosted (Coming soon)</option>
          </select>
          <p class="text-xs text-muted-foreground">
            {#if storageType === "cloud"}
              Vault will be synced automatically with your Hana account
            {:else if storageType === "local"}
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

      <!-- Footer -->
      <div class="flex flex-col gap-3 p-6 border-t border-border">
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
            disabled={isSubmitting || !vaultName.trim() || !password.trim() || !confirmPassword.trim() || storageType === "self-hosted"}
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
    </div>
  </div>
{/if}
