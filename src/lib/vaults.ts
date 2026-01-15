import { invoke } from "@tauri-apps/api/core";

// ============ TYPES ============

export interface VaultMetadata {
  id: number;
  name: string;
  sourceType: 'local' | 'cloud' | 'syncServer';
  isUnlocked: boolean;
  canAutoUnlock: boolean;
}

export interface Host {
  id: string;
  name: string;
  hostname: string;
  port: number;
  username?: string;
  startupCommand?: string;
}

export interface CreateHostInput {
  name: string;
  hostname: string;
  port: number;
  username?: string;
  startupCommand?: string;
}

export interface Credential {
  id: string;
  name: string;
  credentialType: 'password' | 'rsa' | 'openssh' | 'ed25519' | 'ecdsa' | 'certificate' | 'custom';
  hasPassphrase: boolean;
  username?: string;
}

export interface CreateCredentialInput {
  name: string;
  credentialType: string;
  username?: string;
  password?: string;
  privateKey?: string;
  publicKey?: string;
  passphrase?: string;
}

export interface HostCredential {
  credential: Credential;
  isDefault: boolean;
}

// ============ VAULT FUNCTIONS ============

export function listVaults(): Promise<VaultMetadata[]> {
  return invoke<VaultMetadata[]>('list_vaults');
}

export function selectVault(vaultId: number, password?: string, savePassword?: boolean): Promise<void> {
  return invoke<void>('select_vault', { vaultId, password, savePassword });
}

export function checkVaultPasswordExists(vaultId: number): Promise<boolean> {
  return invoke<boolean>('check_vault_password_exists', { vaultId });
}

export function removeVaultFromKeystore(vaultId: number): Promise<boolean> {
  return invoke<boolean>('remove_vault_from_keystore', { vaultId });
}

export function getSelectedVaultId(): Promise<number | null> {
  return invoke<number | null>('get_selected_vault_id');
}

export function lockVault(): Promise<void> {
  return invoke<void>('lock_vault');
}

export function createVault(
  name: string, 
  password: string, 
  vaultType: 'Local' | 'Cloud' | 'SyncServer', 
  config?: Record<string, unknown>,
  savePassword?: boolean
): Promise<VaultMetadata> {
  return invoke<VaultMetadata>('create_vault', { name, password, vaultType, config, savePassword });
}

// ============ HOST FUNCTIONS ============

export function getHosts(): Promise<Host[]> {
  return invoke<Host[]>('get_hosts');
}

export function getHost(hostId: string): Promise<Host> {
  return invoke<Host>('get_host', { hostId });
}

export function addHost(input: CreateHostInput): Promise<Host> {
  return invoke<Host>('add_host', { input });
}

export function updateHost(hostId: string, input: CreateHostInput): Promise<Host> {
  return invoke<Host>('update_host', { hostId, input });
}

export function deleteHost(hostId: string): Promise<void> {
  return invoke<void>('delete_host', { hostId });
}

// ============ CREDENTIAL FUNCTIONS ============

export function getCredentials(): Promise<Credential[]> {
  return invoke<Credential[]>('get_credentials');
}

export function addCredential(input: CreateCredentialInput): Promise<Credential> {
  return invoke<Credential>('add_credential', { input });
}

export function deleteCredential(credentialId: string): Promise<void> {
  return invoke<void>('delete_credential', { credentialId });
}

// ============ HOST-CREDENTIAL LINKING ============

export function getHostCredentials(hostId: string): Promise<[Credential, boolean][]> {
  return invoke<[Credential, boolean][]>('get_host_credentials', { hostId });
}

export function linkCredentialToHost(hostId: string, credentialId: string, isDefault: boolean): Promise<void> {
  return invoke<void>('link_credential_to_host', { hostId, credentialId, isDefault });
}

export function unlinkCredentialFromHost(hostId: string, credentialId: string): Promise<void> {
  return invoke<void>('unlink_credential_from_host', { hostId, credentialId });
}