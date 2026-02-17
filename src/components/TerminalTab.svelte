<script lang="ts">
  import type { Tab } from "../types/tab";
  import type { Terminal } from "@xterm/xterm";
  import type { FitAddon } from "@xterm/addon-fit";
  import { onMount, onDestroy } from "svelte";
  import {
    listenToSSHEvents,
    closeTerminalSession,
    disconnectSSH,
    quickConnectSSH,
    type SSHEvent,
  } from "../lib/ssh-service";
  import { invoke } from "@tauri-apps/api/core";
  import { listen } from "@tauri-apps/api/event";
  import type { UnlistenFn } from "@tauri-apps/api/event";
  import {
    initializeSSHTerminal,
    initializeLocalTerminal,
    initializeSerialTerminal,
    cleanupTerminal,
  } from "../lib/terminal-state";
  import { formatSerialError } from "../lib/serial-utils";
  import { fade, slide } from "svelte/transition";
  import { cubicOut } from "svelte/easing";
  
  // View components
  import NoConnectionView from "./terminal-views/NoConnectionView.svelte";
  import SSHPasswordView from "./terminal-views/SSHPasswordView.svelte";
  import ConnectingView from "./terminal-views/ConnectingView.svelte";
  import TerminalDisplay from "./terminal-views/TerminalDisplay.svelte";
  import SerialConnectionView from "./terminal-views/SerialConnectionView.svelte";
  
  // UI components
  import Logo from "./ui/Logo.svelte";
  import Select from "./ui/Select.svelte";

  interface Props {
    tab: Tab;
    onUpdateTabState: (tabId: string, newState: any) => void;
  }

  let { tab, onUpdateTabState }: Props = $props();

  // Terminal state
  let terminalElement = $state<HTMLDivElement>();
  let terminal: Terminal | null = null;
  let fitAddon: FitAddon | null = null;
  let resizeObserver: ResizeObserver | null = null;
  let unlistenSSH: UnlistenFn | null = null;
  let unlistenAgent: UnlistenFn | null = null;
  let unlistenLocalPty: UnlistenFn | null = null;
  let unlistenSerial: UnlistenFn | null = null;
  let unlistenSerialError: UnlistenFn | null = null;

  // Connection state
  let password = $state("");
  let connectionError = $state<string | null>(null);
  let localPtyId: string | null = null;
  let serialSessionId: string | null = null;

  // AI execution state for glow effect
  let isAIExecuting = $state(false);
  let aiExecutingTimeout: ReturnType<typeof setTimeout> | null = null;
  let handleAgentStopped: ((e: Event) => void) | null = null;

  // Serial terminal state
  let availableSerialPorts = $state<Array<{portName: string; portType: string; manufacturer?: string; product?: string}>>([]);
  let selectedSerialPort = $state("");
  let selectedBaudRate = $state(115200);
  let customBaudRate = $state("");
  let useCustomBaudRate = $state(false);
  let commonBaudRates = $state<number[]>([9600, 19200, 38400, 57600, 115200, 230400, 460800, 921600]);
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

  // Derived values for Select component
  let serialPortOptions = $derived(availableSerialPorts.map(p => p.portName));
  let serialPortLabels = $derived(
    availableSerialPorts.reduce((acc, p) => {
      const parts = [p.portName];
      if (p.manufacturer || p.product) {
        parts.push(`(${[p.manufacturer, p.product].filter(Boolean).join(' - ')})`);
      }
      acc[p.portName] = parts.join(' ');
      return acc;
    }, {} as Record<string, string>)
  );

  /**
   * Initialize terminal when component mounts
   */
  onMount(async () => {
    // If we have an SSH connection, set up the terminal
    if (tab.internalState?.isConnected && tab.internalState.connectionId && terminalElement) {
      await setupSSHTerminal();
    }

    // If this is a local terminal, initialize it immediately
    if (tab.internalState?.currentView === "local-terminal" && terminalElement) {
      await setupLocalTerminal();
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
      const agentEvent = payload.event;
      const eventType = agentEvent?.event || Object.keys(agentEvent || {})[0];
      const toolName = agentEvent?.tool_name || "";

      const eventTerminalId = payload.terminalId;
      if (eventTerminalId && eventTerminalId !== tab.internalState?.terminalId)
        return;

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
        if (aiExecutingTimeout) {
          clearTimeout(aiExecutingTimeout);
          aiExecutingTimeout = null;
        }
        isAIExecuting = true;
      } else if (eventType === "run_complete" || eventType === "run_error") {
        if (aiExecutingTimeout) {
          clearTimeout(aiExecutingTimeout);
          aiExecutingTimeout = null;
        }
        isAIExecuting = false;
      }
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
   * Clean up terminal and connections on component destroy
   */
  onDestroy(async () => {
    const terminalId = tab.internalState?.terminalId || localPtyId || serialSessionId;
    cleanupTerminal(terminal, resizeObserver || undefined, terminalId || undefined);
    
    if (unlistenSSH) unlistenSSH();
    if (unlistenAgent) unlistenAgent();
    if (unlistenLocalPty) unlistenLocalPty();
    if (unlistenSerial) unlistenSerial();
    if (unlistenSerialError) unlistenSerialError();
    if (aiExecutingTimeout) clearTimeout(aiExecutingTimeout);
    if (handleAgentStopped) window.removeEventListener("agent-stopped", handleAgentStopped);

    // Clean up local PTY
    if (localPtyId) {
      try {
        await invoke("close_pty", { ptyId: localPtyId });
      } catch (error) {
        console.error("Error closing PTY:", error);
      }
    }

    // Clean up serial session
    if (serialSessionId) {
      try {
        await invoke("close_serial_port", { sessionId: serialSessionId });
      } catch (error) {
        console.error("Error closing serial port:", error);
      }
    }

    // Clean up SSH connection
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
   * Setup SSH terminal using modular terminal-state
   */
  async function setupSSHTerminal() {
    if (!terminalElement || terminal) return;
    if (!tab.internalState?.connectionId || !tab.internalState?.terminalId) return;

    const result = await initializeSSHTerminal(
      terminalElement,
      tab.internalState.connectionId,
      tab.internalState.terminalId,
      tab.id
    );
    
    terminal = result.terminal;
    fitAddon = result.fitAddon;
    resizeObserver = result.resizeObserver;
  }

  /**
   * Initialize local terminal (PTY without SSH)
   */
  async function setupLocalTerminal() {
    if (!terminalElement || terminal) return;

    const result = await initializeLocalTerminal(terminalElement, tab.id);
    terminal = result.terminal;
    fitAddon = result.fitAddon;
    resizeObserver = result.resizeObserver;
    localPtyId = result.ptyId;
    unlistenLocalPty = result.unlisten;

    // Update tab state with PTY ID for AI targeting
    onUpdateTabState(tab.id, {
      ...tab.internalState,
      terminalId: localPtyId,
    });
  }

  /**
   * Setup serial terminal using modular terminal-state
   */
  async function setupSerialTerminal() {
    if (!terminalElement || terminal) return;
    if (!serialSessionId) return;

    const result = await initializeSerialTerminal(terminalElement, serialSessionId);
    terminal = result.terminal;
    fitAddon = result.fitAddon;
    resizeObserver = result.resizeObserver;
    unlistenSerial = result.unlistenOutput;
    unlistenSerialError = result.unlistenError;
    
    // Watch for disconnection errors
    const originalUnlistenError = result.unlistenError;
    unlistenSerialError = async () => {
      await originalUnlistenError();
    };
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
   * Connect to a serial port
   */
  async function connectSerial() {
    if (!selectedSerialPort || isConnecting) return;

    connectionError = null;
    isConnecting = true;

    const effectiveBaudRate = getEffectiveBaudRate();

    try {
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

      serialSessionId = await invoke<string>("open_serial_port", { config });

      onUpdateTabState(tab.id, {
        currentView: "serial-terminal",
        connectedHost: `${selectedSerialPort} @ ${effectiveBaudRate}`,
        isConnected: true,
        terminalId: serialSessionId,
        serialPort: selectedSerialPort,
        baudRate: effectiveBaudRate,
      });

      await setupSerialTerminal();
    } catch (error) {
      console.error("Failed to connect to serial port:", error);
      connectionError = formatSerialError(error);
    } finally {
      isConnecting = false;
    }
  }

  /**
   * Handle serial port disconnection
   */
  async function handleSerialDisconnect() {
    cleanupTerminal(terminal, undefined, serialSessionId || undefined);
    terminal = null;
    
    if (unlistenSerial) {
      unlistenSerial();
      unlistenSerial = null;
    }
    if (unlistenSerialError) {
      unlistenSerialError();
      unlistenSerialError = null;
    }
    
    if (serialSessionId) {
      try {
        await invoke("close_serial_port", { sessionId: serialSessionId });
      } catch (e) {
        // Ignore
      }
      serialSessionId = null;
    }

    onUpdateTabState(tab.id, {
      currentView: "serial",
      connectedHost: null,
      isConnected: false,
      terminalId: null,
    });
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
      setupSSHTerminal();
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
    <NoConnectionView />
  {:else if tab.internalState?.currentView === "awaiting-password"}
    <SSHPasswordView 
      username={tab.internalState.username || ""}
      hostname={tab.internalState.hostname || ""}
      port={tab.internalState.port || 22}
      {password}
      {connectionError}
      onPasswordChange={(value) => password = value}
      onConnect={handlePasswordSubmit}
    />
  {:else if tab.internalState?.currentView === "connecting"}
    <ConnectingView
      username={tab.internalState.username || ""}
      hostname={tab.internalState.hostname || ""}
      port={tab.internalState.port || 22}
    />
  {:else if tab.internalState?.currentView === "terminal" || tab.internalState?.currentView === "local-terminal"}
    <!-- Terminal view (SSH or Local) -->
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
          class="flex items-center gap-2 px-3 py-1.5 bg-primary/20 backdrop-blur-sm border border-primary/30 rounded-full"
        >
          <Logo class="size-4" foreground="hsl(217 91% 70%)" />
          <span class="text-xs text-primary font-medium"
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
    background: var(--background);
  }
  .terminal-container :global(.xterm) {
    height: 100%;
    width: 100%;
    background: var(--background);
  }
  .terminal-container :global(.xterm-viewport) {
    overflow-y: auto !important;
    background: var(--background) !important;
  }
  .terminal-container :global(.xterm-screen) {
    background: var(--background);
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
