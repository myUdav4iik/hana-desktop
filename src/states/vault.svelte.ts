import type { VaultState } from '../types/vault';
import * as vaultService from '../lib/vault-service';

// Global vault state using Svelte 5 runes
export const vaultState = $state({
	vaults: [] as VaultState[],
	activeVaultId: null as string | null,
	isLoading: false,
	isSyncing: false,
	error: null as string | null
});

/**
 * Get the currently active vault
 */
export function getActiveVault(): VaultState | null {
	return vaultState.vaults.find((v) => v.id === vaultState.activeVaultId) || null;
}

/**
 * Set active vault
 */
export function setActiveVault(vaultId: string | null) {
	vaultState.activeVaultId = vaultId;
}

/**
 * Load all vaults from backend
 */
export async function loadVaults() {
	vaultState.isLoading = true;
	vaultState.error = null;

	try {
		const vaults = await vaultService.listVaults();
		vaultState.vaults = vaults;

		// If there's only one vault and no active vault, make it active
		if (vaults.length === 1 && !vaultState.activeVaultId) {
			vaultState.activeVaultId = vaults[0].id;
		}
	} catch (error) {
		vaultState.error = error instanceof Error ? error.message : 'Failed to load vaults';
		console.error('Failed to load vaults:', error);
	} finally {
		vaultState.isLoading = false;
	}
}

/**
 * Create a new vault
 */
export async function createVault(
	name: string,
	password: string,
	storageType: 'local' | 'cloud' | 'self-hosted',
	filePath?: string
) {
	vaultState.isLoading = true;
	vaultState.error = null;

	try {
		const vaultId = await vaultService.createVault({
			name,
			password,
			storageType,
			filePath
		});

		// Reload vaults to get the new one
		await loadVaults();

		// Set as active vault
		vaultState.activeVaultId = vaultId;

		return vaultId;
	} catch (error) {
		vaultState.error = error instanceof Error ? error.message : 'Failed to create vault';
		console.error('Failed to create vault:', error);
		throw error;
	} finally {
		vaultState.isLoading = false;
	}
}

/**
 * Load a vault from file
 */
export async function loadVaultFromFile(filePath: string, password: string) {
	vaultState.isLoading = true;
	vaultState.error = null;

	try {
		const vaultId = await vaultService.loadVaultFromFile(filePath, password);

		// Reload vaults to get the new one
		await loadVaults();

		// Set as active vault
		vaultState.activeVaultId = vaultId;

		return vaultId;
	} catch (error) {
		vaultState.error = error instanceof Error ? error.message : 'Failed to load vault from file';
		console.error('Failed to load vault from file:', error);
		throw error;
	} finally {
		vaultState.isLoading = false;
	}
}

/**
 * Sync all cloud vaults
 */
export async function syncCloudVaults() {
	vaultState.isSyncing = true;
	vaultState.error = null;

	try {
		const syncedIds = await vaultService.syncCloudVaults();

		// Reload vaults to get updated state
		await loadVaults();

		return syncedIds;
	} catch (error) {
		vaultState.error = error instanceof Error ? error.message : 'Failed to sync cloud vaults';
		console.error('Failed to sync cloud vaults:', error);
		throw error;
	} finally {
		vaultState.isSyncing = false;
	}
}

/**
 * Sync a specific vault
 */
export async function syncVault(vaultId: string) {
	const vault = vaultState.vaults.find((v) => v.id === vaultId);
	if (vault) {
		vault.syncStatus = 'syncing';
	}

	try {
		const result = await vaultService.syncVault(vaultId);

		if (result === 'conflict') {
			if (vault) {
				vault.syncStatus = 'conflict';
			}
			return 'conflict';
		}

		// Reload vault state
		const updatedVault = await vaultService.getVaultState(vaultId);
		const index = vaultState.vaults.findIndex((v) => v.id === vaultId);
		if (index !== -1) {
			vaultState.vaults[index] = updatedVault;
		}

		return result;
	} catch (error) {
		if (vault) {
			vault.syncStatus = 'error';
		}
		console.error('Failed to sync vault:', error);
		throw error;
	}
}

/**
 * Resolve a vault conflict
 */
export async function resolveVaultConflict(
	vaultId: string,
	strategy: 'keep-local' | 'keep-remote' | 'auto-merge',
	password?: string
) {
	vaultState.error = null;

	try {
		await vaultService.resolveVaultConflict(vaultId, strategy, password);

		// Reload vault state
		const updatedVault = await vaultService.getVaultState(vaultId);
		const index = vaultState.vaults.findIndex((v) => v.id === vaultId);
		if (index !== -1) {
			vaultState.vaults[index] = updatedVault;
		}
	} catch (error) {
		vaultState.error = error instanceof Error ? error.message : 'Failed to resolve conflict';
		console.error('Failed to resolve conflict:', error);
		throw error;
	}
}

/**
 * Delete a vault
 */
export async function deleteVault(vaultId: string) {
	vaultState.error = null;

	try {
		await vaultService.deleteVault(vaultId);

		// Remove from local state
		vaultState.vaults = vaultState.vaults.filter((v) => v.id !== vaultId);

		// Clear active vault if it was deleted
		if (vaultState.activeVaultId === vaultId) {
			vaultState.activeVaultId = vaultState.vaults.length > 0 ? vaultState.vaults[0].id : null;
		}
	} catch (error) {
		vaultState.error = error instanceof Error ? error.message : 'Failed to delete vault';
		console.error('Failed to delete vault:', error);
		throw error;
	}
}

/**
 * Refresh a specific vault's state
 */
export async function refreshVaultState(vaultId: string) {
	try {
		const updatedVault = await vaultService.getVaultState(vaultId);
		const index = vaultState.vaults.findIndex((v) => v.id === vaultId);
		if (index !== -1) {
			vaultState.vaults[index] = updatedVault;
		}
	} catch (error) {
		console.error('Failed to refresh vault state:', error);
	}
}
