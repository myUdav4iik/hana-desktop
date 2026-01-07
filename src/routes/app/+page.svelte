<script lang="ts">
  import Input from "../../components/ui/Input.svelte";
  import { parseSSHConnectionString } from "../../lib/ssh-service";
  import { getContext, onMount } from "svelte";
  import { Server, Plus } from "@lucide/svelte";
  import Button from "../../components/ui/Button.svelte";

  // Get the parent layout context for creating new tabs
  const createNewTerminalTab = getContext<(connectionInfo?: any) => void>('createNewTerminalTab');
  const openCreateVaultDialog = getContext<() => void>('openCreateVaultDialog');

  let connectionInput = $state("");
  
  // Mock hosts for UI
  interface Host {
    id: string;
    name: string;
    username: string;
    hostname: string;
    port: number;
  }
  
  let hosts = $state<Host[]>([
    { id: "1", name: "Production Server", username: "admin", hostname: "prod.example.com", port: 22 },
    { id: "2", name: "Staging Server", username: "dev", hostname: "staging.example.com", port: 2222 }
  ]);
  let isLoadingHosts = $state(false);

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
  
  <div class="grid grid-cols-1 md:grid-cols-2 lg:grid-cols-3 gap-4">
    {#each hosts as host}
      <button
        class="p-4 rounded-lg border border-border bg-background/50 hover:bg-background/80 transition-colors text-left group"
        onmouseup={(e) => {
          connectToHost(host);
        }}
      >
        <div class="flex items-center gap-3 mb-2">
          <div class="p-2 rounded-lg bg-primary/10 text-primary group-hover:bg-primary/20 transition-colors">
            <Server size={20} />
          </div>
          <div>
            <h3 class="font-medium text-foreground">{host.name}</h3>
            <p class="text-xs text-muted-foreground">{host.username}@{host.hostname}</p>
          </div>
        </div>
      </button>
    {/each}
    
    <button
      class="p-4 rounded-lg border border-dashed border-border hover:border-primary/50 hover:bg-primary/5 transition-colors flex flex-col items-center justify-center gap-2 text-muted-foreground hover:text-primary"
      onclick={() => openCreateVaultDialog()}
    >
      <Plus size={24} />
      <span class="text-sm font-medium">Add New Host</span>
    </button>
  </div>
</div>
