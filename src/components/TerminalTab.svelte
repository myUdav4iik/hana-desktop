<script lang="ts">
  import type { Tab } from "../types/tab";
  import { Terminal } from "@xterm/xterm";
  import { FitAddon } from "@xterm/addon-fit";
  import "@xterm/xterm/css/xterm.css";
  import { onMount, onDestroy } from "svelte";
  import {
    sendTerminalInput,
    resizeTerminal,
    listenToSSHEvents,
    closeTerminalSession,
    disconnectSSH,
    quickConnectSSH,
    type SSHEvent,
  } from "../lib/ssh-service";
  import { invoke } from "@tauri-apps/api/core";
  import type { UnlistenFn } from "@tauri-apps/api/event";
  import Input from "./ui/Input.svelte";
  import Button from "./ui/Button.svelte";

  interface Props {
    tab: Tab;
    onUpdateTabState: (tabId: string, newState: any) => void;
  }

  let { tab, onUpdateTabState }: Props = $props();

  let terminalElement: HTMLDivElement;
  let terminal: Terminal | null = null;
  let fitAddon: FitAddon | null = null;
  let unlistenSSH: UnlistenFn | null = null;

  // Password input state
  let password = $state("");
  let connectionError = $state<string | null>(null);

  /**
   * Initialize xterm.js terminal when component mounts and connection is established
   */
  onMount(async () => {
    // If we have a connection, set up the terminal
    if (tab.internalState?.isConnected && tab.internalState.connectionId) {
      await initializeTerminal();
    }

    // Listen to SSH events
    unlistenSSH = await listenToSSHEvents(handleSSHEvent);
  });

  /**
   * Clean up terminal and SSH connection on component destroy
   */
  onDestroy(async () => {
    if (terminal) {
      terminal.dispose();
    }
    if (unlistenSSH) {
      unlistenSSH();
    }

    // Clean up SSH connection if exists
    if (tab.internalState?.connectionId && tab.internalState?.terminalId) {
      try {
        await closeTerminalSession(
          tab.internalState.connectionId,
          tab.internalState.terminalId
        );
        await disconnectSSH(tab.internalState.connectionId);
      } catch (error) {
        console.error("Error closing terminal session:", error);
      }
    }
  });

  /**
   * Initialize xterm.js terminal and wire it up to SSH
   */
  async function initializeTerminal() {
    if (!terminalElement || terminal) return;

    // Create terminal instance
    terminal = new Terminal({
      cursorBlink: true,
      fontFamily: "'JetBrains Mono', monospace",
      fontSize: 14,
      theme: {
        background: "#1f1f1f",
        foreground: "#ffffff",
        cursor: "#ffffff",
        cursorAccent: "#000000",
        selectionBackground: "rgba(255, 255, 255, 0.3)",
      },
      allowProposedApi: true,
    });

    // Create fit addon
    fitAddon = new FitAddon();
    terminal.loadAddon(fitAddon);

    // Open terminal in the DOM
    terminal.open(terminalElement);

    // Fit terminal to container
    fitAddon.fit();

    // Send initial resize to backend
    if (tab.internalState?.connectionId && tab.internalState?.terminalId) {
      await resizeTerminal(
        tab.internalState.connectionId,
        tab.internalState.terminalId,
        terminal.cols,
        terminal.rows
      );
    }

    // Handle terminal input (user typing)
    terminal.onData(async (data) => {
      if (tab.internalState?.connectionId && tab.internalState?.terminalId) {
        try {
          await sendTerminalInput(
            tab.internalState.connectionId,
            tab.internalState.terminalId,
            data
          );
        } catch (error) {
          console.error("Error sending terminal input:", error);
        }
      }
    });

    // Handle terminal resize
    terminal.onResize(async ({ cols, rows }) => {
      if (tab.internalState?.connectionId && tab.internalState?.terminalId) {
        try {
          await resizeTerminal(
            tab.internalState.connectionId,
            tab.internalState.terminalId,
            cols,
            rows
          );
        } catch (error) {
          console.error("Error resizing terminal:", error);
        }
      }
    });

    // Handle window resize
    const resizeObserver = new ResizeObserver(() => {
      if (fitAddon && terminal) {
        fitAddon.fit();
      }
    });
    resizeObserver.observe(terminalElement);
  }

  /**
   * Handle SSH events from the backend
   */
  function handleSSHEvent(event: SSHEvent) {
    // Only handle events for this terminal session
    if (event.connectionId !== tab.internalState?.connectionId) return;

    // For Data events, also check terminalId to avoid duplication across tabs
    if (event.eventType === "Data" && event.terminalId !== tab.internalState?.terminalId) return;

    switch (event.eventType) {
      case "Data":
        // Write data to terminal
        if (terminal && event.data) {
          terminal.write(event.data);
          
          // Feed output to AI agent for tool use
          if (tab.internalState?.terminalId) {
            invoke("feed_agent_terminal_output", {
              terminalId: tab.internalState.terminalId,
              output: event.data,
            }).catch(() => {
              // Silently ignore errors - agent might not be active
            });
          }
        }
        break;

      case "Error":
        // Show error in terminal
        if (terminal && event.error) {
          terminal.write(`\r\n\x1b[31mError: ${event.error}\x1b[0m\r\n`);
        }
        break;

      case "Disconnected":
        // Update tab state
        onUpdateTabState(tab.id, {
          currentView: "host-list",
          connectedHost: null,
          isConnected: false,
          connectionId: undefined,
          terminalId: undefined,
        });
        break;
    }
  }

  /**
   * Watch for connection state changes and initialize terminal
   */
  $effect(() => {
    if (
      tab.internalState?.isConnected &&
      tab.internalState.connectionId &&
      !terminal &&
      terminalElement
    ) {
      initializeTerminal();
    }
  });

  /**
   * Handle password submission and initiate SSH connection
   */
  async function handlePasswordSubmit() {
    if (!password.trim() || !tab.internalState?.username || !tab.internalState?.hostname) return;

    connectionError = null;

    // Update state to connecting
    onUpdateTabState(tab.id, {
      currentView: "connecting",
    });

    try {
      const { connectionId, terminalId } = await quickConnectSSH(
        tab.internalState.username,
        tab.internalState.hostname,
        tab.internalState.port || 22,
        password
      );

      // Update tab state to connected
      onUpdateTabState(tab.id, {
        currentView: "terminal",
        connectedHost: `${tab.internalState.username}@${tab.internalState.hostname}`,
        isConnected: true,
        connectionId,
        terminalId,
      });

      // Clear password
      password = "";
    } catch (error) {
      console.error("SSH connection failed:", error);
      connectionError = String(error);

      // Go back to password input
      onUpdateTabState(tab.id, {
        currentView: "awaiting-password",
        error: String(error),
      });
    }
  }

  /**
   * Handle Enter key in password input
   */
  function handleKeyDown(e: KeyboardEvent) {
    if (e.key === "Enter") {
      handlePasswordSubmit();
    }
  }

  /**
   * Reset password field when view changes to awaiting-password
   */
  $effect(() => {
    if (tab.internalState?.currentView === "awaiting-password") {
      password = "";
      connectionError = tab.internalState.error || null;
    }
  });
</script>

<div class="h-full">
  {#if tab.internalState?.currentView === "host-list"}
    <!-- Host list view -->
    <div class="h-full flex flex-col items-center justify-center p-8">
      <div class="text-center space-y-6 max-w-md">
        <div class="space-y-2">
          <h2 class="text-2xl font-light text-foreground">No Connection</h2>
          <p class="text-muted-foreground">
            Use the quick connect input in the Home tab to connect to a host
          </p>
        </div>
      </div>
    </div>
  {:else if tab.internalState?.currentView === "awaiting-password"}
    <!-- Password input view (centered in tab) -->
    <div class="h-full flex flex-col items-center justify-center p-8 bg-background">
      <div class="w-full max-w-md space-y-6">
        <div class="text-center space-y-2">
          <h2 class="text-xl font-semibold text-foreground">SSH Authentication</h2>
          <p class="text-sm text-muted-foreground">
            {tab.internalState.username}@{tab.internalState.hostname}{tab.internalState.port !== 22 ? `:${tab.internalState.port}` : ""}
          </p>
        </div>

        <div class="space-y-4">
          <div class="space-y-2">
            <label for="password" class="text-sm font-medium text-foreground">
              Password
            </label>
            <Input
              id="password"
              type="password"
              bind:value={password}
              placeholder="Enter your password"
              onkeydown={handleKeyDown}
              autofocus
            />
          </div>

          {#if connectionError}
            <div class="p-3 bg-red-500/10 border border-red-500/30 rounded-lg">
              <p class="text-sm text-red-400">
                {connectionError}
              </p>
            </div>
          {/if}

          <p class="text-xs text-muted-foreground">
            Your password is securely transmitted and not stored.
          </p>

          <Button
            variant="primary"
            onclick={handlePasswordSubmit}
            disabled={!password.trim()}
            class="w-full"
          >
            Connect
          </Button>
        </div>
      </div>
    </div>
  {:else if tab.internalState?.currentView === "connecting"}
    <!-- Connecting view -->
    <div class="h-full flex flex-col items-center justify-center p-8 bg-background">
      <div class="text-center space-y-4">
        <div class="animate-spin rounded-full h-12 w-12 border-b-2 border-primary mx-auto"></div>
        <div class="space-y-2">
          <h2 class="text-xl font-semibold text-foreground">Connecting...</h2>
          <p class="text-sm text-muted-foreground">
            {tab.internalState.username}@{tab.internalState.hostname}{tab.internalState.port !== 22 ? `:${tab.internalState.port}` : ""}
          </p>
        </div>
      </div>
    </div>
  {:else if tab.internalState?.currentView === "terminal"}
    <!-- Terminal view -->
    <div class="h-full flex flex-col bg-background">
      <!-- Terminal header -->
      <div
        class="flex items-center justify-between px-4 py-2 bg-secondary/30 border-b border-border"
      >
        <div class="flex items-center gap-3">
          <div
            class="w-2 h-2 rounded-full {tab.internalState.isConnected
              ? 'bg-green-400'
              : 'bg-red-400'}"
          ></div>
          <span class="text-foreground text-sm font-medium">
            {tab.internalState.username}@{tab.internalState.hostname}{tab.internalState
              .port !== 22
              ? `:${tab.internalState.port}`
              : ""}
          </span>
        </div>
      </div>

      <!-- Terminal content -->
      <div bind:this={terminalElement} class="flex-1 overflow-hidden"></div>
    </div>
  {/if}
</div>
