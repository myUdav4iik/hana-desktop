<script lang="ts">
  import { Lock, Eye, EyeOff } from "@lucide/svelte";
  import Button from "./ui/Button.svelte";
  import Input from "./ui/Input.svelte";
  import Dialog from "./ui/Dialog.svelte";
  import Checkbox from "./ui/Checkbox.svelte";
  import { selectVault } from "$lib/vaults";
  import type { VaultMetadata } from "$lib/vaults";

  interface Props {
    vault: VaultMetadata | null;
    onSuccess: () => void;
    onCancel: () => void;
  }

  let { vault, onSuccess, onCancel }: Props = $props();

  let password = $state("");
  let showPassword = $state(false);
  let savePassword = $state(true);
  let isSubmitting = $state(false);
  let error = $state<string | null>(null);

  let isOpen = $derived(vault !== null);

  async function handleSubmit() {
    if (!password.trim() || isSubmitting || !vault) return;

    try {
      isSubmitting = true;
      error = null;

      await selectVault(vault.id, password, savePassword);
      
      // Reset form
      password = "";
      onSuccess();
    } catch (err) {
      error = err instanceof Error ? err.message : String(err);
      if (error.includes("Invalid password") || error.includes("decrypt")) {
        error = "Incorrect password. Please try again.";
      }
    } finally {
      isSubmitting = false;
    }
  }

  function handleKeyDown(e: KeyboardEvent) {
    if (e.key === "Enter") {
      handleSubmit();
    } else if (e.key === "Escape") {
      handleClose();
    }
  }

  function handleClose() {
    password = "";
    error = null;
    onCancel();
  }

  // Reset form when vault changes
  $effect(() => {
    if (vault) {
      password = "";
      error = null;
      isSubmitting = false;
    }
  });
</script>

<Dialog bind:open={isOpen} title="Unlock Vault" onclose={handleClose}>
  <div class="space-y-4">
    <div class="flex items-center gap-3 p-3 rounded-lg bg-primary/10 border border-primary/20">
      <div class="p-2 rounded-lg bg-primary/20">
        <Lock size={20} class="text-primary" />
      </div>
      <div>
        <p class="font-medium text-foreground">{vault?.name}</p>
        <p class="text-xs text-muted-foreground capitalize">
          {vault?.sourceType === 'local' ? 'Local File' : vault?.sourceType === 'cloud' ? 'Hana Cloud' : 'Sync Server'}
        </p>
      </div>
    </div>

    {#if error}
      <div class="p-3 rounded-lg bg-red-500/10 border border-red-500/30 text-red-400 text-sm">
        {error}
      </div>
    {/if}

    <div class="space-y-2">
      <label for="vaultPassword" class="text-sm font-medium text-foreground">
        Master Password
      </label>
      <div class="relative">
        <Input
          id="vaultPassword"
          type={showPassword ? "text" : "password"}
          bind:value={password}
          placeholder="Enter vault password"
          disabled={isSubmitting}
          onkeydown={handleKeyDown}
          autofocus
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

    <div class="flex items-center gap-2">
      <Checkbox id="savePassword" bind:checked={savePassword} />
      <label for="savePassword" class="text-sm text-muted-foreground cursor-pointer">
        Remember in KeyStore for auto-unlock
      </label>
    </div>
  </div>

  {#snippet footer()}
    <div class="flex items-center justify-end gap-3 w-full">
      <Button
        variant="ghost"
        onclick={handleClose}
        disabled={isSubmitting}
      >
        Cancel
      </Button>
      <Button
        variant="primary"
        onclick={handleSubmit}
        disabled={isSubmitting || !password.trim()}
      >
        {isSubmitting ? "Unlocking..." : "Unlock"}
      </Button>
    </div>
  {/snippet}
</Dialog>
