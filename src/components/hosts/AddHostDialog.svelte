<script lang="ts">
  import Button from "../ui/Button.svelte";
  import Dialog from "../ui/Dialog.svelte";
  import Input from "../ui/Input.svelte";
  import { addHost, getHosts, type CreateHostInput } from "$lib/vaults";
  import { addHostDialogState } from "../../states/misc.svelte";

  let name = $state("");
  let hostname = $state("");
  let port = $state("22");
  let username = $state("");
  let startupCommand = $state("");
  let isSubmitting = $state(false);
  let error = $state<string | null>(null);

  // Callback to refresh hosts list after adding
  let { onHostAdded = () => {} }: { onHostAdded?: () => void } = $props();

  function onClose() {
    addHostDialogState.set(false);
  }

  async function handleSubmit() {
    if (!name.trim() || !hostname.trim() || isSubmitting) return;

    const portNum = parseInt(port, 10);
    if (isNaN(portNum) || portNum < 1 || portNum > 65535) {
      error = "Port must be a number between 1 and 65535";
      return;
    }

    try {
      isSubmitting = true;
      error = null;

      const input: CreateHostInput = {
        name: name.trim(),
        hostname: hostname.trim(),
        port: portNum,
        username: username.trim() || undefined,
        startupCommand: startupCommand.trim() || undefined,
      };

      await addHost(input);
      
      // Notify parent to refresh hosts
      onHostAdded();
      
      // Reset form and close
      resetForm();
      onClose();
    } catch (err) {
      error = err instanceof Error ? err.message : String(err);
      console.error("Failed to add host:", err);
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
    name = "";
    hostname = "";
    port = "22";
    username = "";
    startupCommand = "";
    error = null;
    isSubmitting = false;
  }

  // Reset form when dialog opens
  $effect(() => {
    if (addHostDialogState.value) {
      resetForm();
    }
  });
</script>

<Dialog bind:open={addHostDialogState.value} title="Add New Host" onclose={onClose}>
  <div class="space-y-4">
    <p class="text-sm text-muted-foreground -mt-2 mb-4">
      Add a new SSH host to connect to
    </p>

    {#if error}
      <div class="p-3 rounded-lg bg-red-500/10 border border-red-500/30 text-red-400 text-sm">
        {error}
      </div>
    {/if}

    <div class="space-y-2">
      <label for="hostName" class="text-sm font-medium text-foreground">
        Name
      </label>
      <Input
        id="hostName"
        type="text"
        bind:value={name}
        placeholder="My Server"
        disabled={isSubmitting}
        onkeydown={handleKeyDown}
        autofocus
      />
      <p class="text-xs text-muted-foreground">
        A friendly name to identify this host
      </p>
    </div>

    <div class="space-y-2">
      <label for="hostname" class="text-sm font-medium text-foreground">
        Hostname
      </label>
      <Input
        id="hostname"
        type="text"
        bind:value={hostname}
        placeholder="example.com or 192.168.1.1"
        disabled={isSubmitting}
        onkeydown={handleKeyDown}
      />
    </div>

    <div class="grid grid-cols-2 gap-4">
      <div class="space-y-2">
        <label for="port" class="text-sm font-medium text-foreground">
          Port
        </label>
        <Input
          id="port"
          type="text"
          bind:value={port}
          placeholder="22"
          disabled={isSubmitting}
          onkeydown={handleKeyDown}
        />
      </div>

      <div class="space-y-2">
        <label for="username" class="text-sm font-medium text-foreground">
          Username <span class="text-muted-foreground font-normal">(optional)</span>
        </label>
        <Input
          id="username"
          type="text"
          bind:value={username}
          placeholder="root"
          disabled={isSubmitting}
          onkeydown={handleKeyDown}
        />
      </div>
    </div>

    <div class="space-y-2">
      <label for="startupCommand" class="text-sm font-medium text-foreground">
        Startup Command <span class="text-muted-foreground font-normal">(optional)</span>
      </label>
      <Input
        id="startupCommand"
        type="text"
        bind:value={startupCommand}
        placeholder="cd /var/www && bash"
        disabled={isSubmitting}
        onkeydown={handleKeyDown}
      />
      <p class="text-xs text-muted-foreground">
        Command to run after connecting
      </p>
    </div>
  </div>

  {#snippet footer()}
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
        disabled={isSubmitting || !name.trim() || !hostname.trim()}
      >
        {isSubmitting ? "Adding..." : "Add Host"}
      </Button>
    </div>
  {/snippet}
</Dialog>