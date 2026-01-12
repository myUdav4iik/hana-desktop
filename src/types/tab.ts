/**
 * Represents the internal state of a dynamic tab (e.g., terminal)
 */
export interface TabInternalState {
  currentView: "host-list" | "awaiting-password" | "connecting" | "terminal" | "sftp" | "local-terminal" | "serial" | "serial-terminal";
  connectedHost: string | null;
  isConnected: boolean;
  connectionId?: string;
  terminalId?: string;
  username?: string;
  hostname?: string;
  port?: number;
  error?: string;
  // Serial-specific
  serialPort?: string;
  baudRate?: number;
}

/**
 * Represents a tab in the application
 */
export interface Tab {
  id: string;
  title: string;
  icon: any; // Svelte 5 component type
  type: "static" | "dynamic";
  closable: boolean;
  internalState?: TabInternalState;
  condensed?: boolean;
}
