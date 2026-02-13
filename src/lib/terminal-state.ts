import { Terminal } from "@xterm/xterm";
import { FitAddon } from "@xterm/addon-fit";
import "@xterm/xterm/css/xterm.css";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import type { UnlistenFn } from "@tauri-apps/api/event";
import {
  sendTerminalInput,
  resizeTerminal,
} from "./ssh-service";
import { TerminalAutocomplete } from "./autocomplete";
import { appSettingsState } from "../states/settings.svelte";

const TERMINAL_THEME = {
  background: "#1f1f1f",
  foreground: "#ffffff",
  cursor: "#ffffff",
  cursorAccent: "#000000",
  selectionBackground: "rgba(255, 255, 255, 0.3)",
};

const TERMINAL_OPTIONS = {
  cursorBlink: true,
  fontFamily: "'JetBrains Mono', monospace",
  fontSize: 14,
  theme: TERMINAL_THEME,
  allowProposedApi: true,
};

// ============================================
// @hana mention detection
// ============================================

// Track line buffer per terminal for @hana detection
const lineBuffers = new Map<string, string>();

/**
 * Process input data and detect @hana mentions
 * Returns { shouldSend: boolean, data: string } - if shouldSend is false, the input was handled as @hana
 */
function processInputForHanaMention(
  terminalId: string,
  data: string,
  tabId?: string
): { shouldSend: boolean; data: string } {
  let buffer = lineBuffers.get(terminalId) || "";
  
  // Handle special keys
  if (data === '\x7f' || data === '\b') {
    // Backspace - remove last character from buffer
    buffer = buffer.slice(0, -1);
    lineBuffers.set(terminalId, buffer);
    return { shouldSend: true, data };
  }
  
  if (data === '\x03') {
    // Ctrl+C - clear buffer
    lineBuffers.set(terminalId, "");
    return { shouldSend: true, data };
  }
  
  if (data === '\r' || data === '\n') {
    // Enter pressed - check for @hana pattern
    const trimmedBuffer = buffer.trim();
    
    // Check if line starts with @hana (case insensitive)
    const hanaMatch = trimmedBuffer.match(/^@hana\s*(.*)/i);
    
    if (hanaMatch) {
      const message = hanaMatch[1].trim();
      
      // Dispatch event to open AI panel with the message
      if (typeof window !== 'undefined') {
        window.dispatchEvent(new CustomEvent('hana-mention', {
          detail: {
            message,
            terminalId,
            tabId,
          }
        }));
      }
      
      // Clear buffer
      lineBuffers.set(terminalId, "");
      
      // Send Ctrl+U to clear the line (works in bash, zsh, etc.)
      // Then Ctrl+C to cancel and get a fresh prompt
      return { shouldSend: true, data: '\x15\x03' };
    }
    
    // Normal enter - clear buffer and send
    lineBuffers.set(terminalId, "");
    return { shouldSend: true, data };
  }
  
  // Regular character - add to buffer
  buffer += data;
  lineBuffers.set(terminalId, buffer);
  return { shouldSend: true, data };
}

/**
 * Clear line buffer for a terminal (call on disconnect/cleanup)
 */
export function clearTerminalLineBuffer(terminalId: string): void {
  lineBuffers.delete(terminalId);
}

// Store autocomplete instances per terminal
const autocompleteInstances = new Map<string, TerminalAutocomplete>();

/**
 * Get or create autocomplete instance for a terminal
 */
export function getAutocompleteInstance(terminalId: string): TerminalAutocomplete | undefined {
  return autocompleteInstances.get(terminalId);
}

/**
 * Detect if running on Windows (for local terminal)
 */
function isWindowsOS(): boolean {
  if (typeof navigator !== 'undefined') {
    return navigator.platform.toLowerCase().includes('win');
  }
  return false;
}

/**
 * Create and configure a new xterm.js terminal instance
 */
export function createTerminalInstance(
  element: HTMLDivElement,
  terminalId?: string,
  isLocalTerminal: boolean = false
): { terminal: Terminal; fitAddon: FitAddon; autocomplete?: TerminalAutocomplete } {
  const terminal = new Terminal(TERMINAL_OPTIONS);
  const fitAddon = new FitAddon();
  
  terminal.loadAddon(fitAddon);
  terminal.open(element);
  fitAddon.fit();
  terminal.scrollToBottom();

  // Create autocomplete if enabled
  let autocomplete: TerminalAutocomplete | undefined;
  if (terminalId) {
    const isWindows = isLocalTerminal && isWindowsOS();
    autocomplete = new TerminalAutocomplete(terminal, element, isWindows);
    autocomplete.setEnabled(appSettingsState.autocompleteEnabled);
    autocompleteInstances.set(terminalId, autocomplete);

    // Subscribe to settings changes using the reactive subscription pattern
    appSettingsState.subscribe((settings) => {
      autocomplete?.setEnabled(settings.autocompleteEnabled);
    });
  }
  
  return { terminal, fitAddon, autocomplete };
}

/**
 * Set up resize observer for terminal
 */
export function setupTerminalResizeObserver(
  element: HTMLDivElement,
  fitAddon: FitAddon,
  terminal: Terminal
): ResizeObserver {
  let resizeTimeout: ReturnType<typeof setTimeout> | null = null;
  
  const resizeObserver = new ResizeObserver(() => {
    if (fitAddon && terminal) {
      if (resizeTimeout) {
        clearTimeout(resizeTimeout);
      }
      resizeTimeout = setTimeout(() => {
        fitAddon.fit();
        terminal.scrollToBottom();
      }, 50);
    }
  });
  
  resizeObserver.observe(element);
  if (element.parentElement) {
    resizeObserver.observe(element.parentElement);
  }
  
  return resizeObserver;
}

/**
 * Initialize SSH terminal with event handlers
 */
export async function initializeSSHTerminal(
  element: HTMLDivElement,
  connectionId: string,
  terminalId: string,
  tabId?: string
): Promise<{ terminal: Terminal; fitAddon: FitAddon; resizeObserver: ResizeObserver; autocomplete?: TerminalAutocomplete }> {
  const { terminal, fitAddon, autocomplete } = createTerminalInstance(element, terminalId, false);
  
  // Send initial resize to backend
  await resizeTerminal(connectionId, terminalId, terminal.cols, terminal.rows);
  
  // Handle terminal input (user typing)
  terminal.onData(async (data) => {
    try {
      // Handle autocomplete navigation
      if (autocomplete?.isVisible()) {
        if (data === '\x1b[A') { // Up arrow
          autocomplete.moveSelection('up');
          return;
        }
        if (data === '\x1b[B') { // Down arrow
          autocomplete.moveSelection('down');
          return;
        }
        if (data === '\t') { // Tab - accept suggestion
          const completion = autocomplete.accept();
          if (completion) {
            // Type the completion
            await sendTerminalInput(connectionId, terminalId, completion);
            // Update buffer with completion
            const buffer = lineBuffers.get(terminalId) || '';
            lineBuffers.set(terminalId, buffer + completion);
            return;
          }
        }
        if (data === '\x1b') { // Escape - hide autocomplete
          autocomplete.hide();
          return;
        }
      }

      const result = processInputForHanaMention(terminalId, data, tabId);
      
      // Update autocomplete with current buffer
      const buffer = lineBuffers.get(terminalId) || '';
      autocomplete?.updateBuffer(buffer);
      
      if (result.shouldSend) {
        await sendTerminalInput(connectionId, terminalId, result.data);
      }
    } catch (error) {
      console.error("Error sending terminal input:", error);
    }
  });
  
  // Handle terminal resize
  terminal.onResize(async ({ cols, rows }) => {
    try {
      await resizeTerminal(connectionId, terminalId, cols, rows);
    } catch (error) {
      console.error("Error resizing terminal:", error);
    }
  });
  
  const resizeObserver = setupTerminalResizeObserver(element, fitAddon, terminal);
  
  return { terminal, fitAddon, resizeObserver, autocomplete };
}

/**
 * Initialize local PTY terminal
 */
export async function initializeLocalTerminal(
  element: HTMLDivElement,
  tabId?: string
): Promise<{ 
  terminal: Terminal; 
  fitAddon: FitAddon; 
  resizeObserver: ResizeObserver; 
  ptyId: string;
  unlisten: UnlistenFn;
  autocomplete?: TerminalAutocomplete;
}> {
  await new Promise((resolve) => setTimeout(resolve, 50));

  // IMPORTANT: Set up xterm.js and listeners BEFORE creating the PTY.
  // Shells like fish send terminal capability queries (DA1) immediately on
  // startup. If the listener isn't ready, xterm.js never sees the query,
  // never responds, and the shell times out with compatibility warnings.

  // We need a ptyId to filter events, but we set up the listener with a
  // deferred reference so it's ready before the shell starts.
  let resolvedPtyId: string | null = null;
  const pendingData: Uint8Array[] = [];

  // Pre-create xterm with a placeholder ID; we'll associate it after PTY creation
  const placeholderId = `pending-${Date.now()}`;
  const { terminal, fitAddon, autocomplete } = createTerminalInstance(element, placeholderId, true);

  // Set up PTY output listener BEFORE spawning the shell
  const unlisten = await listen<{ ptyId: string; data: number[] }>(
    "pty-output",
    (event) => {
      if (resolvedPtyId && event.payload.ptyId === resolvedPtyId && terminal) {
        const data = new Uint8Array(event.payload.data);
        terminal.write(data);

        // Feed output to AI agent for tool use
        const textOutput = new TextDecoder().decode(data);
        invoke("feed_agent_terminal_output", {
          terminalId: resolvedPtyId,
          output: textOutput,
        }).catch(() => {
          // Silently ignore errors - agent might not be active
        });
      } else if (!resolvedPtyId) {
        // Buffer data received before we know the ptyId
        pendingData.push(new Uint8Array(event.payload.data));
      }
    }
  );

  // NOW create the PTY — xterm.js and the listener are ready
  const ptyId = await invoke<string>("create_local_pty", {
    cols: terminal.cols || 80,
    rows: terminal.rows || 24,
  });
  resolvedPtyId = ptyId;

  // Flush any data that arrived between listener setup and ptyId resolution
  for (const data of pendingData) {
    terminal.write(data);
  }
  pendingData.length = 0;

  // Resize PTY to match actual terminal dimensions
  await invoke("resize_pty", { ptyId, cols: terminal.cols, rows: terminal.rows });

  // Handle terminal input (user typing)
  terminal.onData(async (data) => {
    try {
      // Handle autocomplete navigation
      if (autocomplete?.isVisible()) {
        if (data === '\x1b[A') { // Up arrow
          autocomplete.moveSelection('up');
          return;
        }
        if (data === '\x1b[B') { // Down arrow
          autocomplete.moveSelection('down');
          return;
        }
        if (data === '\t') { // Tab - accept suggestion
          const completion = autocomplete.accept();
          if (completion) {
            // Type the completion
            await invoke("write_to_pty", { ptyId, data: completion });
            // Update buffer with completion
            const buffer = lineBuffers.get(ptyId) || '';
            lineBuffers.set(ptyId, buffer + completion);
            return;
          }
        }
        if (data === '\x1b') { // Escape - hide autocomplete
          autocomplete.hide();
          return;
        }
      }

      const result = processInputForHanaMention(ptyId, data, tabId);
      
      // Update autocomplete with current buffer
      const buffer = lineBuffers.get(ptyId) || '';
      autocomplete?.updateBuffer(buffer);
      
      if (result.shouldSend) {
        await invoke("write_to_pty", { ptyId, data: result.data });
      }
    } catch (error) {
      console.error("Error sending PTY input:", error);
    }
  });
  
  // Handle terminal resize
  terminal.onResize(async ({ cols, rows }) => {
    try {
      await invoke("resize_pty", { ptyId, cols, rows });
    } catch (error) {
      console.error("Error resizing PTY:", error);
    }
  });
  
  const resizeObserver = setupTerminalResizeObserver(element, fitAddon, terminal);
  
  return { terminal, fitAddon, resizeObserver, ptyId, unlisten, autocomplete };
}

/**
 * Initialize serial terminal
 */
export async function initializeSerialTerminal(
  element: HTMLDivElement,
  sessionId: string
): Promise<{ 
  terminal: Terminal; 
  fitAddon: FitAddon; 
  resizeObserver: ResizeObserver;
  unlistenOutput: UnlistenFn;
  unlistenError: UnlistenFn;
}> {
  await new Promise((resolve) => setTimeout(resolve, 50));
  
  const { terminal, fitAddon } = createTerminalInstance(element);
  
  // Listen to serial output events
  const unlistenOutput = await listen<{ sessionId: string; data: number[] }>(
    "serial-output",
    (event) => {
      if (event.payload.sessionId === sessionId && terminal) {
        const data = new Uint8Array(event.payload.data);
        terminal.write(data);
      }
    }
  );
  
  // Listen to serial error events
  const unlistenError = await listen<{ sessionId: string; error: string }>(
    "serial-error",
    (event) => {
      if (event.payload.sessionId === sessionId && terminal) {
        console.error("Serial error:", event.payload.error);
        terminal.write(`\r\n\x1b[31m[Error: ${event.payload.error}]\x1b[0m\r\n`);
      }
    }
  );
  
  // Handle terminal input
  terminal.onData(async (data) => {
    try {
      await invoke("write_to_serial", { sessionId, data });
    } catch (error) {
      console.error("Error sending serial data:", error);
    }
  });
  
  const resizeObserver = setupTerminalResizeObserver(element, fitAddon, terminal);
  
  return { terminal, fitAddon, resizeObserver, unlistenOutput, unlistenError };
}

/**
 * Clean up terminal resources
 */
export function cleanupTerminal(terminal: Terminal | null, resizeObserver?: ResizeObserver, terminalId?: string) {
  if (terminalId) {
    // Clean up autocomplete
    const autocomplete = autocompleteInstances.get(terminalId);
    if (autocomplete) {
      autocomplete.destroy();
      autocompleteInstances.delete(terminalId);
    }
    // Clean up line buffer
    clearTerminalLineBuffer(terminalId);
  }
  if (terminal) {
    terminal.dispose();
  }
  if (resizeObserver) {
    resizeObserver.disconnect();
  }
}
