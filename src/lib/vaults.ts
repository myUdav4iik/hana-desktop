import { invoke } from "@tauri-apps/api/core";


export interface VaultMetadata {
  id: number;
  name: string;
  sourceType: 'local' | 'cloud' | 'syncServer';
}

export function listVaults(): Promise<VaultMetadata[]> {
  return invoke<VaultMetadata[]>('list_vaults');
}

export function selectVault(id: number, password?: string): Promise<VaultMetadata> {
  return invoke<VaultMetadata>('select_vault', { id, password });
}

export function createVault(name: string, password: string, vaultType: 'Local' | 'Cloud' | 'SyncServer', config?: {}): Promise<VaultMetadata> {
  return invoke<VaultMetadata>('create_vault', { name, password, vaultType, config });
}