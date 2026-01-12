<script lang="ts">
  import Input from "../../components/ui/Input.svelte";
  import { parseSSHConnectionString } from "../../lib/ssh-service";
  import { getContext } from "svelte";
  import { fade } from "svelte/transition";
  import { Server, Plus, Lock, RefreshCw, Loader2, Terminal, Usb } from "@lucide/svelte";
  import Button from "../../components/ui/Button.svelte";
  import { createVaultDialogState } from "../../states/misc.svelte";
  import { hostsState, vaultsState, activeVaultIdState, vaultUnlockDialogState, vaultInitializingState } from "../../states/vaults.svelte";
  import type { Host } from "$lib/vaults";
  import AddHostDialog from "../../components/hosts/AddHostDialog.svelte";

  // Get the parent layout context for creating new tabs
  const createNewTerminalTab = getContext<(connectionInfo?: any) => void>('createNewTerminalTab');
  const createLocalTerminalTab = getContext<() => void>('createLocalTerminalTab');
  const createSerialTab = getContext<() => void>('createSerialTab');

  let connectionInput = $state("");
  let filteredHosts = $derived(() => {
    const search = connectionInput.toLowerCase().trim();
    if (!search) return hostsState.value;
    
    return hostsState.value.filter(host => 
      host.name.toLowerCase().includes(search) ||
      host.hostname.toLowerCase().includes(search) ||
      (host.username && host.username.toLowerCase().includes(search))
    );
  });

  function isVaultUnlocked(): boolean {
    if (activeVaultIdState.value === null) return false;
    const vault = vaultsState.value.find(v => v.id === activeVaultIdState.value);
    return vault?.isUnlocked ?? false;
  }

  function getActiveVault() {
    if (activeVaultIdState.value === null) return null;
    return vaultsState.value.find(v => v.id === activeVaultIdState.value);
  }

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
      username: host.username || "root",
      hostname: host.hostname,
      port: host.port,
      awaitingPassword: true,
    });
  }

  function handleUnlockVault() {
    const vault = getActiveVault();
    if (vault) {
      vaultUnlockDialogState.open(vault);
    }
  }

  // Fun loading messages
  const loadingMessages = [
    "Fetching your hosts...",
    "Warming up the servers...",
    "Unlocking your vault...",
    "Untangling the network cables...",
    "Dusting off the SSH keys...",
    "Almost there...",
    "zzz... Just kidding, loading your hosts!",
  ];

  function getRandomLoadingMessage(): string {
    return loadingMessages[Math.floor(Math.random() * loadingMessages.length)];
  }

  let currentLoadingMessage = $state(getRandomLoadingMessage());
  
  // Update loading message when loading state changes
  $effect(() => {
    if (hostsState.isLoading) {
      currentLoadingMessage = getRandomLoadingMessage();
    }
  });
</script>

<div class="relative h-full p-4">
  <div class="flex gap-2 mb-4">
    <Button
      variant="ghost"
      size="sm"
      onclick={() => createLocalTerminalTab?.()}
      class="flex items-center gap-1.5 px-2"
      title="Open local terminal"
    >
      <Terminal size={16} />
      <span class="text-xs">Terminal</span>
    </Button>
    <Button
      variant="ghost"
      size="sm"
      onclick={() => createSerialTab?.()}
      class="flex items-center gap-1.5 px-2"
      title="Open serial connection"
    >
      <Usb size={16} />
      <span class="text-xs">Serial</span>
    </Button>
    <Input
      bind:value={connectionInput}
      placeholder="Search or enter host to quick connect (e.g., user@host)"
      class="flex-1"
      onkeydown={handleKeyDown}
    />
  </div>
  
  {#if vaultInitializingState.value || hostsState.isLoading}
    <!-- Loading (shown during startup initialization or vault switch) -->
    <div class="absolute inset-0 flex flex-col items-center justify-center" in:fade={{ duration: 150 }} out:fade={{ duration: 100 }}>
      <Loader2 size={32} class="animate-spin text-primary mb-3" />
      <p class="text-sm text-muted-foreground">{currentLoadingMessage}</p>
    </div>
  {:else if !getActiveVault()}
    <!-- No vault selected -->
    <div class="flex flex-col items-center justify-center h-64 text-center">
      <Lock size={48} class="text-muted-foreground mb-4" />
      <h3 class="text-lg font-medium text-foreground mb-2">No Vault Selected</h3>
      <p class="text-sm text-muted-foreground mb-4 max-w-sm">
        Create or select a vault to manage your SSH hosts and credentials
      </p>
      <Button
        variant="primary"
        onclick={() => createVaultDialogState.set(true)}
        class="flex items-center gap-2"
      >
        <Plus size={16} />
        Create Vault
      </Button>
    </div>
  {:else if !isVaultUnlocked()}
    <!-- Vault locked -->
    <div class="flex flex-col items-center justify-center h-64 text-center">
      <Lock size={48} class="text-yellow-400 mb-4" />
      <h3 class="text-lg font-medium text-foreground mb-2">Vault Locked</h3>
      <p class="text-sm text-muted-foreground mb-4 max-w-sm">
        Unlock your vault to access your SSH hosts
      </p>
      <Button
        variant="primary"
        onclick={handleUnlockVault}
        class="flex items-center gap-2"
      >
        <Lock size={16} />
        Unlock Vault
      </Button>
    </div>
  {:else if hostsState.error}
    <!-- Error -->
    <div class="flex flex-col items-center justify-center h-64 text-center">
      <p class="text-red-400 mb-4">{hostsState.error}</p>
    </div>
  {:else}
    <div class="grid grid-cols-1 md:grid-cols-2 lg:grid-cols-3 gap-4" in:fade={{ duration: 150, delay: 50 }}>
      {#each filteredHosts() as host (host.id)}
        <button
          class="p-4 rounded-lg border border-border bg-background/50 hover:bg-background/80 transition-colors text-left group"
          onclick={() => connectToHost(host)}
        >
          <div class="flex items-center gap-3 mb-2">
            <div class="p-2 rounded-lg bg-primary/10 text-primary group-hover:bg-primary/20 transition-colors">
              <Server size={20} />
            </div>
            <div>
              <h3 class="font-medium text-foreground">{host.name}</h3>
              <p class="text-xs text-muted-foreground">
                {host.username || "root"}@{host.hostname}{host.port !== 22 ? `:${host.port}` : ""}
              </p>
            </div>
          </div>
        </button>
      {/each}
      
      {#if filteredHosts().length === 0 && hostsState.value.length > 0}
        <div class="col-span-full text-center py-8 text-muted-foreground">
          No hosts match your search
        </div>
      {:else if hostsState.value.length === 0}
        <div class="col-span-full flex flex-col items-center justify-center py-8 text-center">
          <Server size={32} class="text-muted-foreground mb-3" />
          <p class="text-muted-foreground mb-2">No hosts in this vault yet</p>
          <p class="text-xs text-muted-foreground">Add a host or use quick connect above</p>
        </div>
      {/if}
    </div>
  {/if}
</div>

<AddHostDialog />