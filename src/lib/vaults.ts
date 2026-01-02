import { invoke } from "@tauri-apps/api/core";


export interface VaultMetadata {
  id: number;
  name: string;
  sourceType: 'local' | 'cloud' | 'syncServer';
}

export function listVaults(): Promise<VaultMetadata[]> {
  return invoke<VaultMetadata[]>('list_vaults');
}