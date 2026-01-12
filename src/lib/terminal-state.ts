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

/**
 * Create and configure a new xterm.js terminal instance
 */
export function createTerminalInstance(element: HTMLDivElement): { terminal: Terminal; fitAddon: FitAddon } {
  const terminal = new Terminal(TERMINAL_OPTIONS);
  const fitAddon = new FitAddon();
  
  terminal.loadAddon(fitAddon);
  terminal.open(element);
  fitAddon.fit();
  terminal.scrollToBottom();
  
  return { terminal, fitAddon };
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
  terminalId: string
): Promise<{ terminal: Terminal; fitAddon: FitAddon; resizeObserver: ResizeObserver }> {
  const { terminal, fitAddon } = createTerminalInstance(element);
  
  // Send initial resize to backend
  await resizeTerminal(connectionId, terminalId, terminal.cols, terminal.rows);
  
  // Handle terminal input (user typing)
  terminal.onData(async (data) => {
    try {
      await sendTerminalInput(connectionId, terminalId, data);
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
  
  return { terminal, fitAddon, resizeObserver };
}

/**
 * Initialize local PTY terminal
 */
export async function initializeLocalTerminal(
  element: HTMLDivElement
): Promise<{ 
  terminal: Terminal; 
  fitAddon: FitAddon; 
  resizeObserver: ResizeObserver; 
  ptyId: string;
  unlisten: UnlistenFn;
}> {
  await new Promise((resolve) => setTimeout(resolve, 50));
  
  const { terminal, fitAddon } = createTerminalInstance(element);
  
  // Create local PTY session
  const ptyId = await invoke<string>("create_local_pty", {
    cols: terminal.cols,
    rows: terminal.rows,
  });
  
  // Listen to PTY output events
  const unlisten = await listen<{ ptyId: string; data: number[] }>(
    "pty-output",
    (event) => {
      if (event.payload.ptyId === ptyId && terminal) {
        const data = new Uint8Array(event.payload.data);
        terminal.write(data);
        
        // Feed output to AI agent for tool use
        const textOutput = new TextDecoder().decode(data);
        invoke("feed_agent_terminal_output", {
          terminalId: ptyId,
          output: textOutput,
        }).catch(() => {
          // Silently ignore errors - agent might not be active
        });
      }
    }
  );
  
  // Handle terminal input (user typing)
  terminal.onData(async (data) => {
    try {
      await invoke("write_to_pty", { ptyId, data });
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
  
  return { terminal, fitAddon, resizeObserver, ptyId, unlisten };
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
export function cleanupTerminal(terminal: Terminal | null, resizeObserver?: ResizeObserver) {
  if (terminal) {
    terminal.dispose();
  }
  if (resizeObserver) {
    resizeObserver.disconnect();
  }
}
