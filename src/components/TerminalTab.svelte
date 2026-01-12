<script lang="ts">
  import type { Tab } from "../types/tab";
  import { Terminal } from "@xterm/xterm";
  import { FitAddon } from "@xterm/addon-fit";
  import "@xterm/xterm/css/xterm.css";
  import { onMount, onDestroy } from "svelte";
  import { slide, fade } from "svelte/transition";
  import { cubicOut } from "svelte/easing";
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
  import Select from "./ui/Select.svelte";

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

  // Serial terminal state
  let unlistenSerial: UnlistenFn | null = null;
  let unlistenSerialError: UnlistenFn | null = null;
  let serialSessionId: string | null = null;
  let availableSerialPorts = $state<Array<{portName: string; portType: string; manufacturer?: string; product?: string}>>([]);
  let selectedSerialPort = $state("");
  let selectedBaudRate = $state(115200);
  let customBaudRate = $state("");
  let useCustomBaudRate = $state(false);
  let commonBaudRates = $state<number[]>([9600, 19200, 38400, 57600, 115200, 230400, 460800, 921600]);
  
  // Advanced serial config
  let selectedDataBits = $state(8);
  let dataBitsOptions = $state<number[]>([5, 6, 7, 8]);
  let selectedStopBits = $state("1");
  let stopBitsOptions = $state<string[]>(["1", "1.5", "2"]);
  let selectedParity = $state("None");
  let parityOptions = $state<string[]>(["None", "Odd", "Even"]);
  let selectedFlowControl = $state("None");
  let flowControlOptions = $state<string[]>(["None", "Hardware (RTS/CTS)", "Software (XON/XOFF)"]);
  let selectedCharset = $state("UTF-8");
  let charsetOptions = $state<string[]>(["UTF-8", "ASCII", "ISO-8859-1 (Latin-1)", "Windows-1252"]);
  let showAdvancedOptions = $state(false);
  let isRefreshing = $state(false);
  let isConnecting = $state(false);

  // Derived: serial port options and labels for Select component
  let serialPortOptions = $derived(availableSerialPorts.map(p => p.portName));
  let serialPortLabels = $derived(
    Object.fromEntries(
      availableSerialPorts.map(p => [
        p.portName,
        p.manufacturer ? `${p.portName} · ${p.manufacturer}` : p.portName
      ])
    )
  );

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

    // If this is a serial terminal, load available ports
    if (tab.internalState?.currentView === "serial") {
      await loadSerialPorts();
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
    if (unlistenSerial) {
      unlistenSerial();
    }
    if (unlistenSerialError) {
      unlistenSerialError();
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

    // Clean up serial session if exists
    if (serialSessionId) {
      try {
        await invoke("close_serial_port", { sessionId: serialSessionId });
      } catch (error) {
        console.error("Error closing serial port:", error);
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
        background: "#161616",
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
   * Load available serial ports
   */
  async function loadSerialPorts() {
    try {
      availableSerialPorts = await invoke<typeof availableSerialPorts>("list_serial_ports");
      commonBaudRates = await invoke<number[]>("get_common_baud_rates");
      dataBitsOptions = await invoke<number[]>("get_data_bits_options");
      stopBitsOptions = await invoke<string[]>("get_stop_bits_options");
      parityOptions = await invoke<string[]>("get_parity_options");
      flowControlOptions = await invoke<string[]>("get_flow_control_options");
      charsetOptions = await invoke<string[]>("get_charset_options");
      if (availableSerialPorts.length > 0) {
        selectedSerialPort = availableSerialPorts[0].portName;
      }
    } catch (error) {
      console.error("Failed to load serial ports:", error);
    }
  }

  /**
   * Get the effective baud rate (custom or selected)
   */
  function getEffectiveBaudRate(): number {
    if (useCustomBaudRate && customBaudRate) {
      const parsed = parseInt(customBaudRate, 10);
      return isNaN(parsed) ? selectedBaudRate : parsed;
    }
    return selectedBaudRate;
  }

  /**
   * Format serial port errors into user-friendly messages
   */
  function formatSerialError(error: unknown): string {
    const errorStr = String(error).replace(/^(Error:\s*)+/i, '').toLowerCase();
    
    // Access denied / permission errors
    if (errorStr.includes('access') && errorStr.includes('denied') ||
        errorStr.includes('permission denied') ||
        errorStr.includes('permissiondenied')) {
      return 'Access denied. The port may be in use by another application.';
    }
    
    // Port busy / in use
    if (errorStr.includes('busy') || errorStr.includes('in use') || errorStr.includes('resource busy')) {
      return 'Port is busy. Close other applications using this port.';
    }
    
    // Port not found
    if (errorStr.includes('not found') || errorStr.includes('no such file') || errorStr.includes('nosuchfile')) {
      return 'Port not found. The device may have been disconnected.';
    }
    
    // Timeout
    if (errorStr.includes('timeout') || errorStr.includes('timed out')) {
      return 'Connection timed out. Check if the device is powered on.';
    }
    
    // Invalid baud rate
    if (errorStr.includes('baud') || errorStr.includes('invalid argument')) {
      return 'Invalid configuration. Try a different baud rate.';
    }
    
    // Generic fallback - clean up the original message
    let cleanMsg = String(error).replace(/^(Error:\s*)+/i, '');
    // Remove the "Failed to open serial port 'X':" prefix if present
    cleanMsg = cleanMsg.replace(/Failed to open serial port '[^']+': /i, '');
    return cleanMsg || 'Failed to connect to serial port.';
  }

  /**
   * Connect to a serial port
   */
  async function connectSerial() {
    if (!selectedSerialPort || isConnecting) return;

    // Clear any previous error and set connecting state
    connectionError = null;
    isConnecting = true;

    const effectiveBaudRate = getEffectiveBaudRate();

    try {
      // Build serial config
      const config = {
        portName: selectedSerialPort,
        baudRate: effectiveBaudRate,
        dataBits: selectedDataBits,
        stopBits: selectedStopBits,
        parity: selectedParity.toLowerCase(),
        flowControl: selectedFlowControl.toLowerCase().includes("hardware") 
          ? "hardware" 
          : selectedFlowControl.toLowerCase().includes("software") 
            ? "software" 
            : "none",
      };

      // Open serial port
      serialSessionId = await invoke<string>("open_serial_port", { config });

      // Update tab state
      onUpdateTabState(tab.id, {
        currentView: "serial-terminal",
        connectedHost: `${selectedSerialPort} @ ${effectiveBaudRate}`,
        isConnected: true,
        terminalId: serialSessionId,
        serialPort: selectedSerialPort,
        baudRate: effectiveBaudRate,
      });

      // Initialize terminal after state update
      await initializeSerialTerminal();
    } catch (error) {
      console.error("Failed to connect to serial port:", error);
      connectionError = formatSerialError(error);
    } finally {
      isConnecting = false;
    }
  }

  /**
   * Handle serial port disconnection (error or intentional)
   */
  async function handleSerialDisconnect() {
    // Clean up terminal
    if (terminal) {
      terminal.dispose();
      terminal = null;
    }
    if (unlistenSerial) {
      unlistenSerial();
      unlistenSerial = null;
    }
    if (unlistenSerialError) {
      unlistenSerialError();
      unlistenSerialError = null;
    }
    
    // Try to close the serial port on backend
    if (serialSessionId) {
      try {
        await invoke("close_serial_port", { sessionId: serialSessionId });
      } catch (e) {
        // Ignore - port may already be closed
      }
      serialSessionId = null;
    }

    // Reset tab state to show connection screen
    onUpdateTabState(tab.id, {
      currentView: "serial",
      connectedHost: null,
      isConnected: false,
      terminalId: null,
    });
  }

  /**
   * Initialize serial terminal
   */
  async function initializeSerialTerminal() {
    await new Promise((resolve) => setTimeout(resolve, 50));
    if (!terminalElement || terminal) return;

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

    fitAddon = new FitAddon();
    terminal.loadAddon(fitAddon);
    terminal.open(terminalElement);
    fitAddon.fit();
    terminal.scrollToBottom();

    // Listen to serial output events
    unlistenSerial = await listen<{ sessionId: string; data: number[] }>(
      "serial-output",
      (event) => {
        if (event.payload.sessionId === serialSessionId && terminal) {
          const data = new Uint8Array(event.payload.data);
          terminal.write(data);
        }
      }
    );

    // Listen to serial error events
    unlistenSerialError = await listen<{ sessionId: string; error: string }>(
      "serial-error",
      (event) => {
        if (event.payload.sessionId === serialSessionId) {
          console.error("Serial error:", event.payload.error);
          // Show error in terminal
          if (terminal) {
            terminal.write(`\r\n\x1b[31m[Error: ${event.payload.error}]\x1b[0m\r\n`);
          }
          // Update connection error state
          connectionError = formatSerialError(event.payload.error);
          // Clean up and go back to connection screen
          handleSerialDisconnect();
        }
      }
    );

    // Handle terminal input
    terminal.onData(async (data) => {
      if (serialSessionId) {
        try {
          await invoke("write_to_serial", { sessionId: serialSessionId, data });
        } catch (error) {
          console.error("Error sending serial data:", error);
        }
      }
    });

    // Handle window resize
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
    <!-- Terminal view -->
    <div class="h-full relative flex flex-col bg-background overflow-hidden">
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
    <div class="h-full flex flex-col items-center justify-center p-6">
      <div class="w-full max-w-sm space-y-4">
        {#if availableSerialPorts.length === 0}
          <!-- No ports state -->
          <div class="text-center py-8" in:fade={{ duration: 150 }}>
            <div class="size-12 rounded-full bg-muted/30 flex items-center justify-center mx-auto mb-3">
              <svg class="size-6 text-muted-foreground/50" fill="none" stroke="currentColor" viewBox="0 0 24 24">
                <path stroke-linecap="round" stroke-linejoin="round" stroke-width="1.5" d="M9 3v2m6-2v2M9 19v2m6-2v2M5 9H3m2 6H3m18-6h-2m2 6h-2M7 19h10a2 2 0 002-2V7a2 2 0 00-2-2H7a2 2 0 00-2 2v10a2 2 0 002 2zM9 9h6v6H9V9z" />
              </svg>
            </div>
            <p class="text-sm text-muted-foreground mb-1">No serial ports detected</p>
            <p class="text-xs text-muted-foreground/60 mb-4">Connect a device to get started</p>
            <button
              onclick={() => loadSerialPorts()}
              class="text-xs text-primary hover:text-primary/80 transition-colors"
            >
              Refresh ports
            </button>
          </div>
        {:else}
          <!-- Port selector -->
          <div class="space-y-2" in:fade={{ duration: 150, delay: 0 }}>
            <div class="flex items-center justify-between">
              <span class="text-xs text-muted-foreground">Port</span>
              <button
                onclick={async () => {
                  isRefreshing = true;
                  await loadSerialPorts();
                  setTimeout(() => isRefreshing = false, 500);
                }}
                class="flex items-center gap-1 text-[10px] text-muted-foreground/60 hover:text-muted-foreground transition-colors duration-150 cursor-pointer"
              >
                <svg 
                  class="size-3 transition-transform duration-500 {isRefreshing ? 'animate-spin' : ''}"
                  fill="none" stroke="currentColor" viewBox="0 0 24 24"
                >
                  <path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M4 4v5h.582m15.356 2A8.001 8.001 0 004.582 9m0 0H9m11 11v-5h-.581m0 0a8.003 8.003 0 01-15.357-2m15.357 2H15" />
                </svg>
                Refresh
              </button>
            </div>
            <Select 
              bind:value={selectedSerialPort} 
              options={serialPortOptions} 
              labels={serialPortLabels}
              size="md"
            />
          </div>

          <!-- Baud rate -->
          <div class="space-y-2" in:fade={{ duration: 150, delay: 50 }}>
            <div class="flex items-center justify-between">
              <span class="text-xs text-muted-foreground">Baud Rate</span>
              <label class="flex items-center gap-1.5 text-[10px] text-muted-foreground/60 cursor-pointer select-none group">
                <div class="relative">
                  <input
                    type="checkbox"
                    bind:checked={useCustomBaudRate}
                    class="peer sr-only"
                  />
                  <div class="size-3.5 rounded border border-border/50 bg-transparent peer-checked:bg-primary peer-checked:border-primary transition-all duration-150 flex items-center justify-center">
                    <svg class="size-2.5 text-primary-foreground opacity-0 peer-checked:opacity-100 transition-opacity duration-150" fill="none" stroke="currentColor" viewBox="0 0 24 24" stroke-width="3">
                      <path stroke-linecap="round" stroke-linejoin="round" d="M5 13l4 4L19 7" />
                    </svg>
                  </div>
                </div>
                <span class="group-hover:text-muted-foreground transition-colors duration-150">Custom</span>
              </label>
            </div>
            
            <div class="relative overflow-hidden">
              {#if useCustomBaudRate}
                <div in:slide={{ duration: 200, easing: cubicOut }} out:slide={{ duration: 150, easing: cubicOut }}>
                  <input
                    type="number"
                    bind:value={customBaudRate}
                    placeholder="Custom baud rate"
                    class="w-full h-9 px-3 text-sm bg-secondary/30 hover:bg-secondary/40 border-0 rounded-lg text-foreground focus:outline-none transition-all duration-150 [appearance:textfield] [&::-webkit-outer-spin-button]:appearance-none [&::-webkit-inner-spin-button]:appearance-none"
                  />
                </div>
              {:else}
                <div in:slide={{ duration: 200, easing: cubicOut }} out:slide={{ duration: 150, easing: cubicOut }}>
                  <div class="flex flex-wrap gap-1.5">
                    {#each commonBaudRates as rate}
                      <button
                        onclick={() => selectedBaudRate = rate}
                        class="px-2.5 py-1.5 text-xs rounded-md transition-all duration-150 {selectedBaudRate === rate 
                          ? 'bg-primary text-primary-foreground shadow-sm' 
                          : 'bg-secondary/30 text-muted-foreground hover:text-foreground hover:bg-secondary/50'}"
                      >
                        {rate >= 1000 ? `${rate / 1000}k` : rate}
                      </button>
                    {/each}
                  </div>
                </div>
              {/if}
            </div>
          </div>

          <!-- Advanced toggle -->
          <button
            onclick={() => showAdvancedOptions = !showAdvancedOptions}
            class="flex items-center gap-1.5 text-xs text-muted-foreground/60 hover:text-muted-foreground transition-colors duration-150 cursor-pointer"
            in:fade={{ duration: 150, delay: 100 }}
          >
            <svg 
              class="size-3 transition-transform duration-200 ease-out {showAdvancedOptions ? 'rotate-90' : ''}" 
              fill="none" stroke="currentColor" viewBox="0 0 24 24"
            >
              <path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M9 5l7 7-7 7" />
            </svg>
            Advanced settings
          </button>

          <!-- Advanced options -->
          {#if showAdvancedOptions}
            <div 
              class="grid grid-cols-2 gap-2.5 -mt-1 origin-top"
              in:slide={{ duration: 200, easing: cubicOut }}
              out:slide={{ duration: 150, easing: cubicOut }}
            >
              <div class="space-y-1">
                <span class="text-[10px] text-muted-foreground/50 uppercase tracking-wider">Data Bits</span>
                <Select bind:value={selectedDataBits} options={dataBitsOptions} />
              </div>
              <div class="space-y-1">
                <span class="text-[10px] text-muted-foreground/50 uppercase tracking-wider">Stop Bits</span>
                <Select bind:value={selectedStopBits} options={stopBitsOptions} />
              </div>
              <div class="space-y-1">
                <span class="text-[10px] text-muted-foreground/50 uppercase tracking-wider">Parity</span>
                <Select bind:value={selectedParity} options={parityOptions} />
              </div>
              <div class="space-y-1">
                <span class="text-[10px] text-muted-foreground/50 uppercase tracking-wider">Flow Control</span>
                <Select bind:value={selectedFlowControl} options={flowControlOptions} />
              </div>
              <div class="col-span-2 space-y-1">
                <span class="text-[10px] text-muted-foreground/50 uppercase tracking-wider">Encoding</span>
                <Select bind:value={selectedCharset} options={charsetOptions} />
              </div>
            </div>
          {/if}

          <!-- Connection error -->
          {#if connectionError}
            <div 
              class="flex items-start gap-2 px-3 py-2.5 text-xs text-red-400 bg-red-500/10 rounded-lg"
              in:slide={{ duration: 150, easing: cubicOut }}
              out:fade={{ duration: 100 }}
            >
              <svg class="size-3.5 shrink-0 mt-0.5" fill="none" stroke="currentColor" viewBox="0 0 24 24">
                <path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M12 8v4m0 4h.01M21 12a9 9 0 11-18 0 9 9 0 0118 0z" />
              </svg>
              <span class="break-words">{connectionError}</span>
            </div>
          {/if}

          <!-- Connect button -->
          <button
            onclick={connectSerial}
            disabled={!selectedSerialPort || isConnecting}
            class="w-full h-9 flex items-center justify-center gap-2 bg-primary hover:bg-primary/90 active:scale-[0.98] disabled:bg-primary/30 disabled:cursor-not-allowed disabled:active:scale-100 rounded-lg text-sm text-primary-foreground font-medium transition-all duration-150"
            in:fade={{ duration: 150, delay: 150 }}
          >
            {#if isConnecting}
              <svg class="size-4 animate-spin" fill="none" viewBox="0 0 24 24">
                <circle class="opacity-25" cx="12" cy="12" r="10" stroke="currentColor" stroke-width="3"></circle>
                <path class="opacity-75" fill="currentColor" d="M4 12a8 8 0 018-8V0C5.373 0 0 5.373 0 12h4zm2 5.291A7.962 7.962 0 014 12H0c0 3.042 1.135 5.824 3 7.938l3-2.647z"></path>
              </svg>
              Connecting...
            {:else}
              Connect
            {/if}
          </button>

          <!-- Config summary -->
          <p 
            class="text-center text-[10px] text-muted-foreground/50 transition-opacity duration-150"
            in:fade={{ duration: 150, delay: 200 }}
          >
            {useCustomBaudRate && customBaudRate ? customBaudRate : selectedBaudRate} · {selectedDataBits}-{selectedParity.charAt(0)}-{selectedStopBits}{selectedFlowControl !== "None" ? ` · ${selectedFlowControl.includes("Hardware") ? "HW" : "SW"}` : ""}
          </p>
        {/if}
      </div>
    </div>
  {:else if tab.internalState?.currentView === "serial-terminal"}
    <!-- Serial terminal view -->
    <div class="h-full flex flex-col relative">
      <div
        class="flex-1 overflow-hidden p-3"
        bind:this={terminalElement}
      ></div>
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
    background: var(--color-background);
  }
  .terminal-container :global(.xterm) {
    height: 100%;
    width: 100%;
    background: var(--color-background);
  }
  .terminal-container :global(.xterm-viewport) {
    overflow-y: auto !important;
    background: var(--color-background) !important;
  }
  .terminal-container :global(.xterm-screen) {
    background: var(--color-background);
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
