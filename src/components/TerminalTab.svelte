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
  import { listen } from "@tauri-apps/api/event";
  import type { UnlistenFn } from "@tauri-apps/api/event";
  import Input from "./ui/Input.svelte";
  import Button from "./ui/Button.svelte";
  import Logo from "./ui/Logo.svelte";

  interface Props {
    tab: Tab;
    onUpdateTabState: (tabId: string, newState: any) => void;
  }

  let { tab, onUpdateTabState }: Props = $props();

  let terminalElement: HTMLDivElement;
  let terminal: Terminal | null = null;
  let fitAddon: FitAddon | null = null;
  let unlistenSSH: UnlistenFn | null = null;
  let unlistenAgent: UnlistenFn | null = null;

  // Password input state
  let password = $state("");
  let connectionError = $state<string | null>(null);

  // AI execution state for glow effect
  let isAIExecuting = $state(false);
  let aiExecutingTimeout: ReturnType<typeof setTimeout> | null = null;

  // Handler for agent-stopped events (stored for cleanup)
  let handleAgentStopped: ((e: Event) => void) | null = null;

  // Local terminal state
  let unlistenLocalPty: UnlistenFn | null = null;
  let localPtyId: string | null = null;

  /**
   * Initialize xterm.js terminal when component mounts and connection is established
   */
  onMount(async () => {
    // If we have an SSH connection, set up the terminal
    if (tab.internalState?.isConnected && tab.internalState.connectionId) {
      await initializeTerminal();
    }

    // If this is a local terminal, initialize it immediately
    if (tab.internalState?.currentView === "local-terminal") {
      await initializeLocalTerminal();
    }

    // Listen to SSH events
    unlistenSSH = await listenToSSHEvents(handleSSHEvent);

    // Listen to agent events for glow effect
    unlistenAgent = await listen<any>("agent-event", (event) => {
      const payload = event.payload;
      // The event is nested inside payload.event, and event type is in payload.event.event
      const agentEvent = payload.event;
      const eventType = agentEvent?.event || Object.keys(agentEvent || {})[0];
      const toolName = agentEvent?.tool_name || "";

      // Check if this is for our terminal (terminalId is camelCase from Rust serde)
      const eventTerminalId = payload.terminalId;
      if (eventTerminalId && eventTerminalId !== tab.internalState?.terminalId)
        return;

      // Tools that indicate active AI control (should glow)
      const activeTools = [
        "execute",
        "send_key",
        "wait_for_pattern",
        "wait_seconds",
        "request_user_input",
        "web_search",
      ];
      const isActiveTool = activeTools.some((t) => toolName.includes(t));

      if (eventType === "tool_call_start" && isActiveTool) {
        // AI is executing or waiting - turn on glow immediately
        if (aiExecutingTimeout) {
          clearTimeout(aiExecutingTimeout);
          aiExecutingTimeout = null;
        }
        isAIExecuting = true;
      } else if (eventType === "run_complete" || eventType === "run_error") {
        // Run finished - turn off glow immediately
        if (aiExecutingTimeout) {
          clearTimeout(aiExecutingTimeout);
          aiExecutingTimeout = null;
        }
        isAIExecuting = false;
      }
      // Note: text_delta no longer turns off glow - only run completion does
    });

    // Listen for user-initiated stop events
    handleAgentStopped = (e: Event) => {
      const customEvent = e as CustomEvent;
      if (customEvent.detail?.terminalId === tab.internalState?.terminalId) {
        if (aiExecutingTimeout) {
          clearTimeout(aiExecutingTimeout);
          aiExecutingTimeout = null;
        }
        isAIExecuting = false;
      }
    };
    window.addEventListener("agent-stopped", handleAgentStopped);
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
    if (unlistenAgent) {
      unlistenAgent();
    }
    if (unlistenLocalPty) {
      unlistenLocalPty();
    }
    if (aiExecutingTimeout) {
      clearTimeout(aiExecutingTimeout);
    }
    if (handleAgentStopped) {
      window.removeEventListener("agent-stopped", handleAgentStopped);
    }

    // Clean up local PTY if exists
    if (localPtyId) {
      try {
        await invoke("close_pty", { ptyId: localPtyId });
      } catch (error) {
        console.error("Error closing PTY:", error);
      }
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

    // Scroll to bottom to ensure cursor is visible
    terminal.scrollToBottom();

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

    // Handle window resize with debounce for reliable fitting
    let resizeTimeout: ReturnType<typeof setTimeout> | null = null;
    const resizeObserver = new ResizeObserver(() => {
      if (fitAddon && terminal) {
        // Clear any pending resize
        if (resizeTimeout) {
          clearTimeout(resizeTimeout);
        }
        // Debounce the fit call to ensure container has settled
        resizeTimeout = setTimeout(() => {
          fitAddon!.fit();
          // Scroll to bottom after resize to keep cursor visible
          terminal!.scrollToBottom();
        }, 50);
      }
    });
    resizeObserver.observe(terminalElement);

    // Also observe the parent for fullscreen changes
    if (terminalElement.parentElement) {
      resizeObserver.observe(terminalElement.parentElement);
    }
  }

  /**
   * Initialize local terminal (PTY without SSH)
   */
  async function initializeLocalTerminal() {
    // Wait for DOM element to be available
    await new Promise((resolve) => setTimeout(resolve, 50));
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

    // Scroll to bottom to ensure cursor is visible
    terminal.scrollToBottom();

    try {
      // Create local PTY session
      localPtyId = await invoke<string>("create_local_pty", {
        cols: terminal.cols,
        rows: terminal.rows,
      });

      // Update tab state with PTY ID for AI targeting
      onUpdateTabState(tab.id, {
        ...tab.internalState,
        terminalId: localPtyId,
      });

      // Listen to PTY output events
      unlistenLocalPty = await listen<{ ptyId: string; data: number[] }>(
        "pty-output",
        (event) => {
          if (event.payload.ptyId === localPtyId && terminal) {
            const data = new Uint8Array(event.payload.data);
            terminal.write(data);

            // Feed output to AI agent for tool use
            const textOutput = new TextDecoder().decode(data);
            invoke("feed_agent_terminal_output", {
              terminalId: localPtyId,
              output: textOutput,
            }).catch(() => {
              // Silently ignore errors - agent might not be active
            });
          }
        }
      );

      // Handle terminal input (user typing)
      terminal.onData(async (data) => {
        if (localPtyId) {
          try {
            await invoke("write_to_pty", { ptyId: localPtyId, data });
          } catch (error) {
            console.error("Error sending PTY input:", error);
          }
        }
      });

      // Handle terminal resize
      terminal.onResize(async ({ cols, rows }) => {
        if (localPtyId) {
          try {
            await invoke("resize_pty", { ptyId: localPtyId, cols, rows });
          } catch (error) {
            console.error("Error resizing PTY:", error);
          }
        }
      });
    } catch (error) {
      console.error("Failed to create local PTY:", error);
      terminal.writeln(`\r\n\x1b[31mFailed to create local terminal: ${error}\x1b[0m`);
    }

    // Handle window resize with debounce
    let resizeTimeout: ReturnType<typeof setTimeout> | null = null;
    const resizeObserver = new ResizeObserver(() => {
      if (fitAddon && terminal) {
        if (resizeTimeout) {
          clearTimeout(resizeTimeout);
        }
        resizeTimeout = setTimeout(() => {
          fitAddon!.fit();
          terminal!.scrollToBottom();
        }, 50);
      }
    });
    resizeObserver.observe(terminalElement);

    if (terminalElement.parentElement) {
      resizeObserver.observe(terminalElement.parentElement);
    }
  }

  /**
   * Handle SSH events from the backend
   */
  function handleSSHEvent(event: SSHEvent) {
    // Only handle events for this terminal session
    if (event.connectionId !== tab.internalState?.connectionId) return;

    // For Data events, also check terminalId to avoid duplication across tabs
    if (
      event.eventType === "Data" &&
      event.terminalId !== tab.internalState?.terminalId
    )
      return;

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
    if (
      !password.trim() ||
      !tab.internalState?.username ||
      !tab.internalState?.hostname
    )
      return;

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

<div class="h-full relative">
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
    <div
      class="h-full flex flex-col items-center justify-center p-8 bg-background"
    >
      <div class="w-full max-w-md space-y-6">
        <div class="text-center space-y-2">
          <h2 class="text-xl font-semibold text-foreground">
            SSH Authentication
          </h2>
          <p class="text-sm text-muted-foreground">
            {tab.internalState.username}@{tab.internalState.hostname}{tab
              .internalState.port !== 22
              ? `:${tab.internalState.port}`
              : ""}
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
    <div
      class="h-full flex flex-col items-center justify-center p-8 bg-background"
    >
      <div class="text-center space-y-4">
        <div
          class="animate-spin rounded-full h-12 w-12 border-b-2 border-primary mx-auto"
        ></div>
        <div class="space-y-2">
          <h2 class="text-xl font-semibold text-foreground">Connecting...</h2>
          <p class="text-sm text-muted-foreground">
            {tab.internalState.username}@{tab.internalState.hostname}{tab
              .internalState.port !== 22
              ? `:${tab.internalState.port}`
              : ""}
          </p>
        </div>
      </div>
    </div>
  {:else if tab.internalState?.currentView === "terminal" || tab.internalState?.currentView === "local-terminal"}
    <!-- Terminal view (SSH or Local) -->
    <div class="h-full relative flex flex-col bg-[#1f1f1f] overflow-hidden">
      <!-- AI control indicator popup -->
      <div
        class="blur-lg absolute inset-0 z-40 transition-opacity duration-300 pointer-events-none"
        class:opacity-100={isAIExecuting}
        class:opacity-0={!isAIExecuting}
      >
        <div class="absolute inset-0 glow"></div>
      </div>
      <div
        class="absolute top-3 left-1/2 -translate-x-1/2 z-50 transition-all duration-300"
        class:opacity-100={isAIExecuting}
        class:opacity-0={!isAIExecuting}
        class:translate-y-0={isAIExecuting}
        class:-translate-y-4={!isAIExecuting}
        class:pointer-events-none={!isAIExecuting}
      >
        <div
          class="flex items-center gap-2 px-3 py-1.5 bg-blue-500/20 backdrop-blur-sm border border-blue-500/30 rounded-full"
        >
          <Logo class="size-4" foreground="hsl(217 91% 70%)" />
          <span class="text-xs text-blue-300 font-medium"
            >Hana is controlling the terminal</span
          >
        </div>
      </div>

      <!-- Terminal content wrapper with padding, inner div for xterm -->
      <div class="flex-1 min-h-0 p-3 flex flex-col overflow-hidden">
        <div
          bind:this={terminalElement}
          class="flex-1 min-h-0 terminal-container"
        ></div>
      </div>
    </div>
  {:else if tab.internalState?.currentView === "serial"}
    <!-- Serial connection view -->
    <div class="h-full flex flex-col items-center justify-center p-8">
      <div class="text-center space-y-6 max-w-md">
        <div class="space-y-2">
          <h2 class="text-2xl font-light text-foreground">Serial Connection</h2>
          <p class="text-muted-foreground">
            Serial connection support coming soon
          </p>
        </div>
      </div>
    </div>
  {/if}
</div>

<style>
  .glow {
    --gradient-color-1: rgb(85, 102, 255);
    --gradient-color-2: rgb(70, 218, 255);
    --gradient-color-3: rgb(41, 27, 197);
    --edge-glow-gradient: conic-gradient(
      from 0deg,
      var(--gradient-color-1),
      var(--gradient-color-2),
      var(--gradient-color-3),
      var(--gradient-color-1),
      var(--gradient-color-2),
      var(--gradient-color-3),
      var(--gradient-color-1),
      var(--gradient-color-2),
      var(--gradient-color-3),
      var(--gradient-color-1)
    );

    mask:
      linear-gradient(#fff 0 0) content-box,
      linear-gradient(#fff 0 0);
    mask-composite: exclude;
    padding: 10px;
    animation: pulseGlow 2s ease-in-out infinite;
  }

  .glow::before {
    content: "";
    position: absolute;
    inset: -50%;
    background: var(--edge-glow-gradient);
    animation: animateGradient 15s linear infinite;
  }

  @keyframes animateGradient {
    0% {
      transform: rotate(0deg);
    }
    100% {
      transform: rotate(360deg);
    }
  }

  @keyframes pulseGlow {
    0%, 100% {
      padding: 10px;
    }

    50% {
      padding: 20px;
    }
  }

  .terminal-container {
    display: flex;
    flex-direction: column;
    overflow: hidden;
    background: #1f1f1f;
  }
  .terminal-container :global(.xterm) {
    height: 100%;
    width: 100%;
    background: #1f1f1f;
  }
  .terminal-container :global(.xterm-viewport) {
    overflow-y: auto !important;
    background: #1f1f1f !important;
  }
  .terminal-container :global(.xterm-screen) {
    background: #1f1f1f;
  }
  .terminal-container :global(.xterm-viewport::-webkit-scrollbar) {
    width: 8px;
  }
  .terminal-container :global(.xterm-viewport::-webkit-scrollbar-track) {
    background: transparent;
  }
  .terminal-container :global(.xterm-viewport::-webkit-scrollbar-thumb) {
    background: hsl(0 0% 40% / 0.5);
    border-radius: 4px;
  }
  .terminal-container :global(.xterm-viewport::-webkit-scrollbar-thumb:hover) {
    background: hsl(0 0% 50% / 0.6);
  }
</style>
