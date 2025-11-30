<script lang="ts">
  import Input from "../../components/ui/Input.svelte";
  import { parseSSHConnectionString } from "../../lib/ssh-service";
  import { getContext, onMount } from "svelte";
  import { getActiveWorkspace } from "../../states/workspace.svelte";
  import { getVaultHosts } from "../../lib/vault-service";
  import type { Host } from "../../types/vault";
  import { Server, Plus } from "@lucide/svelte";
  import Button from "../../components/ui/Button.svelte";

  // Get the parent layout context for creating new tabs
  const createNewTerminalTab = getContext<(connectionInfo?: any) => void>('createNewTerminalTab');
  const openCreateVaultDialog = getContext<() => void>('openCreateVaultDialog');

  let connectionInput = $state("");
  let hosts = $state<Host[]>([]);
  let isLoadingHosts = $state(false);
  let vaultPassword = $state("");
  let needsPassword = $state(false);

  async function loadHosts() {
    const activeWorkspace = getActiveWorkspace();
    if (!activeWorkspace?.vaultId) {
      hosts = [];
      return;
    }

    if (!vaultPassword) {
      needsPassword = true;
      return;
    }

    try {
      isLoadingHosts = true;
      needsPassword = false;
      hosts = await getVaultHosts(activeWorkspace.vaultId, vaultPassword);
    } catch (error) {
      console.error("Failed to load hosts:", error);
      needsPassword = true;
    } finally {
      isLoadingHosts = false;
    }
  }

  onMount(() => {
    loadHosts();
  });

  /**
   * Handle input field Enter key
   */
  function handleKeyDown(e: KeyboardEvent) {
    if (e.key === "Enter") {
      handleQuickConnect();
    }
  }

  /**
   * Parse input and create a new tab with connection details
   */
  function handleQuickConnect() {
    const trimmed = connectionInput.trim();
    if (!trimmed) return;

    const parsed = parseSSHConnectionString(trimmed);

    if (!parsed) {
      // TODO: Show error toast
      console.error("Invalid connection string. Use format: user@host[:port]");
      return;
    }

    // Create new terminal tab in "awaiting-password" state
    createNewTerminalTab({
      username: parsed.username,
      hostname: parsed.hostname,
      port: parsed.port,
      awaitingPassword: true,
    });

    // Reset input
    connectionInput = "";
  }

  function connectToHost(host: Host) {
    createNewTerminalTab({
      username: host.username,
      hostname: host.hostname,
      port: host.port,
      awaitingPassword: true,
    });
  }
</script>

<div class="relative h-full p-4">
  <Input
    bind:value={connectionInput}
    placeholder="Search or enter host to quick connect (e.g., user@host)"
    class="mb-4"
    onkeydown={handleKeyDown}
  />

  {#if getActiveWorkspace()?.vaultId}
    {#if needsPassword}
      <div class="mb-6 p-4 rounded-lg bg-blue-500/10 border border-blue-500/30">
        <h3 class="text-sm font-medium text-blue-400 mb-2">Unlock Vault</h3>
        <p class="text-xs text-muted-foreground mb-3">
          Enter your vault password to view saved hosts
        </p>
        <div class="flex gap-2">
          <Input
            type="password"
            bind:value={vaultPassword}
            placeholder="Vault password"
            class="flex-1"
            onkeydown={(e) => {
              if (e.key === 'Enter') loadHosts();
            }}
          />
          <Button variant="primary" onclick={loadHosts}>
            Unlock
          </Button>
        </div>
      </div>
    {:else if isLoadingHosts}
      <div class="flex items-center justify-center h-32">
        <div class="text-muted-foreground">Loading hosts...</div>
      </div>
    {:else if hosts.length > 0}
      <div class="mb-6">
        <h2 class="text-xl font-semibold mb-4">Saved Hosts</h2>
        <div class="grid grid-cols-1 md:grid-cols-2 lg:grid-cols-3 gap-3">
          {#each hosts as host (host.id)}
            <button
              onclick={() => connectToHost(host)}
              class="p-4 rounded-lg border border-border bg-background/50 hover:bg-background/80 hover:border-primary/50 transition-all text-left group"
            >
              <div class="flex items-start gap-3">
                <div class="p-2 rounded-lg bg-primary/10 group-hover:bg-primary/20 transition-colors">
                  <Server size={20} class="text-primary" />
                </div>
                <div class="flex-1 min-w-0">
                  <h3 class="font-medium text-foreground truncate">{host.name}</h3>
                  <p class="text-sm text-muted-foreground truncate">
                    {host.username ? `${host.username}@` : ''}{host.hostname}:{host.port}
                  </p>
                </div>
              </div>
            </button>
          {/each}
        </div>
      </div>
    {/if}
  {:else}
    <div class="flex flex-col items-center justify-center h-64 text-center">
      <Server size={48} class="text-muted-foreground mb-4" />
      <h3 class="text-lg font-medium text-foreground mb-2">No vault selected</h3>
      <p class="text-sm text-muted-foreground mb-4 max-w-sm">
        Create or select a vault to save and manage your SSH hosts
      </p>
      <Button
        variant="primary"
        onclick={openCreateVaultDialog}
        class="flex items-center gap-2"
      >
        <Plus size={16} />
        Create Vault
      </Button>
    </div>
  {/if}

  <h2 class="text-xl font-semibold mt-6 mb-4">Recent connections</h2>
  <div class="text-muted-foreground text-sm">No recent connections</div>
</div>

<style>
  @keyframes pulse-slow {
    0%,
    100% {
      opacity: 0.3;
      transform: scale(1);
    }
    50% {
      opacity: 0.6;
      transform: scale(1.05);
    }
  }

  @keyframes pulse-slow-delayed {
    0%,
    100% {
      opacity: 0.2;
      transform: scale(1);
    }
    50% {
      opacity: 0.5;
      transform: scale(1.08);
    }
  }

  .animate-pulse-slow {
    animation: pulse-slow 8s ease-in-out infinite;
  }

  .animate-pulse-slow-delayed {
    animation: pulse-slow-delayed 10s ease-in-out infinite 2s;
  }
</style>
