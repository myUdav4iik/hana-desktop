/**
 * SSH Connection Service
 * Handles SSH connection creation, management, and communication with the backend
 */

import { invoke } from '@tauri-apps/api/core';
import { listen, type UnlistenFn } from '@tauri-apps/api/event';

/**
 * Parse SSH connection string in format: user@host[:port]
 * @param input - Connection string like "user@192.168.1.1" or "user@host:2222"
 * @returns Parsed connection details or null if invalid
 */
export function parseSSHConnectionString(input: string): {
  username: string;
  hostname: string;
  port: number;
} | null {
  const trimmed = input.trim();

  // Check for user@host format
  if (!trimmed.includes('@')) {
    return null;
  }

  const [username, hostPart] = trimmed.split('@');

  if (!username || !hostPart) {
    return null;
  }

  // Check for port
  let hostname: string;
  let port: number = 22; // Default SSH port

  if (hostPart.includes(':')) {
    const [host, portStr] = hostPart.split(':');
    hostname = host;
    const parsedPort = parseInt(portStr, 10);

    if (isNaN(parsedPort) || parsedPort < 1 || parsedPort > 65535) {
      return null;
    }

    port = parsedPort;
  } else {
    hostname = hostPart;
  }

  return { username, hostname, port };
}

export interface SSHConnectionConfig {
  id: string;
  name: string;
  hostname: string;
  port: number;
  username: string;
  auth_method: 'Password' | 'PublicKey' | 'Agent';
  private_key_path?: string;
  password?: string;
}

export interface SSHConnectionState {
  id: string;
  status: 'Connecting' | 'Connected' | 'Disconnected' | 'Error';
  error?: string;
  last_activity: string;
}

export interface TerminalSession {
  id: string;
  connection_id: string;
  size: {
    cols: number;
    rows: number;
    pixel_width: number;
    pixel_height: number;
  };
  is_active: boolean;
  created_at: string;
}

/**
 * SSH Event types from the backend
 */
export interface SSHEvent {
  connection_id: string;
  terminal_id?: string;
  event_type: 'Connected' | 'Disconnected' | 'Data' | 'Error' | 'ChannelSuccess' | 'ChannelFailure';
  data?: string;
  error?: string;
}

/**
 * Create a new SSH connection
 */
export async function createSSHConnection(config: SSHConnectionConfig): Promise<string> {
  return await invoke<string>('create_ssh_connection', { config });
}

/**
 * Connect to an SSH server
 */
export async function connectSSH(connectionId: string): Promise<void> {
  await invoke('connect_ssh', { connectionId });
}

/**
 * Create a terminal session on an existing connection
 */
export async function createTerminalSession(connectionId: string): Promise<string> {
  return await invoke<string>('create_terminal_session', { connectionId });
}

/**
 * Send input to a terminal session
 */
export async function sendTerminalInput(
  connectionId: string,
  terminalId: string,
  data: string
): Promise<void> {
  await invoke('send_terminal_input_to_session', {
    connectionId,
    terminalId,
    data,
  });
}

/**
 * Resize a terminal session
 */
export async function resizeTerminal(
  connectionId: string,
  terminalId: string,
  cols: number,
  rows: number,
  pixelWidth: number = 0,
  pixelHeight: number = 0
): Promise<void> {
  await invoke('resize_terminal_session', {
    connectionId,
    terminalId,
    cols,
    rows,
    pixelWidth,
    pixelHeight,
  });
}

/**
 * Close a terminal session
 */
export async function closeTerminalSession(
  connectionId: string,
  terminalId: string
): Promise<void> {
  await invoke('close_terminal_session', {
    connectionId,
    terminalId,
  });
}

/**
 * Disconnect from an SSH server
 */
export async function disconnectSSH(connectionId: string): Promise<void> {
  await invoke('disconnect_ssh', { connectionId });
}

/**
 * Remove an SSH connection completely
 */
export async function removeSSHConnection(connectionId: string): Promise<void> {
  await invoke('remove_ssh_connection', { connectionId });
}

/**
 * Get connection state
 */
export async function getConnectionState(connectionId: string): Promise<SSHConnectionState | null> {
  return await invoke<SSHConnectionState | null>('get_connection_state', { connectionId });
}

/**
 * Listen to SSH events from the backend
 */
export async function listenToSSHEvents(
  callback: (event: SSHEvent) => void
): Promise<UnlistenFn> {
  return await listen<SSHEvent>('ssh-event', (event) => {
    callback(event.payload);
  });
}

/**
 * Complete SSH connection flow with password authentication
 */
export async function quickConnectSSH(
  username: string,
  hostname: string,
  port: number,
  password: string
): Promise<{ connectionId: string; terminalId: string }> {
  // Create connection config
  const config: SSHConnectionConfig = {
    id: crypto.randomUUID(),
    name: `${username}@${hostname}`,
    hostname,
    port,
    username,
    auth_method: 'Password',
    password,
  };

  // Create connection
  const connectionId = await createSSHConnection(config);

  // Connect to SSH
  await connectSSH(connectionId);

  // Create terminal session
  const terminalId = await createTerminalSession(connectionId);

  return { connectionId, terminalId };
}
