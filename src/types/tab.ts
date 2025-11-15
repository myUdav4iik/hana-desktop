/**
 * Represents the internal state of a dynamic tab (e.g., terminal)
 */
export interface TabInternalState {
  currentView: "host-list" | "awaiting-password" | "connecting" | "terminal" | "sftp";
  connectedHost: string | null;
  isConnected: boolean;
  connectionId?: string;
  terminalId?: string;
  username?: string;
  hostname?: string;
  port?: number;
  error?: string;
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
