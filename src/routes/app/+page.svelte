<script lang="ts">
  import Input from "../../components/ui/Input.svelte";
  import { parseSSHConnectionString } from "../../lib/ssh-service";
  import { getContext } from "svelte";

  // Get the parent layout context for creating new tabs
  const createNewTerminalTab = getContext<(connectionInfo?: any) => void>('createNewTerminalTab');

  let connectionInput = $state("");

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
</script>

<div class="relative h-full p-4">
  <Input
    bind:value={connectionInput}
    placeholder="Search or enter host to quick connect (e.g., user@host)"
    class="mb-4"
    onkeydown={handleKeyDown}
  />
  <h1 class="text-2xl font-semibold">Recent connections</h1>
  <div class="flex"></div>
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
