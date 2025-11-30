import { invoke } from '@tauri-apps/api/core';
import type {
	VaultState,
	VaultStorageType,
	ConflictStrategy,
	CreateVaultOptions,
	Credential,
	Host
} from '../types/vault';

/**
 * Create a new vault
 */
export async function createVault(options: CreateVaultOptions): Promise<string> {
	return await invoke<string>('create_vault', {
		name: options.name,
		password: options.password,
		storageType: options.storageType,
		filePath: options.filePath
	});
}

/**
 * Load a vault from a file
 */
export async function loadVaultFromFile(filePath: string, password: string): Promise<string> {
	return await invoke<string>('load_vault_from_file', {
		filePath,
		password
	});
}

/**
 * Sync all cloud vaults from server
 */
export async function syncCloudVaults(): Promise<string[]> {
	return await invoke<string[]>('sync_cloud_vaults');
}

/**
 * Sync a specific vault
 */
export async function syncVault(vaultId: string): Promise<'success' | 'no-changes' | 'conflict'> {
	const result = await invoke<string>('sync_vault', { vaultId });

	if (result.startsWith('success:')) {
		return 'success';
	} else if (result === 'no-changes') {
		return 'no-changes';
	} else if (result === 'conflict') {
		return 'conflict';
	}

	throw new Error(`Unknown sync result: ${result}`);
}

/**
 * Resolve a vault conflict
 */
export async function resolveVaultConflict(
	vaultId: string,
	strategy: ConflictStrategy,
	password?: string
): Promise<void> {
	await invoke('resolve_vault_conflict', {
		vaultId,
		strategy,
		password
	});
}

/**
 * List all vaults
 */
export async function listVaults(): Promise<VaultState[]> {
	return await invoke<VaultState[]>('list_vaults');
}

/**
 * Get a specific vault state
 */
export async function getVaultState(vaultId: string): Promise<VaultState> {
	return await invoke<VaultState>('get_vault_state', { vaultId });
}

/**
 * Delete a vault
 */
export async function deleteVault(vaultId: string): Promise<void> {
	await invoke('delete_vault', { vaultId });
}

/**
 * Mark vault as dirty (modified)
 */
export async function markVaultDirty(vaultId: string): Promise<void> {
	await invoke('mark_vault_dirty', { vaultId });
}

/**
 * Get vault credentials
 */
export async function getVaultCredentials(vaultId: string, password: string): Promise<Credential[]> {
	const json = await invoke<string>('get_vault_credentials', { vaultId, password });
	return JSON.parse(json);
}

/**
 * Get vault hosts
 */
export async function getVaultHosts(vaultId: string, password: string): Promise<Host[]> {
	const json = await invoke<string>('get_vault_hosts', { vaultId, password });
	return JSON.parse(json);
}

/**
 * Add a credential to a vault
 */
export async function addVaultCredential(
	vaultId: string,
	password: string,
	credential: Credential,
	autoSync: boolean = true
): Promise<void> {
	await invoke('add_vault_credential', {
		vaultId,
		password,
		credentialJson: JSON.stringify(credential),
		autoSync
	});
}

/**
 * Add a host to a vault
 */
export async function addVaultHost(
	vaultId: string,
	password: string,
	host: Host,
	autoSync: boolean = true
): Promise<void> {
	await invoke('add_vault_host', {
		vaultId,
		password,
		hostJson: JSON.stringify(host),
		autoSync
	});
}

/**
 * Update a credential in a vault
 */
export async function updateVaultCredential(
	vaultId: string,
	password: string,
	credential: Credential,
	autoSync: boolean = true
): Promise<void> {
	await invoke('update_vault_credential', {
		vaultId,
		password,
		credentialJson: JSON.stringify(credential),
		autoSync
	});
}

/**
 * Delete a credential from a vault
 */
export async function deleteVaultCredential(
	vaultId: string,
	password: string,
	credentialId: string,
	autoSync: boolean = true
): Promise<void> {
	await invoke('delete_vault_credential', {
		vaultId,
		password,
		credentialId,
		autoSync
	});
}

/**
 * Update a host in a vault
 */
export async function updateVaultHost(
	vaultId: string,
	password: string,
	host: Host,
	autoSync: boolean = true
): Promise<void> {
	await invoke('update_vault_host', {
		vaultId,
		password,
		hostJson: JSON.stringify(host),
		autoSync
	});
}

/**
 * Delete a host from a vault
 */
export async function deleteVaultHost(
	vaultId: string,
	password: string,
	hostId: string,
	autoSync: boolean = true
): Promise<void> {
	await invoke('delete_vault_host', {
		vaultId,
		password,
		hostId,
		autoSync
	});
}
