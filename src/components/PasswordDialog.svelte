<script lang="ts">
  import { X } from "@lucide/svelte";
  import Button from "./ui/Button.svelte";
  import Input from "./ui/Input.svelte";

  interface Props {
    isOpen: boolean;
    username: string;
    hostname: string;
    port: number;
    onSubmit: (password: string) => void;
    onCancel: () => void;
  }

  let { isOpen, username, hostname, port, onSubmit, onCancel }: Props = $props();

  let password = $state("");
  let isSubmitting = $state(false);

  function handleSubmit() {
    if (!password.trim() || isSubmitting) return;
    isSubmitting = true;
    onSubmit(password);
  }

  function handleKeyDown(e: KeyboardEvent) {
    if (e.key === "Enter") {
      handleSubmit();
    } else if (e.key === "Escape") {
      onCancel();
    }
  }

  // Reset password when dialog opens
  $effect(() => {
    if (isOpen) {
      password = "";
      isSubmitting = false;
    }
  });
</script>

{#if isOpen}
  <!-- Backdrop -->
  <div
    class="fixed inset-0 bg-black/60 backdrop-blur-sm z-50 flex items-center justify-center"
    onclick={onCancel}
  >
    <!-- Dialog -->
    <div
      class="bg-background border border-border rounded-2xl shadow-2xl w-full max-w-md mx-4"
      onclick={(e) => e.stopPropagation()}
    >
      <!-- Header -->
      <div class="flex items-center justify-between p-6 border-b border-border">
        <div>
          <h2 class="text-xl font-semibold text-foreground">SSH Authentication</h2>
          <p class="text-sm text-muted-foreground mt-1">
            {username}@{hostname}{port !== 22 ? `:${port}` : ""}
          </p>
        </div>
        <button
          onclick={onCancel}
          class="h-8 w-8 rounded-lg hover:bg-secondary/60 transition-colors flex items-center justify-center text-foreground"
        >
          <X size={18} />
        </button>
      </div>

      <!-- Content -->
      <div class="p-6 space-y-4">
        <div class="space-y-2">
          <label for="password" class="text-sm font-medium text-foreground">
            Password
          </label>
          <Input
            id="password"
            type="password"
            bind:value={password}
            placeholder="Enter your password"
            disabled={isSubmitting}
            onkeydown={handleKeyDown}
            autofocus
          />
        </div>

        <p class="text-xs text-muted-foreground">
          Your password is securely transmitted and not stored.
        </p>
      </div>

      <!-- Footer -->
      <div class="flex items-center justify-end gap-3 p-6 border-t border-border">
        <Button
          variant="ghost"
          onclick={onCancel}
          disabled={isSubmitting}
        >
          Cancel
        </Button>
        <Button
          variant="primary"
          onclick={handleSubmit}
          disabled={!password.trim() || isSubmitting}
        >
          {isSubmitting ? "Connecting..." : "Connect"}
        </Button>
      </div>
    </div>
  </div>
{/if}
